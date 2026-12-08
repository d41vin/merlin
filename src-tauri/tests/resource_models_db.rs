use std::path::Path;

use merlin::commands::resources::{
    add_resource_model_association, claim_resource, create_resource, create_resource_allowance,
    create_resource_model, get_resource, record_resource_usage, remove_resource_model_association,
    set_resource_model_active, update_resource_model, update_resource_model_association,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::allowances::{AllowanceCreateInput, AllowanceStatus};
use merlin::services::resource_models::{
    ModelAssociationCreateInput, ModelAssociationOutcome, ModelAssociationUpdateInput,
    ModelRelationship, ResourceModelCreateInput, ResourceModelUpdateInput,
};
use merlin::services::resources::{
    OwnershipStatus, ReadinessState, ResourceCreateInput, ResourceSummary,
};
use merlin::services::usage::UsageRecordCreateInput;
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const PROJECT_ID: &str = "11111111-1111-4111-8111-111111111111";
const SECOND_PROJECT_ID: &str = "22222222-2222-4222-8222-222222222222";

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

fn create(database: &AppDatabase, name: &str, category: &str, ownership: &str) -> ResourceSummary {
    create_resource(database, &resource_input(name, category, ownership))
        .expect("create resource")
        .resource
}

fn insert_project(database: &AppDatabase, id: &str, name: &str, status: &str) {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute(
            "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
             VALUES (?1, ?2, '', ?3, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
            params![id, name, status],
        )
        .expect("insert project");
}

fn model_input(name: &str, active: bool) -> ResourceModelCreateInput {
    ResourceModelCreateInput {
        name: name.to_owned(),
        description: String::new(),
        pricing_note: String::new(),
        active,
    }
}

fn association_input(project_id: &str, relationship: &str) -> ModelAssociationCreateInput {
    ModelAssociationCreateInput {
        project_id: project_id.to_owned(),
        relationship: relationship.to_owned(),
        notes: String::new(),
    }
}

fn allowance_input(name: &str, initial: &str, remaining: &str) -> AllowanceCreateInput {
    AllowanceCreateInput {
        name: name.to_owned(),
        scope: "resource_shared".to_owned(),
        account_id: None,
        overrides_allowance_id: None,
        initial_amount: Some(initial.to_owned()),
        consumed_amount: Some("0".to_owned()),
        remaining_amount: Some(remaining.to_owned()),
        unit: "credits".to_owned(),
        reset_type: "none".to_owned(),
        reset_at: None,
        expires_at: Some("2027-01-31T00:00:00Z".to_owned()),
        status: "expected".to_owned(),
        aggregation_group: None,
        aggregation_basis: None,
        notes: "Descriptive source terms".to_owned(),
    }
}

#[test]
fn v21_database_upgrades_to_v23_with_model_tables_and_preserved_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V21 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(21))
            .run(&mut connection)
            .expect("apply migrations through V21");
        connection
            .execute(
                "INSERT INTO resources (\
                    id, name, name_normalized, description, category, ownership_status, \
                    product_info, source_url, claimed_at, archived_at, archive_reason, \
                    status_before_archive, created_at, updated_at\
                 ) VALUES ('33333333-3333-4333-8333-333333333333', 'Preserved provider', \
                    'preserved provider', '', 'llm_api', 'owned', '', NULL, NULL, NULL, NULL, \
                    NULL, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert resource");
        connection
            .execute(
                "INSERT INTO resource_history_events (\
                    id, resource_id, event_type, summary, metadata_json, occurred_at\
                 ) VALUES ('44444444-4444-4444-8444-444444444444', \
                    '33333333-3333-4333-8333-333333333333', 'credential_created', \
                    'API key added', '{}', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert preserved history");
    }

    let database = open_database(directory.path());
    assert_eq!(migration_count(&database), 27, "history must not duplicate");

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    for table in ["resource_models", "resource_model_project_associations"] {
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
        "resource_models_resource_order_idx",
        "resource_model_project_associations_project_idx",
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

    let model = create_resource_model(
        &database,
        "33333333-3333-4333-8333-333333333333",
        &ResourceModelCreateInput {
            name: "Migrated model".to_owned(),
            description: "Manual entry".to_owned(),
            pricing_note: "Manual note".to_owned(),
            active: true,
        },
    )
    .expect("model event must be accepted");
    assert_eq!(model.name, "Migrated model");

    let detail = get_resource(&database, "33333333-3333-4333-8333-333333333333")
        .expect("preserved resource");
    assert_eq!(detail.history.len(), 2);
    assert_eq!(detail.history[0].summary, "API key added");
    assert_eq!(detail.models.len(), 1);
}

