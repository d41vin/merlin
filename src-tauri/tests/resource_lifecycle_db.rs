use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use merlin::commands::launch_actions::create_resource_launch_action;
use merlin::commands::resources::{
    allocate_resource, archive_resource, archive_resource_account, create_resource,
    create_resource_account, create_resource_allowance, create_resource_model, get_resource,
    list_resource_trash, purge_resource, purge_resource_account, purge_resource_allowance,
    record_resource_usage, remove_resource_allocation, restore_resource, restore_resource_account,
    restore_resource_allowance, trash_resource_allowance, update_resource_allowance,
};
use merlin::db::AppDatabase;
use merlin::error::{AppError, AppErrorCode};
use merlin::security::credentials::{
    delete_production_secret, get_production_secret, set_production_secret, CredentialReference,
};
use merlin::services::allowances::{AllowanceCreateInput, AllowanceStatus, AllowanceUpdateInput};
use merlin::services::launch_actions::LaunchActionInput;
use merlin::services::projects::ProjectService;
use merlin::services::resource_accounts::{AccountStatus, ResourceAccountCreateInput};
use merlin::services::resource_attachments::{
    ResourceAttachmentImportOutcome, ResourceAttachmentService,
};
use merlin::services::resource_lifecycle::{
    CredentialDeleter, ResourceLifecycleService, TrashEntryKind,
};
use merlin::services::resource_models::ResourceModelCreateInput;
use merlin::services::resources::{
    OwnershipStatus, ResourceCreateInput, ResourceHistoryEventType, ResourceListFilters,
    ResourceSummary,
};
use merlin::services::usage::UsageRecordCreateInput;
use refinery::Target;
use rusqlite::{params, Connection};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const HISTORY_CANARY: &str = "lifecycle-canary-7b41";
const ARCHIVE_REASON_CANARY: &str = "archive reason canary 9d2c";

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

fn days_ago(days: i64) -> String {
    (OffsetDateTime::now_utc() - Duration::days(days))
        .format(&Rfc3339)
        .expect("format timestamp")
}

fn resource_input(name: &str, ownership: &str) -> ResourceCreateInput {
    ResourceCreateInput {
        name: name.to_owned(),
        description: String::new(),
        category: "ai_coding".to_owned(),
        ownership: ownership.to_owned(),
        product_info: String::new(),
        source_url: None,
    }
}

fn create(database: &AppDatabase, name: &str) -> ResourceSummary {
    create_resource(database, &resource_input(name, "owned"))
        .expect("create resource")
        .resource
}

fn account_input(label: &str, status: &str) -> ResourceAccountCreateInput {
    ResourceAccountCreateInput {
        label: label.to_owned(),
        email: None,
        notes: String::new(),
        status: status.to_owned(),
    }
}

fn allowance_input(name: &str, account_id: Option<&str>) -> AllowanceCreateInput {
    AllowanceCreateInput {
        name: name.to_owned(),
        scope: if account_id.is_some() {
            "account_specific".to_owned()
        } else {
            "resource_shared".to_owned()
        },
        account_id: account_id.map(str::to_owned),
        overrides_allowance_id: None,
        initial_amount: Some("100".to_owned()),
        consumed_amount: Some("25".to_owned()),
        remaining_amount: Some("75".to_owned()),
        unit: "credits".to_owned(),
        reset_type: "none".to_owned(),
        reset_at: None,
        expires_at: None,
        status: "expected".to_owned(),
        aggregation_group: None,
        aggregation_basis: None,
        notes: String::new(),
    }
}

fn usage_input(amount: &str) -> UsageRecordCreateInput {
    UsageRecordCreateInput {
        amount: amount.to_owned(),
        recorded_at: None,
        stated_remaining_amount: None,
        notes: String::new(),
    }
}

fn update_input(account_id: &str, overrides: Option<&str>) -> AllowanceUpdateInput {
    AllowanceUpdateInput {
        name: "Override quota".to_owned(),
        scope: "account_specific".to_owned(),
        account_id: Some(account_id.to_owned()),
        overrides_allowance_id: overrides.map(str::to_owned),
        initial_amount: Some("50".to_owned()),
        consumed_amount: Some("5".to_owned()),
        remaining_amount: Some("45".to_owned()),
        unit: "credits".to_owned(),
        reset_type: "none".to_owned(),
        reset_at: None,
        expires_at: None,
        aggregation_group: None,
        aggregation_basis: None,
        notes: String::new(),
    }
}

fn backdate_resource(database: &AppDatabase, resource_id: &str, archived_at: &str) {
    let connection = Connection::open(database.file_path()).expect("backdate connection");
    connection
        .execute(
            "UPDATE resources SET archived_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![resource_id, archived_at],
        )
        .expect("backdate resource archive");
}

