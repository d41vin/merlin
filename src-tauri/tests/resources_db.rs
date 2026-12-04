use std::path::Path;

use merlin::commands::resources::{
    add_resource_reference, claim_resource, create_resource, get_resource, list_resources,
    remove_resource_reference, update_resource,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::resources::{
    OwnershipStatus, ReadinessState, ResourceCategory, ResourceCreateInput, ResourceCreateOutcome,
    ResourceListFilters, ResourceService, ResourceUpdateInput,
};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const HISTORY_CANARY: &str = "history-canary-41f7";
const REFERENCE_CANARY: &str = "reference-canary-58b2";

fn open_database(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open database")
}

fn migration_count(database: &AppDatabase) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations")
}

fn scalar_count(database: &AppDatabase, sql: &str) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .query_row(sql, [], |row| row.get(0))
        .expect("count rows")
}

fn resource_input(name: &str, category: &str, ownership: &str) -> ResourceCreateInput {
    ResourceCreateInput {
        name: name.to_owned(),
        description: String::new(),
        category: category.to_owned(),
        ownership: ownership.to_owned(),
        product_info: String::new(),
        source_url: None,
    }
}

fn create(
    database: &AppDatabase,
    name: &str,
    category: &str,
    ownership: &str,
) -> merlin::services::resources::ResourceSummary {
    create_resource(database, &resource_input(name, category, ownership))
        .expect("create resource")
        .resource
}

#[test]
fn v17_database_upgrades_to_current_tip_and_reopens_idempotently() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V17 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(17))
            .run(&mut connection)
            .expect("apply migrations through V17");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES ('11111111-1111-4111-8111-111111111111', 'Preserved project', '', \
                 'active', '2026-12-02T00:00:00Z', '2026-12-02T00:00:00Z')",
                [],
            )
            .expect("insert project");
    }

    {
        let database = open_database(directory.path());
        assert!(list_resources(&database, &ResourceListFilters::default())
            .expect("list resources")
            .is_empty());
    }
    {
        let database = open_database(directory.path());
        assert_eq!(migration_count(&database), 25, "history must not duplicate");
    }

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    for table in [
        "resources",
        "resource_references",
        "resource_history_events",
        "resource_accounts",
        "allowances",
    ] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("table existence");
        assert_eq!(count, 1, "{table} must exist");
    }
    for index in [
        "resources_name_idx",
        "resources_category_order_idx",
        "resources_name_normalized_idx",
        "resource_references_resource_order_idx",
        "resource_history_events_resource_order_idx",
    ] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                params![index],
                |row| row.get(0),
            )
            .expect("index existence");
        assert_eq!(count, 1, "{index} must exist");
    }
    let trigger: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'trigger' \
             AND name = 'resource_history_events_no_update'",
            [],
            |row| row.get(0),
        )
        .expect("trigger existence");
    assert_eq!(trigger, 1);
    let project_name: String = connection
        .query_row(
            "SELECT name FROM projects WHERE id = '11111111-1111-4111-8111-111111111111'",
            [],
            |row| row.get(0),
        )
        .expect("read preserved project");
    assert_eq!(project_name, "Preserved project");
    assert_eq!(
        scalar_count(
            &open_database(directory.path()),
            "SELECT count(*) FROM resources"
        ),
        0
    );
}

