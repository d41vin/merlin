use std::path::Path;

use merlin::commands::resources::{
    allocate_resource, archive_resource, create_resource, create_resource_account,
    create_resource_allowance, get_resource, list_project_resource_allocations,
    list_resource_project_allocations, record_resource_usage, remove_resource_allocation,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::projects::{ProjectService, ProjectSummary};
use merlin::services::resource_accounts::ResourceAccountCreateInput;
use merlin::services::resources::{
    OwnershipStatus, ReadinessState, ResourceCreateInput, ResourceHistoryEventType,
};
use merlin::services::usage::UsageRecordCreateInput;
use refinery::Target;
use rusqlite::{params, Connection};
use serde_json::Value;

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const PROJECT_NAME: &str = "Allocation project";
const RESOURCE_NAME: &str = "Allocation marker 8f31c";
const NOTES_MARKER: &str = "private allocation note 7d2a";
const DESCRIPTION_MARKER: &str = "Project description marker 41bf";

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

fn create_project(database: &AppDatabase, name: &str) -> ProjectSummary {
    ProjectService::new(database)
        .create_project(name, DESCRIPTION_MARKER)
        .expect("create project")
}

fn account_input(label: &str) -> ResourceAccountCreateInput {
    ResourceAccountCreateInput {
        label: label.to_owned(),
        email: None,
        notes: String::new(),
        status: "active".to_owned(),
    }
}

fn activity_rows(database: &AppDatabase, project_id: &str) -> Vec<(String, String, String)> {
    let connection = Connection::open(database.file_path()).expect("activity connection");
    let mut statement = connection
        .prepare(
            "SELECT event_type, summary, metadata_json FROM project_activity_events \
             WHERE project_id = ?1 ORDER BY occurred_at, id",
        )
        .expect("prepare activity rows");
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .expect("query activity rows");
    rows.map(|row| row.expect("activity row")).collect()
}

#[test]
fn v22_database_upgrades_to_v23_with_allocation_join_and_preserved_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    let resource_id = "33333333-3333-4333-8333-333333333333";
    {
        let mut connection = Connection::open(&database_path).expect("open V22 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(22))
            .run(&mut connection)
            .expect("apply migrations through V22");
        connection
            .execute(
                "INSERT INTO resources (\
                    id, name, name_normalized, description, category, ownership_status, \
                    product_info, source_url, claimed_at, archived_at, archive_reason, \
                    status_before_archive, created_at, updated_at\
                 ) VALUES (?1, 'Preserved provider', 'preserved provider', '', 'llm_api', \
                    'owned', '', NULL, NULL, NULL, NULL, NULL, \
                    '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                params![resource_id],
            )
            .expect("insert resource");
        connection
            .execute(
                "INSERT INTO resource_history_events (\
                    id, resource_id, event_type, summary, metadata_json, occurred_at\
                 ) VALUES ('44444444-4444-4444-8444-444444444444', ?1, 'model_created', \
                    'Model created', '{}', '2026-12-01T00:00:00Z')",
                params![resource_id],
            )
            .expect("insert preserved history");
    }

    let database = open_database(directory.path());
    assert_eq!(migration_count(&database), 25, "history must not duplicate");

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let table_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' \
             AND name = 'resource_project_allocations'",
            [],
            |row| row.get(0),
        )
        .expect("table existence");
    assert_eq!(table_count, 1, "allocation join table must exist");
    for index in [
        "resource_project_allocations_project_idx",
        "resource_project_allocations_resource_idx",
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
    drop(connection);

    let project = create_project(&database, PROJECT_NAME);
    let allocation = allocate_resource(&database, &project.id, resource_id, "Migrated allocation")
        .expect("allocation must be accepted after the history event type extension");
    assert_eq!(allocation.resource.id, resource_id);
    let detail = get_resource(&database, resource_id).expect("preserved resource");
    assert_eq!(
        detail.history.len(),
        2,
        "existing history must be preserved and allocation must append one event"
    );
    assert_eq!(detail.history[0].summary, "Model created");
    assert_eq!(
        detail.history[1].event_type,
        ResourceHistoryEventType::ResourceAllocated
    );
    assert!(!detail.history[1].summary.contains(&project.name));
}

#[test]
fn allocation_is_idempotent_persists_and_emits_one_minimal_activity_event() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (project_id, resource_id, allocation_id) = {
        let database = open_database(directory.path());
        let project = create_project(&database, PROJECT_NAME);
        let resource = create_resource(
            &database,
            &resource_input(RESOURCE_NAME, "llm_api", "owned"),
        )
        .expect("create owned resource")
        .resource;

        let first = allocate_resource(&database, &project.id, &resource.id, NOTES_MARKER)
            .expect("first allocation");
        assert_eq!(first.resource.name, RESOURCE_NAME);
        assert_eq!(first.notes, NOTES_MARKER);
        assert!(!first.allocated_at.is_empty());
        assert!(first.accounts.is_empty());

        let duplicate = allocate_resource(
            &database,
            &project.id,
            &resource.id,
            "different duplicate note",
        )
        .expect("duplicate allocation is idempotent");
        assert_eq!(duplicate.id, first.id);
        assert_eq!(duplicate.notes, NOTES_MARKER);
        assert_eq!(
            scalar_count(
                &database,
                "SELECT count(*) FROM resource_project_allocations"
            ),
            1
        );

        let events = activity_rows(&database, &project.id);
        assert_eq!(events.len(), 1, "one allocation emits one event");
        assert_eq!(
            scalar_count(
                &database,
                "SELECT count(*) FROM project_activity_events \
                 WHERE source = 'merlin' AND event_type = 'resource_allocated' \
                 AND external_id IS NULL"
            ),
            1,
            "allocation must be one factual Merlin event without a Git identity"
        );
        let (event_type, summary, metadata_json) = &events[0];
        assert_eq!(event_type, "resource_allocated");
        assert!(summary.chars().count() <= 500);
        assert!(!summary.contains(RESOURCE_NAME));
        assert!(!summary.contains(NOTES_MARKER));
        assert!(!summary.contains(DESCRIPTION_MARKER));
        let metadata: Value = serde_json::from_str(metadata_json).expect("activity metadata");
        let object = metadata.as_object().expect("metadata object");
        assert_eq!(object.len(), 2);
        assert_eq!(object["resourceId"], Value::String(resource.id.clone()));
        assert_eq!(object["category"], Value::String("llm_api".to_owned()));
        assert!(!metadata_json.contains(RESOURCE_NAME));
        assert!(!metadata_json.contains(NOTES_MARKER));
        assert!(!metadata_json.contains(DESCRIPTION_MARKER));

        (project.id, resource.id, first.id)
    };

    let reopened = open_database(directory.path());
    let allocations = list_project_resource_allocations(&reopened, &project_id)
        .expect("allocations after restart");
    assert_eq!(allocations.len(), 1);
    assert_eq!(allocations[0].id, allocation_id);
    assert_eq!(allocations[0].resource.id, resource_id);
    assert_eq!(allocations[0].notes, NOTES_MARKER);
    assert_eq!(activity_rows(&reopened, &project_id).len(), 1);

    let duplicate = allocate_resource(&reopened, &project_id, &resource_id, "again")
        .expect("duplicate after restart");
    assert_eq!(duplicate.id, allocation_id);
    assert_eq!(
        scalar_count(&reopened, "SELECT count(*) FROM project_activity_events"),
        1,
        "a duplicate allocation must not create a second activity event"
    );
}