fn backdate_account(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    archived_at: &str,
) {
    let connection = Connection::open(database.file_path()).expect("backdate connection");
    connection
        .execute(
            "UPDATE resource_accounts SET archived_at = ?3, updated_at = ?3 \
             WHERE id = ?1 AND resource_id = ?2",
            params![account_id, resource_id, archived_at],
        )
        .expect("backdate account archive");
}

fn backdate_allowance(database: &AppDatabase, allowance_id: &str, trashed_at: &str) {
    let connection = Connection::open(database.file_path()).expect("backdate connection");
    connection
        .execute(
            "UPDATE allowances SET trashed_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![allowance_id, trashed_at],
        )
        .expect("backdate allowance trash");
}

fn event_types(database: &AppDatabase, resource_id: &str) -> Vec<String> {
    get_resource(database, resource_id)
        .expect("resource detail")
        .history
        .into_iter()
        .map(|event| format!("{:?}", event.event_type))
        .collect()
}

#[test]
fn v23_database_upgrades_to_v24_and_backfills_lifecycle_metadata() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    let resource_id = "11111111-1111-4111-8111-111111111111";
    let account_id = "22222222-2222-4222-8222-222222222222";
    {
        let mut connection = Connection::open(&database_path).expect("open V23 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(23))
            .run(&mut connection)
            .expect("apply migrations through V23");
        connection
            .execute(
                "INSERT INTO resources (\
                    id, name, name_normalized, description, category, ownership_status, \
                    product_info, source_url, claimed_at, archived_at, archive_reason, \
                    status_before_archive, created_at, updated_at\
                 ) VALUES (?1, 'Preserved provider', 'preserved provider', '', 'llm_api', \
                    'owned', '', NULL, NULL, NULL, NULL, NULL, \
                    '2026-11-01T00:00:00Z', '2026-11-01T00:00:00Z')",
                params![resource_id],
            )
            .expect("insert resource");
        connection
            .execute(
                "INSERT INTO resource_accounts (\
                    id, resource_id, label, email, notes, account_status, created_at, updated_at\
                 ) VALUES (?1, ?2, 'Legacy archived', NULL, '', 'archived', \
                    '2026-11-01T00:00:00Z', '2026-11-02T00:00:00Z')",
                params![account_id, resource_id],
            )
            .expect("insert archived account");
        connection
            .execute(
                "INSERT INTO resource_history_events (\
                    id, resource_id, event_type, summary, metadata_json, occurred_at\
                 ) VALUES ('33333333-3333-4333-8333-333333333333', ?1, 'resource_created', \
                    'Resource created', '{}', '2026-11-01T00:00:00Z')",
                params![resource_id],
            )
            .expect("insert preserved history");
    }

    let database = open_database(directory.path());
    assert_eq!(migration_count(&database), 27, "migration tip must be V27");

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    for (table, column) in [
        ("resource_accounts", "archived_at"),
        ("resource_accounts", "status_before_archive"),
        ("allowances", "trashed_at"),
        ("allowances", "trash_reason"),
    ] {
        let exists: i64 = connection
            .query_row(
                "SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2",
                params![table, column],
                |row| row.get(0),
            )
            .expect("column existence");
        assert_eq!(exists, 1, "{table}.{column} must exist");
    }
    for trigger in [
        "allowances_shared_trash_guard",
        "resources_purge_guard",
        "allowances_override_insert",
        "allowances_override_update",
    ] {
        let exists: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'trigger' AND name = ?1",
                params![trigger],
                |row| row.get(0),
            )
            .expect("trigger existence");
        assert_eq!(exists, 1, "{trigger} must exist");
    }
    let (archived_at, prior): (String, String) = connection
        .query_row(
            "SELECT archived_at, status_before_archive FROM resource_accounts WHERE id = ?1",
            params![account_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("backfilled account archive metadata");
    assert_eq!(archived_at, "2026-11-02T00:00:00Z");
    assert_eq!(prior, "unassigned");

    let detail = get_resource(&database, resource_id).expect("preserved resource");
    assert_eq!(detail.history.len(), 1);
    assert_eq!(detail.history[0].summary, "Resource created");
    let trash = list_resource_trash(&database).expect("trash list");
    assert_eq!(trash.len(), 1);
    assert_eq!(trash[0].kind, TrashEntryKind::Account);
    assert_eq!(trash[0].id, account_id);
}

#[test]
fn resource_archive_and_restore_preserve_every_dependent_and_survive_restart() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (resource_id, account_id, allowance_id) = {
        let database = open_database(directory.path());
        let project = ProjectService::new(&database)
            .create_project("Lifecycle project", "")
            .expect("create project");
        let resource = create(&database, "Lifecycle provider");
        let account = create_resource_account(
            &database,
            &resource.id,
            &account_input("Primary account", "active"),
        )
        .expect("create account");
        let allowance = create_resource_allowance(
            &database,
            &resource.id,
            &allowance_input("Shared quota", None),
        )
        .expect("create allowance");
        record_resource_usage(&database, &resource.id, &allowance.id, &usage_input("5"))
            .expect("record usage");
        merlin::commands::resources::add_resource_reference(
            &database,
            &resource.id,
            "Docs",
            "https://example.com/docs",
        )
        .expect("add reference");
        create_resource_model(
            &database,
            &resource.id,
            &ResourceModelCreateInput {
                name: "Model".to_owned(),
                description: String::new(),
                pricing_note: String::new(),
                active: true,
            },
        )
        .expect("create model");
        allocate_resource(&database, &project.id, &resource.id, "Keep this allocation")
            .expect("allocate");

        let activity_before =
            scalar_count(&database, "SELECT count(*) FROM project_activity_events");
        let archived = archive_resource(&database, &resource.id, Some("Retired device"))
            .expect("archive resource");
        assert_eq!(archived.ownership, OwnershipStatus::Archived);
        assert_eq!(archived.archive_reason.as_deref(), Some("Retired device"));
        assert_eq!(archived.status_before_archive, Some(OwnershipStatus::Owned));
        assert!(archived.archived_at.is_some());

        let active =
            merlin::commands::resources::list_resources(&database, &ResourceListFilters::default())
                .expect("active list");
        assert!(active.is_empty());
        let archived_list = merlin::commands::resources::list_resources(
            &database,
            &ResourceListFilters {
                ownership: Some(OwnershipStatus::Archived),
                ..ResourceListFilters::default()
            },
        )
        .expect("archived list");
        assert_eq!(archived_list.len(), 1);

        let detail = get_resource(&database, &resource.id).expect("archived detail");
        assert_eq!(detail.accounts.len(), 1);
        assert_eq!(detail.shared_allowances.len(), 1);
        assert_eq!(detail.usage_records.len(), 1);
        assert_eq!(detail.references.len(), 1);
        assert_eq!(detail.models.len(), 1);
        assert_eq!(
            scalar_count(
                &database,
                "SELECT count(*) FROM resource_project_allocations"
            ),
            1,
            "archiving must not delete allocations"
        );
        assert_eq!(
            scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
            activity_before,
            "archiving must not fabricate activity"
        );
        assert_eq!(
            detail.shared_allowances[0].remaining_amount.as_deref(),
            Some("75")
        );
        assert_eq!(
            detail.shared_allowances[0].status,
            AllowanceStatus::Expected
        );
        let types = event_types(&database, &resource.id);
        assert!(types.contains(&"ResourceArchived".to_owned()));
        assert!(types.contains(&"ResourceAllocated".to_owned()));
        (resource.id, account.id, allowance.id)
    };

    {
        let database = open_database(directory.path());
        let detail = get_resource(&database, &resource_id).expect("detail after restart");
        assert_eq!(detail.resource.ownership, OwnershipStatus::Archived);
        assert_eq!(detail.accounts.len(), 1);
        assert_eq!(detail.shared_allowances.len(), 1);
        assert_eq!(detail.usage_records.len(), 1);
        assert_eq!(detail.references.len(), 1);
        assert_eq!(detail.models.len(), 1);

        let restored = restore_resource(&database, &resource_id).expect("restore resource");
        assert_eq!(restored.ownership, OwnershipStatus::Owned);
        assert_eq!(restored.archived_at, None);
        assert_eq!(restored.archive_reason, None);
        assert_eq!(restored.status_before_archive, None);

        let detail = get_resource(&database, &resource_id).expect("restored detail");
        assert_eq!(detail.accounts[0].id, account_id);
        assert_eq!(detail.shared_allowances[0].id, allowance_id);
        assert_eq!(
            detail.shared_allowances[0].remaining_amount.as_deref(),
            Some("75")
        );
        assert_eq!(detail.usage_records.len(), 1);
        assert_eq!(detail.references.len(), 1);
        assert_eq!(detail.models.len(), 1);
        assert!(list_resource_trash(&database).expect("trash").is_empty());
        assert_eq!(
            scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
            1,
            "restore must not fabricate activity"
        );
        let types = event_types(&database, &resource_id);
        assert!(types.contains(&"ResourceRestored".to_owned()));
    }
}