#[test]
fn resource_round_trips_across_restart_without_accounts_or_allowances() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (potential_id, owned_id) = {
        let database = open_database(directory.path());

        let potential = create_resource(
            &database,
            &ResourceCreateInput {
                name: "  OpenAI API  ".to_owned(),
                description: "Credit-based API access".to_owned(),
                category: "llm_api".to_owned(),
                ownership: "potential".to_owned(),
                product_info: "Provider documentation".to_owned(),
                source_url: Some("https://example.com/openai".to_owned()),
            },
        )
        .expect("create potential");
        assert_eq!(potential.outcome, ResourceCreateOutcome::Created);
        assert_eq!(potential.resource.name, "OpenAI API");
        assert_eq!(potential.resource.ownership, OwnershipStatus::Potential);
        assert_eq!(potential.resource.readiness, ReadinessState::Unavailable);
        assert_eq!(potential.resource.claimed_at, None);
        assert_eq!(
            potential.resource.source_url.as_deref(),
            Some("https://example.com/openai")
        );

        let owned = create(&database, "GitHub Copilot", "ai_coding", "owned");
        assert_eq!(owned.ownership, OwnershipStatus::Owned);
        assert_eq!(owned.readiness, ReadinessState::Unknown);

        let detail = get_resource(&database, &potential.resource.id).expect("get detail");
        assert!(detail.references.is_empty());
        assert_eq!(detail.history.len(), 1);
        assert_eq!(
            detail.history[0].event_type,
            merlin::services::resources::ResourceHistoryEventType::ResourceCreated
        );
        assert_eq!(detail.history[0].summary, "Resource created");

        let all = list_resources(&database, &ResourceListFilters::default()).expect("list");
        assert_eq!(
            all.iter()
                .map(|resource| resource.name.as_str())
                .collect::<Vec<_>>(),
            ["GitHub Copilot", "OpenAI API"]
        );
        (potential.resource.id, owned.id)
    };

    {
        let database = open_database(directory.path());
        let potential = get_resource(&database, &potential_id).expect("get after restart");
        assert_eq!(potential.resource.ownership, OwnershipStatus::Potential);
        assert_eq!(potential.resource.description, "Credit-based API access");
        let owned = get_resource(&database, &owned_id).expect("get owned after restart");
        assert_eq!(owned.resource.category, ResourceCategory::AiCoding);
        assert_eq!(owned.resource.ownership, OwnershipStatus::Owned);
        assert_eq!(owned.resource.readiness, ReadinessState::Unknown);
    }
}

#[test]
fn duplicate_names_are_detected_case_insensitively_without_creating_a_row() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let first = create(&database, "GitHub Copilot", "ai_coding", "owned");

    let duplicate = create_resource(
        &database,
        &resource_input("  github   COPILOT  ", "llm_api", "potential"),
    )
    .expect("duplicate result");
    assert_eq!(duplicate.outcome, ResourceCreateOutcome::Existing);
    assert_eq!(duplicate.resource.id, first.id);
    assert_eq!(duplicate.resource.category, ResourceCategory::AiCoding);
    assert_eq!(duplicate.resource.ownership, OwnershipStatus::Owned);

    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 1);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resource_history_events"),
        1
    );

    let distinct = create(&database, "GitHub Copilot Pro", "ai_coding", "owned");
    assert_ne!(distinct.id, first.id);
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 2);
}

#[test]
fn claim_transitions_the_same_record_and_appends_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let created = create(&database, "Promotional credits", "llm_api", "potential");
    let reference = add_resource_reference(
        &database,
        &created.id,
        "Offer terms",
        "https://example.com/offer",
    )
    .expect("add reference");

    let claimed = claim_resource(&database, &created.id).expect("claim resource");
    assert_eq!(claimed.id, created.id);
    assert_eq!(claimed.name, created.name);
    assert_eq!(claimed.created_at, created.created_at);
    assert_eq!(claimed.ownership, OwnershipStatus::Owned);
    assert_eq!(claimed.readiness, ReadinessState::Unknown);
    assert!(claimed.claimed_at.is_some());

    let detail = get_resource(&database, &created.id).expect("detail after claim");
    assert_eq!(detail.references.len(), 1);
    assert_eq!(detail.references[0].id, reference.id);
    assert_eq!(
        detail
            .history
            .iter()
            .map(|event| event.event_type)
            .collect::<Vec<_>>(),
        [
            merlin::services::resources::ResourceHistoryEventType::ResourceCreated,
            merlin::services::resources::ResourceHistoryEventType::ReferenceAdded,
            merlin::services::resources::ResourceHistoryEventType::ResourceClaimed,
        ]
    );
    assert!(detail
        .history
        .iter()
        .any(|event| event.summary.contains("potential to owned")));
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 1);

    assert_eq!(
        claim_resource(&database, &created.id)
            .expect_err("second claim rejected")
            .code,
        AppErrorCode::InvalidResource
    );
    let owned = create(&database, "Already owned", "other_developer", "owned");
    assert_eq!(
        claim_resource(&database, &owned.id)
            .expect_err("owned claim rejected")
            .code,
        AppErrorCode::InvalidResource
    );

    drop(database);
    let reopened = open_database(directory.path());
    let persisted = get_resource(&reopened, &created.id).expect("claim persisted");
    assert_eq!(persisted.resource.ownership, OwnershipStatus::Owned);
    assert!(persisted.resource.claimed_at.is_some());
    assert_eq!(persisted.references.len(), 1);
}