#[test]
fn models_round_trip_validation_and_active_state_across_restart() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (resource_id, active_id, inactive_id) = {
        let database = open_database(directory.path());
        let resource = create(&database, "Claude", "llm_api", "owned");
        let active = create_resource_model(
            &database,
            &resource.id,
            &ResourceModelCreateInput {
                name: "  Claude Sonnet  ".to_owned(),
                description: "  General-purpose model  ".to_owned(),
                pricing_note: "$3 per million input tokens".to_owned(),
                active: true,
            },
        )
        .expect("create active model");
        assert_eq!(active.name, "Claude Sonnet");
        assert_eq!(active.description, "General-purpose model");
        assert_eq!(active.pricing_note, "$3 per million input tokens");
        assert!(active.active);

        let inactive =
            create_resource_model(&database, &resource.id, &model_input("Claude Haiku", false))
                .expect("create inactive model");
        assert!(!inactive.active);

        for invalid in ["   ", "line\nbreak", &"x".repeat(121)] {
            assert_eq!(
                create_resource_model(&database, &resource.id, &model_input(invalid, true))
                    .expect_err("invalid model name")
                    .code,
                AppErrorCode::InvalidResource
            );
        }

        let updated = update_resource_model(
            &database,
            &resource.id,
            &active.id,
            &ResourceModelUpdateInput {
                name: "Claude Sonnet 4".to_owned(),
                description: "Updated description".to_owned(),
                pricing_note: "Updated manual note".to_owned(),
            },
        )
        .expect("update model");
        assert_eq!(updated.name, "Claude Sonnet 4");
        assert!(updated.active);

        let deactivated = set_resource_model_active(&database, &resource.id, &active.id, false)
            .expect("deactivate model");
        assert!(!deactivated.active);
        let reactivated = set_resource_model_active(&database, &resource.id, &active.id, true)
            .expect("reactivate model");
        assert!(reactivated.active);

        let detail = get_resource(&database, &resource.id).expect("detail");
        assert_eq!(detail.models.len(), 2);
        assert!(detail.models.iter().any(|model| model.id == active.id));
        assert!(detail
            .models
            .iter()
            .any(|model| model.id == inactive.id && !model.active));
        (resource.id, active.id, inactive.id)
    };

    let reopened = open_database(directory.path());
    let detail = get_resource(&reopened, &resource_id).expect("detail after restart");
    assert_eq!(detail.models.len(), 2);
    let persisted = detail
        .models
        .iter()
        .find(|model| model.id == active_id)
        .expect("active model persisted");
    assert_eq!(persisted.name, "Claude Sonnet 4");
    assert_eq!(persisted.pricing_note, "Updated manual note");
    assert!(persisted.active);
    let persisted_inactive = detail
        .models
        .iter()
        .find(|model| model.id == inactive_id)
        .expect("inactive model persisted");
    assert!(!persisted_inactive.active);
}