#[test]
fn archived_resource_falls_back_to_a_valid_prior_status_when_metadata_is_missing() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Fallback provider");
    let connection = Connection::open(database.file_path()).expect("fixture connection");
    connection
        .execute(
            "UPDATE resources SET ownership_status = 'archived', archived_at = ?2, \
                status_before_archive = NULL WHERE id = ?1",
            params![resource.id, days_ago(40)],
        )
        .expect("simulate legacy archive");
    drop(connection);

    let restored = restore_resource(&database, &resource.id).expect("restore with fallback");
    assert_eq!(restored.ownership, OwnershipStatus::Potential);
    assert_eq!(restored.claimed_at, None);
}

#[test]
fn account_archive_restore_and_purge_round_trip_with_allowances_and_usage() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Account lifecycle provider");
    let account = create_resource_account(
        &database,
        &resource.id,
        &account_input("Chargeable account", "active"),
    )
    .expect("create account");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Account quota", Some(&account.id)),
    )
    .expect("create account allowance");
    record_resource_usage(&database, &resource.id, &allowance.id, &usage_input("3"))
        .expect("record usage");

    let archived =
        archive_resource_account(&database, &resource.id, &account.id).expect("archive account");
    assert_eq!(archived.status, AccountStatus::Archived);
    let trash = list_resource_trash(&database).expect("trash list");
    assert_eq!(trash.len(), 1);
    assert_eq!(trash[0].kind, TrashEntryKind::Account);
    assert!(!trash[0].purge_eligible);

    assert_eq!(
        purge_resource_account(&database, &resource.id, &account.id, true)
            .expect_err("purge before window")
            .code,
        AppErrorCode::InvalidResource
    );
    let restored =
        restore_resource_account(&database, &resource.id, &account.id).expect("restore account");
    assert_eq!(restored.status, AccountStatus::Active);
    assert!(list_resource_trash(&database).expect("trash").is_empty());
    let detail = get_resource(&database, &resource.id).expect("detail after restore");
    assert_eq!(detail.account_allowances.len(), 1);
    assert_eq!(detail.usage_records.len(), 1);

    archive_resource_account(&database, &resource.id, &account.id).expect("archive again");
    backdate_account(&database, &resource.id, &account.id, &days_ago(31));
    let result = purge_resource_account(&database, &resource.id, &account.id, true)
        .expect("purge archived account");
    assert_eq!(result.kind, TrashEntryKind::Account);
    assert_eq!(result.counts.accounts, 1);
    assert_eq!(result.counts.allowances, 1);
    assert_eq!(result.counts.usage_records, 1);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resources"),
        1,
        "the owning resource must remain"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resource_accounts"),
        0
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        0
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        0
    );
}