#[test]
fn references_require_https_and_round_trip_removal() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Reference resource", "other_developer", "owned");

    let reference = add_resource_reference(
        &database,
        &resource.id,
        "  Provider status  ",
        "  https://status.example.com/incidents?x=1  ",
    )
    .expect("add reference");
    assert_eq!(reference.label, "Provider status");
    assert_eq!(reference.url, "https://status.example.com/incidents?x=1");

    for invalid in [
        "http://example.com",
        "javascript:alert(1)",
        "file:///C:/secret",
        "https://example.com/%zz",
        "https://example.com/a b",
        "https://user:password@example.com",
        "",
    ] {
        assert_eq!(
            add_resource_reference(&database, &resource.id, "Invalid", invalid)
                .expect_err("invalid URL rejected")
                .code,
            AppErrorCode::InvalidUrl
        );
    }
    assert_eq!(
        add_resource_reference(&database, &resource.id, "   ", "https://example.com")
            .expect_err("blank label rejected")
            .code,
        AppErrorCode::InvalidResource
    );
    let detail = get_resource(&database, &resource.id).expect("detail");
    assert_eq!(detail.references.len(), 1);

    remove_resource_reference(&database, &resource.id, &reference.id).expect("remove reference");
    let detail = get_resource(&database, &resource.id).expect("detail after removal");
    assert!(detail.references.is_empty());
    assert!(detail.history.iter().any(|event| {
        event.event_type == merlin::services::resources::ResourceHistoryEventType::ReferenceRemoved
    }));
    assert_eq!(
        remove_resource_reference(&database, &resource.id, &reference.id)
            .expect_err("missing reference")
            .code,
        AppErrorCode::InvalidResource
    );
}

#[test]
fn invalid_categories_ownership_and_schema_values_are_rejected() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());

    assert_eq!(
        create_resource(
            &database,
            &resource_input("Custom category", "custom_category", "owned")
        )
        .expect_err("custom category rejected")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource(
            &database,
            &resource_input("Archive now", "ai_coding", "archived")
        )
        .expect_err("archive creation rejected")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource(
            &database,
            &resource_input("Invalid owner", "ai_coding", "leased")
        )
        .expect_err("invalid ownership rejected")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 0);

    let resource = create(&database, "Valid resource", "ai_coding", "owned");
    let invalid_update = ResourceUpdateInput {
        name: "Valid resource".to_owned(),
        description: String::new(),
        category: "free_text".to_owned(),
        product_info: String::new(),
        source_url: None,
    };
    assert_eq!(
        update_resource(&database, &resource.id, &invalid_update)
            .expect_err("custom category update rejected")
            .code,
        AppErrorCode::InvalidResource
    );

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    let insert = |id: &str, category: &str, ownership: &str, claimed_at: Option<&str>| {
        connection.execute(
            "INSERT INTO resources (\
                id, name, name_normalized, description, category, ownership_status, product_info, \
                source_url, claimed_at, archived_at, archive_reason, status_before_archive, \
                created_at, updated_at\
             ) VALUES (?1, 'Schema fixture', 'schema fixture', '', ?2, ?3, '', NULL, ?4, \
                NULL, NULL, NULL, '2026-12-02T00:00:00Z', '2026-12-02T00:00:00Z')",
            params![id, category, ownership, claimed_at],
        )
    };
    assert!(insert(
        "11111111-1111-4111-8111-111111111111",
        "custom_category",
        "owned",
        None
    )
    .is_err());
    assert!(insert(
        "22222222-2222-4222-8222-222222222222",
        "ai_coding",
        "leased",
        None
    )
    .is_err());
    assert!(insert(
        "33333333-3333-4333-8333-333333333333",
        "ai_coding",
        "potential",
        Some("2026-12-02T00:00:00Z")
    )
    .is_err());
    assert!(insert(
        "44444444-4444-4444-8444-444444444444",
        "ai_coding",
        "owned",
        None
    )
    .is_ok());
}