#[test]
fn only_owned_non_archived_resources_and_non_archived_projects_can_be_allocated() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project = create_project(&database, PROJECT_NAME);
    let potential = create_resource(
        &database,
        &resource_input("Potential provider", "llm_api", "potential"),
    )
    .expect("create potential resource")
    .resource;
    let archived = create_resource(
        &database,
        &resource_input("Archived provider", "llm_api", "owned"),
    )
    .expect("create resource to archive")
    .resource;
    {
        let connection = Connection::open(database.file_path()).expect("archive connection");
        connection
            .execute(
                "UPDATE resources SET ownership_status = 'archived', \
                    archived_at = '2026-12-02T00:00:00Z', status_before_archive = 'owned' \
                 WHERE id = ?1",
                params![archived.id],
            )
            .expect("mark resource archived");
    }
    let archived_project = create_project(&database, "Archived allocation project");
    ProjectService::new(&database)
        .archive_project(&archived_project.id, Some("Paused"))
        .expect("archive project");

    for (project_id, resource_id, forbidden) in [
        (&project.id, &potential.id, "Potential provider"),
        (&project.id, &archived.id, "Archived provider"),
        (
            &archived_project.id,
            &archived.id,
            "Archived allocation project",
        ),
    ] {
        let error = allocate_resource(&database, project_id, resource_id, "")
            .expect_err("ineligible allocation must be rejected");
        assert_eq!(error.code, AppErrorCode::InvalidResource);
        assert!(!error.message.contains(forbidden));
        assert!(!error.message.contains(resource_id));
        assert!(!error.message.contains(project_id));
    }

    let missing = allocate_resource(
        &database,
        "11111111-1111-4111-8111-111111111111",
        &archived.id,
        "",
    )
    .expect_err("missing project rejected");
    assert_eq!(missing.code, AppErrorCode::InvalidResource);
    assert!(!missing.message.contains(&archived.id));

    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM resource_project_allocations"
        ),
        0,
        "rejected allocations must leave no join"
    );
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM project_activity_events WHERE event_type = 'resource_allocated'"
        ),
        0,
        "rejected allocations must leave no allocation activity"
    );
}