#[test]
fn allowance_trash_preserves_sources_and_requires_override_resolution() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Allowance lifecycle provider");
    let account = create_resource_account(
        &database,
        &resource.id,
        &account_input("Override account", "active"),
    )
    .expect("create account");
    let shared = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Shared quota", None),
    )
    .expect("create shared allowance");
    record_resource_usage(&database, &resource.id, &shared.id, &usage_input("10"))
        .expect("record usage");
    let mut override_input = allowance_input("Override quota", Some(&account.id));
    override_input.overrides_allowance_id = Some(shared.id.clone());
    override_input.remaining_amount = Some("45".to_owned());
    let override_allowance = create_resource_allowance(&database, &resource.id, &override_input)
        .expect("create override");

    let blocked = trash_resource_allowance(&database, &resource.id, &shared.id, None)
        .expect_err("shared allowance with override must not silently move");
    assert_eq!(blocked.code, AppErrorCode::InvalidResource);
    assert!(!blocked.message.contains("Shared quota"));
    assert!(get_resource(&database, &resource.id)
        .expect("detail after blocked trash")
        .shared_allowances
        .iter()
        .any(|allowance| allowance.id == shared.id));

    let resolved = update_input(&account.id, None);
    update_resource_allowance(&database, &resource.id, &override_allowance.id, &resolved)
        .expect("explicitly remove the override relationship");

    let trashed = trash_resource_allowance(
        &database,
        &resource.id,
        &shared.id,
        Some("No longer needed"),
    )
    .expect("trash shared allowance");
    assert_eq!(trashed.remaining_amount.as_deref(), Some("75"));
    assert_eq!(trashed.initial_amount.as_deref(), Some("100"));
    assert_eq!(trashed.consumed_amount.as_deref(), Some("25"));

    let detail = get_resource(&database, &resource.id).expect("detail while trashed");
    assert!(detail
        .shared_allowances
        .iter()
        .all(|allowance| allowance.id != shared.id));
    assert!(
        detail.usage_records.is_empty(),
        "trashed allowance usage stays stored but leaves the active view"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM usage_records"),
        1
    );

    let restored =
        restore_resource_allowance(&database, &resource.id, &shared.id).expect("restore allowance");
    assert_eq!(restored.remaining_amount.as_deref(), Some("75"));
    let detail = get_resource(&database, &resource.id).expect("detail after restore");
    assert!(detail
        .shared_allowances
        .iter()
        .any(|allowance| allowance.id == shared.id));
    assert!(!detail.usage_records.is_empty());
    assert!(!detail
        .history
        .iter()
        .any(|event| event.event_type == ResourceHistoryEventType::ResourceArchived));
}