#[test]
fn archived_rows_are_searchable_filterable_and_read_only() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute(
            "INSERT INTO resources (\
                id, name, name_normalized, description, category, ownership_status, product_info, \
                source_url, claimed_at, archived_at, archive_reason, status_before_archive, \
                created_at, updated_at\
             ) VALUES ('55555555-5555-4555-8555-555555555555', 'Legacy tool', 'legacy tool', \
                'Archived before this build', 'other_developer', 'archived', '', NULL, \
                '2026-11-01T00:00:00Z', '2026-11-15T00:00:00Z', 'Retired', 'owned', \
                '2026-10-01T00:00:00Z', '2026-11-15T00:00:00Z')",
            [],
        )
        .expect("insert archived fixture");

    let all = list_resources(&database, &ResourceListFilters::default()).expect("list active");
    assert!(
        all.is_empty(),
        "archived resources must stay out of the default active view"
    );

    let archived = list_resources(
        &database,
        &ResourceListFilters {
            ownership: Some(OwnershipStatus::Archived),
            ..ResourceListFilters::default()
        },
    )
    .expect("list archived");
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].ownership, OwnershipStatus::Archived);
    assert_eq!(archived[0].readiness, ReadinessState::Unavailable);
    assert_eq!(
        archived[0].status_before_archive,
        Some(OwnershipStatus::Owned)
    );
    assert_eq!(archived[0].archive_reason.as_deref(), Some("Retired"));

    let search = list_resources(
        &database,
        &ResourceListFilters {
            search: Some("legacy".to_owned()),
            ownership: Some(OwnershipStatus::Archived),
            ..ResourceListFilters::default()
        },
    )
    .expect("search archived");
    assert_eq!(search.len(), 1);
    let filtered = list_resources(
        &database,
        &ResourceListFilters {
            ownership: Some(OwnershipStatus::Archived),
            readiness: Some(ReadinessState::Unavailable),
            category: Some(ResourceCategory::OtherDeveloper),
            ..ResourceListFilters::default()
        },
    )
    .expect("filter archived");
    assert_eq!(filtered.len(), 1);
    assert!(list_resources(
        &database,
        &ResourceListFilters {
            ownership: Some(OwnershipStatus::Owned),
            ..ResourceListFilters::default()
        },
    )
    .expect("filter owned")
    .is_empty());

    let archived_id = "55555555-5555-4555-8555-555555555555";
    let update = ResourceUpdateInput {
        name: "Legacy tool renamed".to_owned(),
        description: String::new(),
        category: "other_developer".to_owned(),
        product_info: String::new(),
        source_url: None,
    };
    assert_eq!(
        update_resource(&database, archived_id, &update)
            .expect_err("archived update rejected")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        claim_resource(&database, archived_id)
            .expect_err("archived claim rejected")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        add_resource_reference(&database, archived_id, "Docs", "https://example.com")
            .expect_err("archived reference rejected")
            .code,
        AppErrorCode::InvalidResource
    );
}