#[test]
fn project_associations_dedupe_update_remove_and_restart() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (resource_id, model_id, second_model_id, association_id) = {
        let database = open_database(directory.path());
        let resource = create(&database, "Claude", "llm_api", "owned");
        insert_project(&database, PROJECT_ID, "Merlin", "active");
        insert_project(&database, SECOND_PROJECT_ID, "Archived project", "archived");
        let model =
            create_resource_model(&database, &resource.id, &model_input("Claude Sonnet", true))
                .expect("create model");
        let second_model =
            create_resource_model(&database, &resource.id, &model_input("Claude Haiku", false))
                .expect("create second model");

        let first = add_resource_model_association(
            &database,
            &resource.id,
            &model.id,
            &ModelAssociationCreateInput {
                project_id: PROJECT_ID.to_owned(),
                relationship: "uses".to_owned(),
                notes: "Harness preference is descriptive".to_owned(),
            },
        )
        .expect("add association");
        assert_eq!(first.outcome, ModelAssociationOutcome::Created);
        assert_eq!(first.association.project_name, "Merlin");
        assert_eq!(first.association.relationship, ModelRelationship::Uses);

        let duplicate = add_resource_model_association(
            &database,
            &resource.id,
            &model.id,
            &association_input(PROJECT_ID, "prefers"),
        )
        .expect("dedupe association");
        assert_eq!(duplicate.outcome, ModelAssociationOutcome::Existing);
        assert_eq!(duplicate.association.id, first.association.id);
        assert_eq!(
            scalar_count(
                &database,
                "SELECT count(*) FROM resource_model_project_associations"
            ),
            1
        );

        let updated = update_resource_model_association(
            &database,
            &resource.id,
            &model.id,
            &first.association.id,
            &ModelAssociationUpdateInput {
                relationship: "prefers".to_owned(),
                notes: "Updated descriptive note".to_owned(),
            },
        )
        .expect("update association");
        assert_eq!(updated.relationship, ModelRelationship::Prefers);
        assert_eq!(updated.notes, "Updated descriptive note");
        assert_eq!(updated.project_name, "Merlin");

        for (model_id, project_id, relationship) in [
            (&model.id, SECOND_PROJECT_ID, "uses"),
            (&model.id, "not-a-project-id", "uses"),
            (&second_model.id, PROJECT_ID, "uses"),
            (&model.id, PROJECT_ID, "measures"),
        ] {
            let error = add_resource_model_association(
                &database,
                &resource.id,
                model_id,
                &association_input(project_id, relationship),
            )
            .expect_err("invalid association rejected");
            assert_eq!(error.code, AppErrorCode::InvalidResource);
        }

        assert_eq!(
            add_resource_model_association(
                &database,
                &resource.id,
                &second_model.id,
                &association_input(PROJECT_ID, "uses"),
            )
            .expect_err("inactive model rejected")
            .code,
            AppErrorCode::InvalidResource
        );

        let detail = get_resource(&database, &resource.id).expect("detail");
        let model_detail = detail
            .models
            .iter()
            .find(|item| item.id == model.id)
            .expect("model detail");
        assert_eq!(model_detail.associations.len(), 1);
        assert_eq!(model_detail.associations[0].project_name, "Merlin");
        assert_eq!(
            model_detail.associations[0].relationship,
            ModelRelationship::Prefers
        );

        remove_resource_model_association(
            &database,
            &resource.id,
            &model.id,
            &first.association.id,
        )
        .expect("remove association");
        assert_eq!(
            scalar_count(
                &database,
                "SELECT count(*) FROM resource_model_project_associations"
            ),
            0
        );
        assert_eq!(
            remove_resource_model_association(
                &database,
                &resource.id,
                &model.id,
                &first.association.id,
            )
            .expect_err("missing association rejected")
            .code,
            AppErrorCode::InvalidResource
        );
        (resource.id, model.id, second_model.id, first.association.id)
    };

    let reopened = open_database(directory.path());
    let detail = get_resource(&reopened, &resource_id).expect("detail after restart");
    let model_detail = detail
        .models
        .iter()
        .find(|item| item.id == model_id)
        .expect("model persisted");
    assert!(model_detail.associations.is_empty());
    assert!(detail
        .models
        .iter()
        .any(|item| item.id == second_model_id && !item.active));
    assert!(detail
        .projects
        .iter()
        .any(|project| project.id == PROJECT_ID));
    assert!(!detail
        .projects
        .iter()
        .any(|project| project.id == SECOND_PROJECT_ID));
    assert_eq!(
        remove_resource_model_association(&reopened, &resource_id, &model_id, &association_id)
            .expect_err("removed association stays removed")
            .code,
        AppErrorCode::InvalidResource
    );
}

#[test]
fn models_and_associations_never_change_readiness_allowances_usage_or_activity() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Claude", "llm_api", "owned");
    insert_project(&database, PROJECT_ID, "Merlin", "active");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Plan", "100", "90"),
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
    .expect("record usage");

    let before = get_resource(&database, &resource.id).expect("detail before");
    assert_eq!(before.resource.readiness, ReadinessState::Unknown);
    assert_eq!(before.shared_allowances.len(), 1);
    assert_eq!(
        before.shared_allowances[0].status,
        AllowanceStatus::Expected
    );
    assert_eq!(
        before.shared_allowances[0].remaining_amount.as_deref(),
        Some("80")
    );
    assert_eq!(before.usage_records.len(), 1);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        1
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        1
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        0
    );

    let model = create_resource_model(&database, &resource.id, &model_input("Claude Sonnet", true))
        .expect("create model");
    let association = add_resource_model_association(
        &database,
        &resource.id,
        &model.id,
        &association_input(PROJECT_ID, "uses"),
    )
    .expect("add association");

    let after = get_resource(&database, &resource.id).expect("detail after");
    assert_eq!(after.resource.readiness, before.resource.readiness);
    assert_eq!(
        after.shared_allowances[0].id,
        before.shared_allowances[0].id
    );
    assert_eq!(
        after.shared_allowances[0].status,
        before.shared_allowances[0].status
    );
    assert_eq!(
        after.shared_allowances[0].remaining_amount,
        before.shared_allowances[0].remaining_amount
    );
    assert_eq!(after.usage_records.len(), before.usage_records.len());
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        1
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        1
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        0,
        "a descriptive association must not create project activity"
    );
    assert_eq!(after.models.len(), 1);
    assert_eq!(after.models[0].associations.len(), 1);

    remove_resource_model_association(
        &database,
        &resource.id,
        &model.id,
        &association.association.id,
    )
    .expect("remove association");
    let after_removal = get_resource(&database, &resource.id).expect("detail after removal");
    assert_eq!(after_removal.resource.readiness, before.resource.readiness);
    assert_eq!(
        after_removal.shared_allowances[0].remaining_amount,
        before.shared_allowances[0].remaining_amount
    );
    assert_eq!(after_removal.usage_records.len(), 1);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        0
    );
}