#[test]
fn trash_retention_is_evaluated_only_on_explicit_actions() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let old_resource = create(&database, "Old archive");
    archive_resource(&database, &old_resource.id, None).expect("archive old resource");
    backdate_resource(&database, &old_resource.id, &days_ago(31));

    let active_resource = create(&database, "Recent trash holder");
    let recent_account = create_resource_account(
        &database,
        &active_resource.id,
        &account_input("Recent archived account", "idle"),
    )
    .expect("create account");
    archive_resource_account(&database, &active_resource.id, &recent_account.id)
        .expect("archive recent account");
    let old_allowance = create_resource_allowance(
        &database,
        &active_resource.id,
        &allowance_input("Old trashed allowance", None),
    )
    .expect("create allowance");
    record_resource_usage(
        &database,
        &active_resource.id,
        &old_allowance.id,
        &usage_input("1"),
    )
    .expect("record usage");
    trash_resource_allowance(&database, &active_resource.id, &old_allowance.id, None)
        .expect("trash allowance");
    backdate_allowance(&database, &old_allowance.id, &days_ago(31));

    let trash = list_resource_trash(&database).expect("trash list");
    let resource_entry = trash
        .iter()
        .find(|entry| entry.kind == TrashEntryKind::Resource)
        .expect("resource trash entry");
    assert!(resource_entry.purge_eligible);
    assert!(OffsetDateTime::parse(&resource_entry.purge_after, &Rfc3339).is_ok());
    let account_entry = trash
        .iter()
        .find(|entry| entry.kind == TrashEntryKind::Account)
        .expect("account trash entry");
    assert!(!account_entry.purge_eligible);
    let allowance_entry = trash
        .iter()
        .find(|entry| entry.kind == TrashEntryKind::Allowance)
        .expect("allowance trash entry");
    assert!(allowance_entry.purge_eligible);

    assert_eq!(
        purge_resource_account(&database, &active_resource.id, &recent_account.id, true)
            .expect_err("recent account purge refused")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resource_accounts"),
        1,
        "a refused purge retains the record"
    );
    let restored = restore_resource_account(&database, &active_resource.id, &recent_account.id)
        .expect("restore within the window");
    assert_eq!(restored.status, AccountStatus::Idle);

    assert_eq!(
        purge_resource(&database, &old_resource.id, false)
            .expect_err("confirmation is required")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resources"),
        2,
        "a refused purge deletes nothing"
    );
    let result = purge_resource(&database, &old_resource.id, true).expect("purge old resource");
    assert_eq!(result.kind, TrashEntryKind::Resource);
    assert_eq!(result.counts.history_events, 2);

    let allowance_result =
        purge_resource_allowance(&database, &active_resource.id, &old_allowance.id, true)
            .expect("purge old allowance");
    assert_eq!(allowance_result.kind, TrashEntryKind::Allowance);
    assert_eq!(allowance_result.counts.usage_records, 1);
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM allowances"),
        0
    );
}

#[test]
fn resource_purge_is_refused_while_an_allocation_exists_and_removes_only_the_tree() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project = ProjectService::new(&database)
        .create_project("Keep this project", "Project description")
        .expect("create project");
    let resource = create(&database, "Allocated resource");
    create_resource_account(
        &database,
        &resource.id,
        &account_input("Tree account", "active"),
    )
    .expect("create account");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Tree allowance", None),
    )
    .expect("create allowance");
    record_resource_usage(&database, &resource.id, &allowance.id, &usage_input("2"))
        .expect("record usage");
    allocate_resource(
        &database,
        &project.id,
        &resource.id,
        "must be removed first",
    )
    .expect("allocate");
    archive_resource(&database, &resource.id, None).expect("archive resource");
    backdate_resource(&database, &resource.id, &days_ago(31));

    let refused = purge_resource(&database, &resource.id, true).expect_err("allocation guard");
    assert_eq!(refused.code, AppErrorCode::InvalidResource);
    assert!(!refused.message.contains("Allocated resource"));
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resources"),
        1,
        "allocation guard must retain the resource tree"
    );

    let survivor = create(&database, "Survivor resource");
    create_resource_account(
        &database,
        &survivor.id,
        &account_input("Survivor account", "active"),
    )
    .expect("create survivor account");

    remove_resource_allocation(&database, &project.id, &resource.id).expect("remove allocation");
    let result = purge_resource(&database, &resource.id, true).expect("purge resource tree");
    assert_eq!(result.counts.accounts, 1);
    assert_eq!(result.counts.allowances, 1);
    assert_eq!(result.counts.usage_records, 1);
    assert_eq!(result.counts.allocations, 0, "allocation was removed first");
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resources"),
        1,
        "only the intended resource tree is deleted"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resource_accounts"),
        1,
        "the surviving account must remain"
    );
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM resource_history_events \
         WHERE resource_id = (SELECT id FROM resources LIMIT 1)"
        ),
        2,
        "the surviving resource keeps its own history"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM projects"),
        1,
        "projects are retained"
    );
    assert_eq!(
        ProjectService::new(&database)
            .get_project(&project.id)
            .expect("project remains")
            .resources_allocated,
        0
    );
}

#[derive(Default)]
struct FlakyDeleter {
    attempts: Mutex<Vec<String>>,
    fail_next: AtomicBool,
}