#[test]
fn allocation_and_removal_never_change_consumption_readiness_or_credentials() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project = create_project(&database, PROJECT_NAME);
    let resource = create_resource(
        &database,
        &resource_input(RESOURCE_NAME, "llm_api", "owned"),
    )
    .expect("create resource")
    .resource;
    create_resource_account(&database, &resource.id, &account_input("Primary account"))
        .expect("create account");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &merlin::services::allowances::AllowanceCreateInput {
            name: "Plan".to_owned(),
            scope: "resource_shared".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            initial_amount: Some("100".to_owned()),
            consumed_amount: Some("0".to_owned()),
            remaining_amount: Some("90".to_owned()),
            unit: "credits".to_owned(),
            reset_type: "none".to_owned(),
            reset_at: None,
            expires_at: Some("2027-01-31T00:00:00Z".to_owned()),
            status: "expected".to_owned(),
            aggregation_group: None,
            aggregation_basis: None,
            notes: "Descriptive source terms".to_owned(),
        },
    )
    .expect("create allowance");
    record_resource_usage(
        &database,
        &resource.id,
        &allowance.id,
        &UsageRecordCreateInput {
            amount: "10".to_owned(),
            recorded_at: None,
            stated_remaining_amount: Some("80".to_owned()),
            notes: String::new(),
        },
    )
    .expect("record manual usage");

    let before = get_resource(&database, &resource.id).expect("detail before");
    assert_eq!(before.resource.readiness, ReadinessState::Unknown);
    let before_remaining = before.shared_allowances[0].remaining_amount.clone();
    let before_status = before.shared_allowances[0].status;
    let before_usage = before.usage_records.len();
    let before_accounts = before.accounts.len();

    let allocation = allocate_resource(&database, &project.id, &resource.id, NOTES_MARKER)
        .expect("allocate resource");
    assert_eq!(allocation.accounts.len(), 1);
    assert_eq!(allocation.accounts[0].label, "Primary account");

    let after = get_resource(&database, &resource.id).expect("detail after allocation");
    assert_eq!(after.resource.readiness, before.resource.readiness);
    assert_eq!(
        after.shared_allowances[0].remaining_amount,
        before_remaining
    );
    assert_eq!(after.shared_allowances[0].status, before_status);
    assert_eq!(after.usage_records.len(), before_usage);
    assert_eq!(after.accounts.len(), before_accounts);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        1
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        1
    );
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM api_keys"), 0);

    remove_resource_allocation(&database, &project.id, &resource.id).expect("remove allocation");
    let after_removal = get_resource(&database, &resource.id).expect("detail after removal");
    assert_eq!(after_removal.resource.readiness, before.resource.readiness);
    assert_eq!(
        after_removal.shared_allowances[0].remaining_amount,
        before_remaining
    );
    assert_eq!(after_removal.usage_records.len(), before_usage);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        1
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        1
    );

    let projects = ProjectService::new(&database)
        .list_projects()
        .expect("list projects");
    assert_eq!(
        projects
            .iter()
            .find(|summary| summary.id == project.id)
            .expect("project")
            .resources_allocated,
        0
    );
}