#[test]
fn non_credit_resources_stay_usable_without_models_allowances_or_usage() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Local MCP server", "other_developer", "owned");
    assert_eq!(resource.readiness, ReadinessState::Unknown);

    let detail = get_resource(&database, &resource.id).expect("detail");
    assert!(detail.models.is_empty());
    assert!(detail.shared_allowances.is_empty());
    assert!(detail.account_allowances.is_empty());
    assert!(detail.usage_records.is_empty());
    assert_eq!(detail.resource.readiness, ReadinessState::Unknown);
    assert_ne!(detail.resource.readiness, ReadinessState::Available);

    let updated = update_resource_model(
        &database,
        &resource.id,
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        &ResourceModelUpdateInput {
            name: "Missing".to_owned(),
            description: String::new(),
            pricing_note: String::new(),
        },
    );
    assert_eq!(
        updated.expect_err("missing model rejected").code,
        AppErrorCode::InvalidResource
    );

    let renamed = merlin::commands::resources::update_resource(
        &database,
        &resource.id,
        &merlin::services::resources::ResourceUpdateInput {
            name: "Local MCP server renamed".to_owned(),
            description: "Still a non-credit resource".to_owned(),
            category: "other_developer".to_owned(),
            product_info: String::new(),
            source_url: None,
        },
    )
    .expect("non-credit resource remains editable");
    assert_eq!(renamed.name, "Local MCP server renamed");
    assert!(get_resource(&database, &resource.id)
        .expect("detail after update")
        .models
        .is_empty());
}

#[test]
fn reward_claim_reuses_one_resource_and_one_source_balance() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let created = create_resource(
        &database,
        &ResourceCreateInput {
            name: "Hackathon reward".to_owned(),
            description: "Unclaimed promotional offer".to_owned(),
            category: "llm_api".to_owned(),
            ownership: "potential".to_owned(),
            product_info: String::new(),
            source_url: Some("https://example.com/hackathon".to_owned()),
        },
    )
    .expect("create potential reward")
    .resource;
    merlin::commands::resources::add_resource_reference(
        &database,
        &created.id,
        "Reward terms",
        "https://example.com/hackathon/terms",
    )
    .expect("add reward reference");
    let allowance = create_resource_allowance(
        &database,
        &created.id,
        &AllowanceCreateInput {
            name: "Awarded hackathon credits".to_owned(),
            scope: "resource_shared".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            initial_amount: Some("500".to_owned()),
            consumed_amount: Some("0".to_owned()),
            remaining_amount: Some("500".to_owned()),
            unit: "credits".to_owned(),
            reset_type: "none".to_owned(),
            reset_at: None,
            expires_at: Some("2027-01-31T00:00:00Z".to_owned()),
            status: "expected".to_owned(),
            aggregation_group: None,
            aggregation_basis: None,
            notes: "Redemption restrictions are descriptive".to_owned(),
        },
    )
    .expect("awarded amount uses the allowance source balance");

    let claimed = claim_resource(&database, &created.id).expect("claim reward");
    assert_eq!(claimed.id, created.id);
    assert_eq!(claimed.ownership, OwnershipStatus::Owned);
    assert!(claimed.claimed_at.is_some());
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 1);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        1
    );

    let detail = get_resource(&database, &created.id).expect("detail after claim");
    assert_eq!(detail.references.len(), 1);
    assert_eq!(detail.shared_allowances.len(), 1);
    assert_eq!(detail.shared_allowances[0].id, allowance.id);
    assert_eq!(
        detail.shared_allowances[0].remaining_amount.as_deref(),
        Some("500")
    );
    assert_eq!(
        detail.shared_allowances[0].expires_at.as_deref(),
        Some("2027-01-31T00:00:00Z")
    );
    assert_eq!(detail.shared_allowances[0].aggregation_basis, None);
    assert!(detail.models.is_empty());

    create_resource_model(&database, &created.id, &model_input("Reward model", true))
        .expect("models are optional");
    let after_model = get_resource(&database, &created.id).expect("detail after model");
    assert_eq!(after_model.shared_allowances.len(), 1);
    assert_eq!(
        after_model.shared_allowances[0].remaining_amount.as_deref(),
        Some("500")
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        1,
        "creating a model must not duplicate the reward balance"
    );
}