impl CredentialDeleter for FlakyDeleter {
    fn delete(&self, reference: &CredentialReference) -> Result<(), AppError> {
        self.attempts
            .lock()
            .expect("attempt lock")
            .push(reference.as_str().to_owned());
        if self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(AppError {
                code: AppErrorCode::Credential,
                message: "Windows Credential Manager operation failed".to_owned(),
            });
        }
        Ok(())
    }
}

#[test]
fn failed_credential_deletion_retains_metadata_and_retry_succeeds() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Credential retry resource");
    let account = create_resource_account(
        &database,
        &resource.id,
        &account_input("Credential account", "active"),
    )
    .expect("create account");
    archive_resource(&database, &resource.id, None).expect("archive resource");
    backdate_resource(&database, &resource.id, &days_ago(31));

    let reference = CredentialReference::new_production();
    insert_api_key(&database, &resource.id, &account.id, reference.as_str());

    let fake = Arc::new(FlakyDeleter {
        attempts: Mutex::new(Vec::new()),
        fail_next: AtomicBool::new(true),
    });
    let service = ResourceLifecycleService::with_credential_deleter(&database, fake.clone());
    let error = service
        .purge_resource(&resource.id, true)
        .expect_err("first credential deletion fails");
    assert_eq!(error.code, AppErrorCode::Credential);
    assert!(!error.message.contains(reference.as_str()));
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM resources"),
        1,
        "metadata must remain after a failed credential deletion"
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM api_keys"),
        1,
        "the key metadata must remain for a retry"
    );
    assert_eq!(fake.attempts.lock().expect("attempts").len(), 1);

    let result = service
        .purge_resource(&resource.id, true)
        .expect("retry succeeds");
    assert_eq!(result.counts.credentials, 1);
    assert_eq!(fake.attempts.lock().expect("attempts").len(), 2);
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 0);
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM api_keys"), 0);
}

#[cfg(windows)]
#[test]
fn missing_credential_entries_are_treated_as_already_deleted_for_retry_safety() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Missing credential resource");
    let account = create_resource_account(
        &database,
        &resource.id,
        &account_input("Missing credential account", "active"),
    )
    .expect("create account");
    let reference = CredentialReference::new_production();
    insert_api_key(&database, &resource.id, &account.id, reference.as_str());
    archive_resource(&database, &resource.id, None).expect("archive resource");
    backdate_resource(&database, &resource.id, &days_ago(31));

    let result = purge_resource(&database, &resource.id, true)
        .expect("an already missing credential is retry-safe");
    assert_eq!(result.counts.credentials, 1);
    assert_eq!(scalar_count(&database, "SELECT count(*) FROM resources"), 0);
}

#[cfg(windows)]
#[test]
fn purge_deletes_the_windows_credential_manager_entry() {
    struct Cleanup(CredentialReference);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = delete_production_secret(&self.0);
        }
    }

    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Real credential resource");
    let account = create_resource_account(
        &database,
        &resource.id,
        &account_input("Real credential account", "active"),
    )
    .expect("create account");
    let reference = CredentialReference::new_production();
    let _cleanup = Cleanup(reference.clone());
    set_production_secret(&reference, "synthetic-lifecycle-secret-value")
        .expect("set synthetic credential");
    insert_api_key(&database, &resource.id, &account.id, reference.as_str());
    archive_resource(&database, &resource.id, None).expect("archive resource");
    backdate_resource(&database, &resource.id, &days_ago(31));

    purge_resource(&database, &resource.id, true).expect("purge resource");
    let error = get_production_secret(&reference).expect_err("credential must be deleted");
    assert_eq!(error.code, AppErrorCode::CredentialNotFound);
    assert!(!error.message.contains("synthetic-lifecycle-secret-value"));
}

#[test]
fn history_is_chronological_and_never_copies_archive_or_trash_reasons() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "History provider");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("History allowance name", None),
    )
    .expect("create allowance");
    archive_resource(&database, &resource.id, Some(ARCHIVE_REASON_CANARY))
        .expect("archive resource");

    let detail = get_resource(&database, &resource.id).expect("archived detail");
    let types: Vec<ResourceHistoryEventType> = detail
        .history
        .iter()
        .map(|event| event.event_type)
        .collect();
    assert_eq!(
        types,
        [
            ResourceHistoryEventType::ResourceCreated,
            ResourceHistoryEventType::AllowanceCreated,
            ResourceHistoryEventType::ResourceArchived,
        ]
    );
    for event in &detail.history {
        assert!(!event.summary.contains(ARCHIVE_REASON_CANARY));
        assert!(!event.summary.contains("History provider"));
        assert!(!event.summary.contains("History allowance name"));
    }
    restore_resource(&database, &resource.id).expect("restore resource");
    trash_resource_allowance(&database, &resource.id, &allowance.id, Some(HISTORY_CANARY))
        .expect("trash allowance");
    let detail = get_resource(&database, &resource.id).expect("trash detail");
    let types: Vec<ResourceHistoryEventType> = detail
        .history
        .iter()
        .map(|event| event.event_type)
        .collect();
    assert_eq!(
        types,
        [
            ResourceHistoryEventType::ResourceCreated,
            ResourceHistoryEventType::AllowanceCreated,
            ResourceHistoryEventType::ResourceArchived,
            ResourceHistoryEventType::ResourceRestored,
            ResourceHistoryEventType::AllowanceTrashed,
        ]
    );
    for event in &detail.history {
        assert!(!event.summary.contains(HISTORY_CANARY));
        assert!(!event.summary.contains(ARCHIVE_REASON_CANARY));
    }

    let connection = Connection::open(database.file_path()).expect("history inspection");
    let mut statement = connection
        .prepare(
            "SELECT summary, metadata_json FROM resource_history_events ORDER BY occurred_at, rowid",
        )
        .expect("prepare history query");
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .expect("query history")
        .collect::<Result<Vec<_>, _>>()
        .expect("read history");
    for (summary, metadata) in rows {
        assert!(!summary.contains(HISTORY_CANARY));
        assert!(!summary.contains(ARCHIVE_REASON_CANARY));
        assert!(!metadata.contains(HISTORY_CANARY));
        assert!(!metadata.contains(ARCHIVE_REASON_CANARY));
    }
}