#[test]
fn removal_keeps_resource_project_and_accounts_and_records_only_resource_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (project_id, resource_id) = {
        let database = open_database(directory.path());
        let project = create_project(&database, PROJECT_NAME);
        let resource = create_resource(
            &database,
            &resource_input(RESOURCE_NAME, "llm_api", "owned"),
        )
        .expect("create resource")
        .resource;
        create_resource_account(&database, &resource.id, &account_input("Primary account"))
            .expect("create account");
        allocate_resource(&database, &project.id, &resource.id, NOTES_MARKER).expect("allocate");

        let project_summary = ProjectService::new(&database)
            .get_project(&project.id)
            .expect("project summary");
        assert_eq!(project_summary.resources_allocated, 1);
        let resource_projects = list_resource_project_allocations(&database, &resource.id)
            .expect("resource project allocations");
        assert_eq!(resource_projects.len(), 1);
        assert_eq!(resource_projects[0].project_name, PROJECT_NAME);

        remove_resource_allocation(&database, &project.id, &resource.id)
            .expect("remove allocation");
        assert_eq!(
            scalar_count(
                &database,
                "SELECT count(*) FROM resource_project_allocations"
            ),
            0
        );
        assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 1);
        assert_eq!(scalar_count(&database, "SELECT count(*) FROM projects"), 1);
        assert_eq!(
            scalar_count(&database, "SELECT count(*) FROM resource_accounts"),
            1
        );
        assert_eq!(
            scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
            1,
            "removal must not fabricate project activity"
        );
        let detail = get_resource(&database, &resource.id).expect("detail after removal");
        assert!(detail
            .history
            .iter()
            .any(|event| event.event_type == ResourceHistoryEventType::ResourceUnallocated));
        let history_text = detail
            .history
            .iter()
            .map(|event| event.summary.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!history_text.contains(NOTES_MARKER));

        let missing = remove_resource_allocation(&database, &project.id, &resource.id)
            .expect_err("second removal rejected");
        assert_eq!(missing.code, AppErrorCode::InvalidResource);
        assert!(!missing.message.contains(&project.id));
        assert!(!missing.message.contains(&resource.id));
        (project.id, resource.id)
    };

    let reopened = open_database(directory.path());
    assert!(list_project_resource_allocations(&reopened, &project_id)
        .expect("allocations after restart")
        .is_empty());
    let detail = get_resource(&reopened, &resource_id).expect("resource after restart");
    assert_eq!(detail.resource.ownership, OwnershipStatus::Owned);
    assert_eq!(detail.accounts.len(), 1);
    assert_eq!(detail.history.len(), 4);
    assert!(detail
        .history
        .iter()
        .any(|event| event.event_type == ResourceHistoryEventType::ResourceAllocated));
    assert!(detail
        .history
        .iter()
        .any(|event| event.event_type == ResourceHistoryEventType::ResourceUnallocated));
    assert_eq!(
        ProjectService::new(&reopened)
            .get_project(&project_id)
            .expect("project after restart")
            .resources_allocated,
        0
    );
}