#[test]
fn history_events_are_minimized_and_never_copy_descriptions_or_urls() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let created = create_resource(
        &database,
        &ResourceCreateInput {
            name: "History proof".to_owned(),
            description: format!("{HISTORY_CANARY} description"),
            category: "ai_coding".to_owned(),
            ownership: "potential".to_owned(),
            product_info: format!("{HISTORY_CANARY} product information"),
            source_url: Some(format!("https://example.com/{HISTORY_CANARY}")),
        },
    )
    .expect("create")
    .resource;
    add_resource_reference(
        &database,
        &created.id,
        REFERENCE_CANARY,
        &format!("https://example.com/{REFERENCE_CANARY}"),
    )
    .expect("add reference");
    update_resource(
        &database,
        &created.id,
        &ResourceUpdateInput {
            name: "History proof renamed".to_owned(),
            description: format!("{HISTORY_CANARY} updated description"),
            category: "ai_coding".to_owned(),
            product_info: format!("{HISTORY_CANARY} updated product information"),
            source_url: Some(format!("https://example.com/{HISTORY_CANARY}/updated")),
        },
    )
    .expect("update");
    claim_resource(&database, &created.id).expect("claim");

    let detail = get_resource(&database, &created.id).expect("detail");
    assert_eq!(detail.history.len(), 4);
    for event in &detail.history {
        assert!(!event.summary.contains(HISTORY_CANARY));
        assert!(!event.summary.contains(REFERENCE_CANARY));
        assert!(!event.summary.contains("https://"));
        assert!(!event.summary.contains("description"));
    }

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    let mut statement = connection
        .prepare(
            "SELECT event_type, summary, metadata_json FROM resource_history_events \
             ORDER BY occurred_at, rowid",
        )
        .expect("prepare history query");
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .expect("query history")
        .collect::<Result<Vec<_>, _>>()
        .expect("read history");
    assert_eq!(rows.len(), 4);
    for (event_type, summary, metadata) in rows {
        assert!([
            "resource_created",
            "resource_updated",
            "reference_added",
            "resource_claimed"
        ]
        .contains(&event_type.as_str()));
        assert_eq!(metadata, "{}");
        assert!(!summary.contains(HISTORY_CANARY));
        assert!(!summary.contains(REFERENCE_CANARY));
        assert!(!summary.contains("example.com"));
    }
    assert!(
        connection
            .execute(
                "UPDATE resource_history_events SET summary = 'tampered'",
                []
            )
            .is_err(),
        "history events must be append-only"
    );
}

#[test]
fn commands_support_search_filters_and_never_report_owned_as_available() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    create(&database, "Copilot", "ai_coding", "owned");
    create(&database, "API credits", "llm_api", "potential");
    create(&database, "Utility", "other_developer", "owned");

    let all = list_resources(&database, &ResourceListFilters::default()).expect("list all");
    assert_eq!(all.len(), 3);
    assert!(all
        .iter()
        .all(|resource| resource.readiness != ReadinessState::Available));

    let owned_unknown = list_resources(
        &database,
        &ResourceListFilters {
            ownership: Some(OwnershipStatus::Owned),
            readiness: Some(ReadinessState::Unknown),
            ..ResourceListFilters::default()
        },
    )
    .expect("owned unknown");
    assert_eq!(
        owned_unknown
            .iter()
            .map(|resource| resource.name.as_str())
            .collect::<Vec<_>>(),
        ["Copilot", "Utility"]
    );

    let unavailable = list_resources(
        &database,
        &ResourceListFilters {
            readiness: Some(ReadinessState::Unavailable),
            ..ResourceListFilters::default()
        },
    )
    .expect("unavailable");
    assert_eq!(unavailable.len(), 1);
    assert_eq!(unavailable[0].name, "API credits");

    let no_available = list_resources(
        &database,
        &ResourceListFilters {
            readiness: Some(ReadinessState::Available),
            ..ResourceListFilters::default()
        },
    )
    .expect("available");
    assert!(no_available.is_empty());

    let search = list_resources(
        &database,
        &ResourceListFilters {
            search: Some("api".to_owned()),
            category: Some(ResourceCategory::LlmApi),
            ..ResourceListFilters::default()
        },
    )
    .expect("search");
    assert_eq!(search.len(), 1);
    assert_eq!(search[0].name, "API credits");

    // The service layer preserves ownership and readiness separation.
    assert_eq!(
        ResourceService::new(&database)
            .list(&ResourceListFilters::default())
            .expect("service list")
            .len(),
        3
    );
}