#[test]
fn archive_and_trash_do_not_zero_unknown_amounts() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Unknown amount resource");
    let mut unknown = allowance_input("Unknown quota", None);
    unknown.initial_amount = None;
    unknown.consumed_amount = None;
    unknown.remaining_amount = None;
    unknown.status = "unknown".to_owned();
    let allowance =
        create_resource_allowance(&database, &resource.id, &unknown).expect("create allowance");

    archive_resource(&database, &resource.id, None).expect("archive resource");
    let detail = get_resource(&database, &resource.id).expect("archived detail");
    let stored = detail
        .shared_allowances
        .iter()
        .find(|item| item.id == allowance.id)
        .expect("allowance remains");
    assert_eq!(stored.initial_amount, None);
    assert_eq!(stored.consumed_amount, None);
    assert_eq!(stored.remaining_amount, None);
    assert_eq!(stored.status, AllowanceStatus::Unknown);

    restore_resource(&database, &resource.id).expect("restore resource");
    let trashed =
        trash_resource_allowance(&database, &resource.id, &allowance.id, None).expect("trash");
    assert_eq!(trashed.initial_amount, None);
    assert_eq!(trashed.consumed_amount, None);
    assert_eq!(trashed.remaining_amount, None);
    assert_eq!(trashed.status, AllowanceStatus::Unknown);
}

fn insert_api_key(database: &AppDatabase, resource_id: &str, account_id: &str, reference: &str) {
    let connection = Connection::open(database.file_path()).expect("api key connection");
    connection
        .execute(
            "INSERT INTO api_keys (\
                id, resource_id, account_id, label, credential_reference, masked_identifier, \
                last_used_at, archived_at, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, 'Synthetic key', ?4, NULL, NULL, NULL, \
                '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
            params![
                uuid::Uuid::new_v4().to_string(),
                resource_id,
                account_id,
                reference
            ],
        )
        .expect("insert api key metadata");
}

fn import_attachment(
    service: &ResourceAttachmentService<'_>,
    resource_id: &str,
    account_id: Option<&str>,
    source: &Path,
    display_name: &str,
) -> String {
    match service
        .import(
            resource_id,
            account_id,
            source.to_str().expect("source path"),
            Some(display_name),
            true,
        )
        .expect("import resource attachment")
    {
        ResourceAttachmentImportOutcome::Imported { attachment, .. } => attachment.id,
        ResourceAttachmentImportOutcome::Refused { findings, reasons } => {
            panic!("unexpected refusal: {findings:?} {reasons:?}")
        }
    }
}

fn resource_store_files(database: &AppDatabase, resource_id: &str) -> Vec<PathBuf> {
    let directory = database
        .data_directory()
        .join("resource-store")
        .join(resource_id)
        .join("attachments");
    if !directory.is_dir() {
        return Vec::new();
    }
    fs::read_dir(directory)
        .expect("read resource store")
        .map(|entry| entry.expect("resource store entry").path())
        .filter(|path| path.is_file())
        .collect()
}