#[test]
fn project_list_count_is_join_count_not_usage_and_opening_fabricates_nothing() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let first = create_project(&database, "First project");
    let second = create_project(&database, "Second project");
    let resource_a = create_resource(
        &database,
        &resource_input("Resource A", "ai_coding", "owned"),
    )
    .expect("create resource A")
    .resource;
    let resource_b = create_resource(
        &database,
        &resource_input("Resource B", "other_developer", "owned"),
    )
    .expect("create resource B")
    .resource;

    allocate_resource(&database, &first.id, &resource_a.id, "").expect("first allocation");
    allocate_resource(&database, &first.id, &resource_b.id, "").expect("second allocation");

    let allowance = create_resource_allowance(
        &database,
        &resource_a.id,
        &merlin::services::allowances::AllowanceCreateInput {
            name: "Usage-heavy allowance".to_owned(),
            scope: "resource_shared".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            initial_amount: Some("1000".to_owned()),
            consumed_amount: Some("950".to_owned()),
            remaining_amount: Some("50".to_owned()),
            unit: "credits".to_owned(),
            reset_type: "none".to_owned(),
            reset_at: None,
            expires_at: None,
            status: "expected".to_owned(),
            aggregation_group: None,
            aggregation_basis: None,
            notes: String::new(),
        },
    )
    .expect("create allowance");
    record_resource_usage(
        &database,
        &resource_a.id,
        &allowance.id,
        &UsageRecordCreateInput {
            amount: "950".to_owned(),
            recorded_at: None,
            stated_remaining_amount: Some("50".to_owned()),
            notes: String::new(),
        },
    )
    .expect("record usage");

    let before_allocation_count = scalar_count(
        &database,
        "SELECT count(*) FROM resource_project_allocations",
    );
    let before_activity_count =
        scalar_count(&database, "SELECT count(*) FROM project_activity_events");
    let before_usage_count = scalar_count(&database, "SELECT count(*) FROM usage_records");

    list_project_resource_allocations(&database, &first.id).expect("open allocations");
    ProjectService::new(&database)
        .get_project(&first.id)
        .expect("open project");
    ProjectService::new(&database)
        .list_projects()
        .expect("list projects");
    get_resource(&database, &resource_a.id).expect("open resource");

    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM resource_project_allocations"
        ),
        before_allocation_count,
        "opening views must not create allocations"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        before_activity_count,
        "opening views must not create activity"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        before_usage_count,
        "opening views must not create consumption"
    );

    let projects = ProjectService::new(&database)
        .list_projects()
        .expect("project counts");
    let first_summary = projects
        .iter()
        .find(|project| project.id == first.id)
        .expect("first project");
    assert_eq!(first_summary.resources_allocated, 2);
    assert_ne!(first_summary.resources_allocated as i64, 950);
    let second_summary = projects
        .iter()
        .find(|project| project.id == second.id)
        .expect("second project");
    assert_eq!(second_summary.resources_allocated, 0);
}

#[test]
fn foreign_key_boundaries_remove_only_the_allocation_join() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project = create_project(&database, PROJECT_NAME);
    let resource = create_resource(
        &database,
        &resource_input(RESOURCE_NAME, "llm_api", "owned"),
    )
    .expect("create resource")
    .resource;
    allocate_resource(&database, &project.id, &resource.id, "").expect("allocate");
    archive_resource(&database, &resource.id, None).expect("archive before purge");

    {
        let connection = Connection::open(database.file_path()).expect("deletion connection");
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .expect("enable foreign keys");
        connection
            .execute("DELETE FROM resources WHERE id = ?1", params![resource.id])
            .expect("explicit parent deletion after archive");
    }
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM resource_project_allocations"
        ),
        0
    );
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM projects"), 1);
    assert_eq!(
        ProjectService::new(&database)
            .get_project(&project.id)
            .expect("project remains")
            .resources_allocated,
        0
    );
}