/// P4-M11 closure: one resource purge after the final attachment and launch-action
/// integration must account for every managed class in a single retry-safe path.
#[test]
fn final_integrated_purge_removes_every_managed_class() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = create(&database, "Full inventory resource");
    let account = create_resource_account(
        &database,
        &resource.id,
        &account_input("Inventory account", "active"),
    )
    .expect("create account");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Inventory quota", None),
    )
    .expect("create allowance");
    record_resource_usage(&database, &resource.id, &allowance.id, &usage_input("4"))
        .expect("record usage");
    create_resource_model(
        &database,
        &resource.id,
        &ResourceModelCreateInput {
            name: "Inventory model".to_owned(),
            description: String::new(),
            pricing_note: String::new(),
            active: true,
        },
    )
    .expect("create model");

    let action = LaunchActionInput {
        name: "Inventory action".to_owned(),
        action_kind: "url".to_owned(),
        executable_path: None,
        arguments: Vec::new(),
        working_directory: None,
        url: Some("https://example.com/inventory".to_owned()),
        folder_path: None,
    };
    create_resource_launch_action(&database, &resource.id, &action).expect("create launch action");

    let service = ResourceAttachmentService::new(&database);
    let active_bytes = b"inventory-active-payload-bytes".to_vec();
    let revision_bytes = b"inventory-revision-payload-bytes".to_vec();
    let trashed_bytes = b"inventory-trashed-payload-bytes".to_vec();
    let active_source = directory.path().join("active.txt");
    fs::write(&active_source, &active_bytes).expect("write active source");
    let revision_source = directory.path().join("revision.txt");
    fs::write(&revision_source, &revision_bytes).expect("write revision source");
    let trashed_source = directory.path().join("trashed.txt");
    fs::write(&trashed_source, &trashed_bytes).expect("write trashed source");

    let active_attachment = import_attachment(
        &service,
        &resource.id,
        Some(&account.id),
        &active_source,
        "Active evidence",
    );
    service
        .replace(
            &resource.id,
            Some(&account.id),
            &active_attachment,
            revision_source.to_str().expect("revision source path"),
            true,
        )
        .expect("create encrypted revision");
    let export_directory = directory.path().join("inventory-exports");
    fs::create_dir(&export_directory).expect("create export directory");
    let export = service
        .export(
            &resource.id,
            Some(&account.id),
            &active_attachment,
            export_directory.to_str().expect("export path"),
        )
        .expect("export completed copy");

    let trashed_attachment = import_attachment(
        &service,
        &resource.id,
        None,
        &trashed_source,
        "Trashed evidence",
    );
    service
        .trash(&resource.id, None, &trashed_attachment, true)
        .expect("move attachment to encrypted trash");

    let staging_directory = directory.path().join("inventory-pending");
    fs::create_dir(&staging_directory).expect("create staging directory");
    let staging_path =
        staging_directory.join(format!(".merlin-export-{}.part", uuid::Uuid::new_v4()));
    fs::write(&staging_path, b"pending export staging bytes").expect("write pending staging");
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute(
                "INSERT INTO attachment_exports (\
                    id, attachment_id, status, staging_path, export_path, content_hash, created_at\
                 ) VALUES (?1, ?2, 'pending', ?3, ?4, 'abcd', '2026-12-08T00:00:00Z')",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    active_attachment,
                    staging_path.to_string_lossy(),
                    export_directory
                        .join("pending-never-completed.txt")
                        .to_string_lossy()
                ],
            )
            .expect("insert pending export row");
    }

    let reference = CredentialReference::new_production();
    insert_api_key(&database, &resource.id, &account.id, reference.as_str());

    archive_resource(&database, &resource.id, None).expect("archive resource");
    backdate_resource(&database, &resource.id, &days_ago(31));

    let fake = Arc::new(FlakyDeleter::default());
    let lifecycle = ResourceLifecycleService::with_credential_deleter(&database, fake.clone());
    let result = lifecycle
        .purge_resource(&resource.id, true)
        .expect("purge every managed class");

    assert_eq!(result.counts.credentials, 1);
    assert_eq!(result.counts.accounts, 1);
    assert_eq!(result.counts.allowances, 1);
    assert_eq!(result.counts.usage_records, 1);
    assert_eq!(result.counts.models, 1);
    assert_eq!(result.counts.launch_actions, 1);
    assert_eq!(result.counts.attachments, 2);
    assert_eq!(result.counts.attachment_revisions, 1);
    assert_eq!(result.counts.attachment_trash, 1);
    assert_eq!(result.counts.attachment_pending_exports, 1);
    assert_eq!(result.counts.attachment_external_exports, 1);
    assert!(result.counts.history_events > 0);
    assert_eq!(result.external_locations, vec![export.export_path.clone()]);
    assert_eq!(fake.attempts.lock().expect("attempts").len(), 1);

    assert!(
        !staging_path.exists(),
        "pending export staging plaintext must be removed"
    );
    assert_eq!(
        fs::read(&export.export_path).expect("completed external export remains"),
        revision_bytes,
        "completed external exports are reported, never recalled"
    );
    assert!(
        resource_store_files(&database, &resource.id).is_empty(),
        "every managed resource attachment file must be removed"
    );
    for table in [
        "resources",
        "resource_accounts",
        "allowances",
        "usage_records",
        "resource_models",
        "launch_actions",
        "attachments",
        "attachment_revisions",
        "attachment_trash",
        "attachment_exports",
        "api_keys",
        "resource_history_events",
    ] {
        assert_eq!(
            scalar_count(&database, &format!("SELECT count(*) FROM {table}")),
            0,
            "{table} must be empty after the integrated purge"
        );
    }
}
