use std::collections::HashSet;
use std::fs;
use std::path::Path;

use merlin::commands::resources::create_resource_account;
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::allowances::AllowanceCreateInput;
use merlin::services::overview::{
    OverviewAttentionItem, OverviewAttentionKind, OverviewService, OverviewSnapshot,
};
use merlin::services::projects::{ProjectService, ProjectStatus, ProjectSummary};
use merlin::services::resource_accounts::ResourceAccountCreateInput;
use merlin::services::resources::{
    ReadinessState, ResourceCreateInput, ResourceListFilters, ResourceService, ResourceSummary,
};
use rusqlite::{params, Connection};
use time::format_description::well_known::Rfc3339;
use time::macros::datetime;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn open_database(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open database")
}

fn date_string(date: Date) -> String {
    date.format(time::macros::format_description!("[year]-[month]-[day]"))
        .expect("format date")
}

fn timestamp(value: OffsetDateTime) -> String {
    value.format(&Rfc3339).expect("format timestamp")
}

fn snapshot_at(database: &AppDatabase, now: OffsetDateTime) -> OverviewSnapshot {
    OverviewService::new(database)
        .snapshot_at(&date_string(now.date()), now)
        .expect("overview snapshot")
}

fn project(database: &AppDatabase, name: &str, status: &str) -> ProjectSummary {
    let service = ProjectService::new(database);
    let created = service.create_project(name, "").expect("create project");
    match status {
        "planned" => created,
        "archived" => service
            .archive_project(&created.id, None)
            .expect("archive project"),
        status => service
            .update_project(&created.id, name, "", status)
            .expect("update project status"),
    }
}

fn resource(database: &AppDatabase, name: &str, ownership: &str) -> ResourceSummary {
    ResourceService::new(database)
        .create(&ResourceCreateInput {
            name: name.to_owned(),
            description: String::new(),
            category: "llm_api".to_owned(),
            ownership: ownership.to_owned(),
            product_info: String::new(),
            source_url: None,
        })
        .expect("create resource")
        .resource
}

fn allowance(
    database: &AppDatabase,
    resource_id: &str,
    status: &str,
    remaining: Option<&str>,
    expires_at: Option<OffsetDateTime>,
) -> String {
    merlin::commands::resources::create_resource_allowance(
        database,
        resource_id,
        &AllowanceCreateInput {
            name: "Shared allowance".to_owned(),
            scope: "resource_shared".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            initial_amount: Some("100".to_owned()),
            consumed_amount: Some("10".to_owned()),
            remaining_amount: remaining.map(str::to_owned),
            unit: "credits".to_owned(),
            reset_type: "none".to_owned(),
            reset_at: None,
            expires_at: expires_at.map(timestamp),
            status: status.to_owned(),
            aggregation_group: None,
            aggregation_basis: None,
            notes: String::new(),
        },
    )
    .expect("create allowance")
    .id
}

fn insert_url_action(
    connection: &Connection,
    owner_type: &str,
    owner_id: &str,
    url: &str,
    created_at: &str,
) {
    connection
        .execute(
            "INSERT INTO launch_actions (\
                id, owner_type, owner_id, name, action_kind, enabled, executable_path, \
                arguments_json, working_directory, url, folder_path, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, 'Open', 'url', 1, NULL, '[]', NULL, ?4, NULL, ?5, ?5)",
            params![
                Uuid::new_v4().to_string(),
                owner_type,
                owner_id,
                url,
                created_at
            ],
        )
        .expect("insert url launch action");
}

fn docs_root_id(connection: &Connection, project_id: &str) -> String {
    connection
        .query_row(
            "SELECT id FROM docs_roots WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .expect("docs root id")
}

#[allow(clippy::too_many_arguments)]
fn insert_sync_operation(
    connection: &Connection,
    project_id: &str,
    docs_root_id: &str,
    state: &str,
    source_path: &str,
    destination_path: &str,
    recovery_detail: Option<&str>,
    created_at: &str,
) {
    connection
        .execute(
            "INSERT INTO sync_operations (\
                operation_id, source_side, destination_side, source_path, destination_path, \
                staging_path, snapshot_path, baseline_hash, expected_source_hash, \
                expected_destination_hash, intended_result_hash, repository_context, state, \
                created_at, updated_at, operation_kind, destination_preexisted, docs_finalized, \
                recovery_detail, project_id, docs_root_id, relative_path\
             ) VALUES (?1, 'repository', 'backup', ?2, ?3, ?4, ?5, ?6, ?6, ?6, ?6, \
                'branch=main', ?7, ?8, ?8, 'propagate', 1, 0, ?9, ?10, ?11, 'docs/note.md')",
            params![
                Uuid::new_v4().to_string(),
                source_path,
                destination_path,
                format!("{source_path}.staging"),
                format!("{destination_path}.snapshot"),
                HASH,
                state,
                created_at,
                recovery_detail,
                project_id,
                docs_root_id
            ],
        )
        .expect("insert sync operation");
}

#[allow(clippy::too_many_arguments)]
fn insert_conflict(
    connection: &Connection,
    project_id: &str,
    docs_root_id: &str,
    relative_path: &str,
    status: &str,
    created_at: &str,
) {
    connection
        .execute(
            "INSERT INTO sync_conflicts (\
                id, project_id, docs_root_id, relative_path, repository_hash, backup_hash, \
                base_hash, repository_head, repository_branch, status, created_at, updated_at, \
                resolution_action, resolved_at, resolved_hash, saved_path, resolved_by\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5, 'repository-head', 'main', ?7, ?8, ?8, \
                ?9, ?10, NULL, NULL, ?11)",
            params![
                Uuid::new_v4().to_string(),
                project_id,
                docs_root_id,
                relative_path,
                HASH,
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                status,
                created_at,
                if status == "resolved" {
                    Some("keep_repository")
                } else {
                    None
                },
                if status == "resolved" {
                    Some(created_at)
                } else {
                    None
                },
                if status == "resolved" {
                    Some("user")
                } else {
                    None
                },
            ],
        )
        .expect("insert sync conflict");
}

fn item<'a>(
    snapshot: &'a OverviewSnapshot,
    kind: OverviewAttentionKind,
    title: &str,
) -> &'a OverviewAttentionItem {
    snapshot
        .attention_items
        .iter()
        .find(|item| item.kind == kind && item.title == title)
        .expect("attention item")
}

fn assert_forbidden_keys_absent(value: &serde_json::Value) {
    const FORBIDDEN_KEYS: &[&str] = &[
        "path",
        "relativePath",
        "projectStorePath",
        "repository",
        "docsRoot",
        "description",
        "notes",
        "arguments",
        "executablePath",
        "workingDirectory",
        "folderPath",
        "credentialReference",
        "maskedIdentifier",
        "metadata",
        "metadataJson",
        "storageReference",
        "encryptionContext",
        "sourceUrl",
        "productInfo",
        "activity",
        "activityEvents",
        "history",
        "attachments",
        "apiKeys",
        "credentials",
    ];
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                assert!(
                    !FORBIDDEN_KEYS.contains(&key.as_str()),
                    "forbidden key {key} leaked"
                );
                assert_forbidden_keys_absent(nested);
            }
        }
        serde_json::Value::Array(values) => {
            for nested in values {
                assert_forbidden_keys_absent(nested);
            }
        }
        _ => {}
    }
}

fn assert_no_canaries(value: &serde_json::Value, canaries: &[&str], paths: &[&Path]) {
    match value {
        serde_json::Value::String(text) => {
            for canary in canaries {
                assert!(!text.contains(canary), "canary {canary} leaked in {text:?}");
            }
            for path in paths {
                let path = path.to_string_lossy();
                assert!(
                    !text.contains(path.as_ref()),
                    "filesystem path leaked in {text:?}"
                );
            }
        }
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                for canary in canaries {
                    assert!(
                        !key.contains(canary),
                        "canary {canary} leaked in key {key:?}"
                    );
                }
                assert_no_canaries(nested, canaries, paths);
            }
        }
        serde_json::Value::Array(values) => {
            for nested in values {
                assert_no_canaries(nested, canaries, paths);
            }
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}

#[test]
fn empty_database_returns_exact_zero_counts_and_no_records() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let now = datetime!(2026-12-15 12:00:00 UTC);
    let snapshot = snapshot_at(&database, now);

    assert_eq!(snapshot.summary.active_project_count, 0);
    assert_eq!(snapshot.summary.resource_count, 0);
    assert_eq!(snapshot.summary.attention_count, 0);
    assert!(snapshot.attention_items.is_empty());

    let command_snapshot =
        merlin::commands::overview::load_overview_snapshot(&database, &date_string(now.date()))
            .expect("command helper");
    assert_eq!(command_snapshot, snapshot);

    let projects = ProjectService::new(&database)
        .list_projects()
        .expect("project list");
    let resources = ResourceService::new(&database)
        .list(&ResourceListFilters::default())
        .expect("resource list");
    assert!(projects.is_empty());
    assert!(resources.is_empty());

    let value = serde_json::to_value(&snapshot).expect("serialize snapshot");
    assert_forbidden_keys_absent(&value);
    assert_eq!(value["summary"]["activeProjectCount"], 0);
    assert_eq!(value["summary"]["resourceCount"], 0);
    assert_eq!(value["summary"]["attentionCount"], 0);
    assert!(value["attentionItems"]
        .as_array()
        .expect("attention items array")
        .is_empty());
}

#[test]
fn populated_database_returns_canonical_ids_exact_counts_readiness_and_ordering() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let now = datetime!(2026-12-15 12:00:00 UTC);
    let today = now.date();
    let created_at = timestamp(now);

    let active = project(&database, "Active project", "active");
    let passive = project(&database, "Passive project", "passive");
    let _planned = project(&database, "Planned project", "planned");
    let archived = project(&database, "Archived project", "planned");

    let available = resource(&database, "Available resource", "owned");
    allowance(
        &database,
        &available.id,
        "expected",
        Some("90"),
        Some(now + Duration::days(2)),
    );
    let unknown = resource(&database, "Unknown resource", "owned");
    allowance(
        &database,
        &unknown.id,
        "unknown",
        None,
        Some(now + Duration::days(3)),
    );
    let potential = resource(&database, "Potential resource", "potential");
    let potential_allowance = allowance(
        &database,
        &potential.id,
        "expected",
        Some("50"),
        Some(now + Duration::days(2)),
    );
    let outside = resource(&database, "Outside resource", "owned");
    allowance(
        &database,
        &outside.id,
        "expected",
        Some("10"),
        Some(now + Duration::days(8)),
    );
    let archived_resource = resource(&database, "Archived resource", "owned");
    allowance(
        &database,
        &archived_resource.id,
        "expected",
        Some("10"),
        Some(now + Duration::days(2)),
    );
    merlin::commands::resources::archive_resource(&database, &archived_resource.id, None)
        .expect("archive resource");

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    for resource in [&available, &unknown, &potential, &outside] {
        insert_url_action(
            &connection,
            "resource",
            &resource.id,
            "https://example.com/open",
            &created_at,
        );
    }

    merlin::commands::todos::create_todo(
        &database,
        Some(&active.id),
        "Due today todo",
        "",
        Some(&date_string(today)),
    )
    .expect("create due today todo");
    merlin::commands::todos::create_todo(
        &database,
        None,
        "Yesterday todo",
        "",
        Some(&date_string(today.previous_day().expect("previous day"))),
    )
    .expect("create overdue todo");
    merlin::commands::todos::create_todo(
        &database,
        Some(&active.id),
        "Future todo",
        "",
        Some(&date_string(today.next_day().expect("next day"))),
    )
    .expect("create future todo");
    let done = merlin::commands::todos::create_todo(
        &database,
        Some(&active.id),
        "Done todo",
        "",
        Some(&date_string(today)),
    )
    .expect("create done todo");
    merlin::commands::todos::set_todo_status(&database, &done.id, "done").expect("complete todo");
    merlin::commands::todos::create_todo(
        &database,
        Some(&archived.id),
        "Archived project todo",
        "",
        Some(&date_string(today)),
    )
    .expect("create archived project todo");
    ProjectService::new(&database)
        .archive_project(&archived.id, None)
        .expect("archive project");
    merlin::commands::todos::create_todo(&database, None, "Undated todo", "", None)
        .expect("create undated todo");

    merlin::commands::milestones::create_milestone(
        &database,
        &active.id,
        "Due soon milestone",
        "",
        Some(&date_string(
            today.checked_add(Duration::days(7)).expect("seven days"),
        )),
    )
    .expect("create due soon milestone");
    merlin::commands::milestones::create_milestone(
        &database,
        &active.id,
        "Too far milestone",
        "",
        Some(&date_string(
            today.checked_add(Duration::days(8)).expect("eight days"),
        )),
    )
    .expect("create far milestone");
    let completed = merlin::commands::milestones::create_milestone(
        &database,
        &active.id,
        "Completed milestone",
        "",
        Some(&date_string(today)),
    )
    .expect("create completed milestone");
    merlin::commands::milestones::set_milestone_status(&database, &completed.id, "completed")
        .expect("complete milestone");
    merlin::commands::milestones::create_milestone(
        &database,
        &active.id,
        "Undated milestone",
        "",
        None,
    )
    .expect("create undated milestone");

    let active_docs_root = docs_root_id(&connection, &active.id);
    let passive_docs_root = docs_root_id(&connection, &passive.id);
    let archived_docs_root = docs_root_id(&connection, &archived.id);
    insert_sync_operation(
        &connection,
        &active.id,
        &active_docs_root,
        "recovery_required",
        "C:\\source\\active.md",
        "C:\\backup\\active.md",
        Some("recovery"),
        &created_at,
    );
    insert_sync_operation(
        &connection,
        &passive.id,
        &passive_docs_root,
        "recovery_required",
        "C:\\source\\passive.md",
        "C:\\backup\\passive.md",
        Some("recovery"),
        &created_at,
    );
    insert_sync_operation(
        &connection,
        &archived.id,
        &archived_docs_root,
        "recovery_required",
        "C:\\source\\archived.md",
        "C:\\backup\\archived.md",
        Some("recovery"),
        &created_at,
    );
    insert_sync_operation(
        &connection,
        &active.id,
        &active_docs_root,
        "prepared",
        "C:\\source\\prepared.md",
        "C:\\backup\\prepared.md",
        None,
        &created_at,
    );
    insert_conflict(
        &connection,
        &active.id,
        &active_docs_root,
        "docs/one.md",
        "open",
        &created_at,
    );
    insert_conflict(
        &connection,
        &active.id,
        &active_docs_root,
        "docs/two.md",
        "open",
        &created_at,
    );
    insert_conflict(
        &connection,
        &passive.id,
        &passive_docs_root,
        "docs/three.md",
        "open",
        &created_at,
    );
    insert_conflict(
        &connection,
        &active.id,
        &active_docs_root,
        "docs/resolved.md",
        "resolved",
        &created_at,
    );
    insert_conflict(
        &connection,
        &archived.id,
        &archived_docs_root,
        "docs/archived.md",
        "open",
        &created_at,
    );

    let snapshot = snapshot_at(&database, now);
    assert_eq!(snapshot.summary.active_project_count, 1);
    assert_eq!(snapshot.summary.resource_count, 4);
    assert_eq!(snapshot.summary.attention_count, 10);
    assert_eq!(
        snapshot.summary.attention_count,
        snapshot.attention_items.len()
    );

    let available_item = item(
        &snapshot,
        OverviewAttentionKind::ResourceExpiring,
        "Available resource",
    );
    assert_eq!(
        available_item.resource_id.as_deref(),
        Some(available.id.as_str())
    );
    assert_eq!(available_item.readiness, Some(ReadinessState::Available));
    let expected_expiry = timestamp(now + Duration::days(2));
    assert_eq!(
        available_item.expires_at.as_deref(),
        Some(expected_expiry.as_str())
    );
    let unknown_item = item(
        &snapshot,
        OverviewAttentionKind::ResourceExpiring,
        "Unknown resource",
    );
    assert_eq!(
        unknown_item.resource_id.as_deref(),
        Some(unknown.id.as_str())
    );
    assert_eq!(unknown_item.readiness, Some(ReadinessState::Unknown));
    let claim_item = item(
        &snapshot,
        OverviewAttentionKind::ResourceClaimDeadline,
        "Potential resource",
    );
    assert_eq!(
        claim_item.id, potential_allowance,
        "claim deadline keeps the canonical allowance ID"
    );
    assert_eq!(
        claim_item.resource_id.as_deref(),
        Some(potential.id.as_str())
    );
    assert_eq!(claim_item.readiness, Some(ReadinessState::Unavailable));
    assert!(!snapshot.attention_items.iter().any(|item| {
        item.resource_id.as_deref() == Some(outside.id.as_str())
            || item.resource_id.as_deref() == Some(archived_resource.id.as_str())
    }));

    let due_today = item(&snapshot, OverviewAttentionKind::TodoDue, "Due today todo");
    assert_eq!(due_today.project_id.as_deref(), Some(active.id.as_str()));
    let overdue = item(&snapshot, OverviewAttentionKind::TodoDue, "Yesterday todo");
    assert_eq!(overdue.project_id, None);
    assert!(!snapshot
        .attention_items
        .iter()
        .any(|item| item.title == "Future todo"
            || item.title == "Done todo"
            || item.title == "Undated todo"
            || item.title == "Archived project todo"));

    let milestone_item = item(
        &snapshot,
        OverviewAttentionKind::MilestoneUpcoming,
        "Due soon milestone",
    );
    assert_eq!(
        milestone_item.project_id.as_deref(),
        Some(active.id.as_str())
    );
    assert!(!snapshot.attention_items.iter().any(|item| {
        item.title == "Too far milestone"
            || item.title == "Completed milestone"
            || item.title == "Undated milestone"
    }));

    let active_recovery = item(
        &snapshot,
        OverviewAttentionKind::SyncRecoveryRequired,
        "Active project",
    );
    assert_eq!(
        active_recovery.project_id.as_deref(),
        Some(active.id.as_str())
    );
    let passive_recovery = item(
        &snapshot,
        OverviewAttentionKind::SyncRecoveryRequired,
        "Passive project",
    );
    assert_eq!(
        passive_recovery.project_id.as_deref(),
        Some(passive.id.as_str())
    );
    assert!(!snapshot
        .attention_items
        .iter()
        .any(|item| item.title == "Archived project"
            && item.kind == OverviewAttentionKind::SyncRecoveryRequired));

    let active_conflicts = item(
        &snapshot,
        OverviewAttentionKind::SyncConflictsOpen,
        "Active project",
    );
    assert_eq!(active_conflicts.conflict_count, Some(2));
    let passive_conflicts = item(
        &snapshot,
        OverviewAttentionKind::SyncConflictsOpen,
        "Passive project",
    );
    assert_eq!(passive_conflicts.conflict_count, Some(1));
    assert!(!snapshot
        .attention_items
        .iter()
        .any(|item| item.title == "Archived project"
            && item.kind == OverviewAttentionKind::SyncConflictsOpen));

    assert_eq!(
        snapshot.attention_items[0].kind,
        OverviewAttentionKind::SyncRecoveryRequired
    );
    assert_eq!(
        snapshot.attention_items[1].kind,
        OverviewAttentionKind::SyncRecoveryRequired
    );
    assert_eq!(
        snapshot.attention_items[2].kind,
        OverviewAttentionKind::SyncConflictsOpen
    );
    assert_eq!(
        snapshot.attention_items[3].kind,
        OverviewAttentionKind::SyncConflictsOpen
    );
    assert_eq!(snapshot.attention_items[4].id, overdue.id);
    assert_eq!(snapshot.attention_items[5].title, "Due today todo");
    assert_eq!(
        snapshot.attention_items.last().map(|item| item.kind),
        Some(OverviewAttentionKind::MilestoneUpcoming)
    );

    let projects = ProjectService::new(&database)
        .list_projects()
        .expect("project list");
    let resources = ResourceService::new(&database)
        .list(&ResourceListFilters::default())
        .expect("resource list");
    let project_ids: HashSet<&str> = projects.iter().map(|project| project.id.as_str()).collect();
    let resource_ids: HashSet<&str> = resources
        .iter()
        .map(|resource| resource.id.as_str())
        .collect();
    for item in &snapshot.attention_items {
        if let Some(project_id) = item.project_id.as_deref() {
            assert!(
                project_ids.contains(project_id),
                "unknown project ID {project_id}"
            );
        }
        if let Some(resource_id) = item.resource_id.as_deref() {
            assert!(
                resource_ids.contains(resource_id),
                "unknown resource ID {resource_id}"
            );
        }
    }
    let canonical_available = resources
        .iter()
        .find(|resource| resource.id == available.id)
        .expect("available resource");
    assert_eq!(canonical_available.readiness, ReadinessState::Available);
    assert_eq!(
        available_item.readiness,
        Some(canonical_available.readiness)
    );
    let canonical_active = projects
        .iter()
        .find(|project| project.id == active.id)
        .expect("active project");
    assert_eq!(canonical_active.status, ProjectStatus::Active);
    let _ = potential_allowance;
}

#[test]
fn unknown_amounts_dates_and_stale_or_unknown_allowances_are_never_converted() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let now = datetime!(2026-12-15 12:00:00 UTC);
    let created_at = timestamp(now);

    let unknown = resource(&database, "Unknown capacity", "owned");
    allowance(
        &database,
        &unknown.id,
        "unknown",
        None,
        Some(now + Duration::days(2)),
    );
    let stale = resource(&database, "Stale capacity", "owned");
    allowance(
        &database,
        &stale.id,
        "stale",
        None,
        Some(now + Duration::days(2)),
    );
    let potential = resource(&database, "Potential without balance", "potential");
    let potential_allowance = allowance(
        &database,
        &potential.id,
        "expected",
        None,
        Some(now + Duration::days(2)),
    );
    let undated = resource(&database, "Undated allowance", "owned");
    allowance(&database, &undated.id, "expected", None, None);

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    for resource in [&unknown, &stale, &potential, &undated] {
        insert_url_action(
            &connection,
            "resource",
            &resource.id,
            "https://example.com/open",
            &created_at,
        );
    }

    merlin::commands::todos::create_todo(&database, None, "Undated todo", "", None)
        .expect("create undated todo");
    merlin::commands::milestones::create_milestone(
        &database,
        &ProjectService::new(&database)
            .create_project("Project", "")
            .expect("create project")
            .id,
        "Undated milestone",
        "",
        None,
    )
    .expect("create undated milestone");

    let snapshot = snapshot_at(&database, now);
    assert_eq!(snapshot.summary.active_project_count, 0);
    assert_eq!(snapshot.summary.resource_count, 4);
    assert_eq!(snapshot.summary.attention_count, 3);
    assert_eq!(snapshot.attention_items.len(), 3);

    let unknown_item = item(
        &snapshot,
        OverviewAttentionKind::ResourceExpiring,
        "Unknown capacity",
    );
    assert_eq!(unknown_item.readiness, Some(ReadinessState::Unknown));
    assert_eq!(unknown_item.id, unknown.id);
    assert_eq!(
        unknown_item.expires_at,
        Some(timestamp(now + Duration::days(2)))
    );
    let stale_item = item(
        &snapshot,
        OverviewAttentionKind::ResourceExpiring,
        "Stale capacity",
    );
    assert_eq!(stale_item.readiness, Some(ReadinessState::Unknown));
    assert_eq!(stale_item.id, stale.id);
    let claim_item = item(
        &snapshot,
        OverviewAttentionKind::ResourceClaimDeadline,
        "Potential without balance",
    );
    assert_eq!(claim_item.id, potential_allowance);
    assert_eq!(claim_item.readiness, Some(ReadinessState::Unavailable));
    assert!(!snapshot
        .attention_items
        .iter()
        .any(|item| item.title == "Undated todo" || item.title == "Undated milestone"));
    assert!(!snapshot
        .attention_items
        .iter()
        .any(|item| item.resource_id.as_deref() == Some(undated.id.as_str())));

    let value = serde_json::to_value(&snapshot).expect("serialize snapshot");
    let text = serde_json::to_string(&value).expect("serialize JSON text");
    for forbidden in [
        "\"initialAmount\"",
        "\"consumedAmount\"",
        "\"remainingAmount\"",
        "\"amount\"",
        "\"available\"",
        "\"0001-01-01\"",
        "\"1970-01-01\"",
        "\"today\"",
    ] {
        assert!(!text.contains(forbidden), "{forbidden} was serialized");
    }
    assert_forbidden_keys_absent(&value);
}

#[test]
fn snapshot_serialization_excludes_secret_document_attachment_activity_path_and_launch_canaries() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let repository_directory = tempfile::tempdir().expect("temporary repository");
    let payload_directory = tempfile::tempdir().expect("temporary payload directory");
    let now = datetime!(2026-12-15 12:00:00 UTC);
    let created_at = timestamp(now);

    const CANARY_PROJECT_DESCRIPTION: &str = "CANARY-PROJECT-DESCRIPTION";
    const CANARY_CHATGPT_URL: &str = "CANARY-CHATGPT-URL";
    const CANARY_REPOSITORY_PATH: &str = "CANARY-REPOSITORY-PATH";
    const CANARY_DOCS_RELATIVE_PATH: &str = "CANARY-DOCS-RELATIVE-PATH";
    const CANARY_DOCUMENT_PATH: &str = "CANARY-DOCUMENT-PATH.md";
    const CANARY_DOCUMENT_FEATURE: &str = "CANARY-DOCUMENT-FEATURE";
    const CANARY_CREDENTIAL_REFERENCE: &str = "CANARY-CREDENTIAL-REFERENCE";
    const CANARY_API_KEY_LABEL: &str = "CANARY-API-KEY-LABEL";
    const CANARY_MASKED_IDENTIFIER: &str = "CANARY-MASKED-IDENTIFIER";
    const CANARY_ACTIVITY_SUMMARY: &str = "CANARY-ACTIVITY-SUMMARY";
    const CANARY_ACTIVITY_METADATA: &str = "CANARY-ACTIVITY-METADATA";
    const CANARY_ATTACHMENT_DISPLAY: &str = "CANARY-ATTACHMENT-DISPLAY";
    const CANARY_ATTACHMENT_CONTEXT: &str = "CANARY-ATTACHMENT-CONTEXT";
    const CANARY_ATTACHMENT_PAYLOAD: &str = "CANARY-ATTACHMENT-PAYLOAD";
    const CANARY_LAUNCH_URL: &str = "CANARY-LAUNCH-URL";
    const CANARY_LAUNCH_EXECUTABLE: &str = "CANARY-LAUNCH-EXECUTABLE";
    const CANARY_LAUNCH_ARGUMENT: &str = "CANARY-LAUNCH-ARGUMENT";
    const CANARY_LAUNCH_WORKING_DIRECTORY: &str = "CANARY-LAUNCH-WORKING-DIRECTORY";
    const CANARY_ALLOWANCE_NOTES: &str = "CANARY-ALLOWANCE-NOTES";
    const CANARY_TODO_DESCRIPTION: &str = "CANARY-TODO-DESCRIPTION";
    const CANARY_MILESTONE_DESCRIPTION: &str = "CANARY-MILESTONE-DESCRIPTION";
    const CANARY_SYNC_SOURCE_PATH: &str = "CANARY-SYNC-SOURCE-PATH";
    const CANARY_SYNC_DESTINATION_PATH: &str = "CANARY-SYNC-DESTINATION-PATH";
    const CANARY_SYNC_RECOVERY_DETAIL: &str = "CANARY-SYNC-RECOVERY-DETAIL";
    const CANARY_CONFLICT_PATH: &str = "CANARY-CONFLICT-PATH.md";
    const CANARY_CONFLICT_HEAD: &str = "CANARY-CONFLICT-HEAD";
    const CANARY_CONFLICT_BRANCH: &str = "CANARY-CONFLICT-BRANCH";

    let project = ProjectService::new(&database)
        .create_project("Canary project", CANARY_PROJECT_DESCRIPTION)
        .expect("create canary project");
    ProjectService::new(&database)
        .update_project(
            &project.id,
            "Canary project",
            CANARY_PROJECT_DESCRIPTION,
            "active",
        )
        .expect("activate canary project");
    ProjectService::new(&database)
        .set_chatgpt_project_url(
            &project.id,
            Some(&format!("https://example.com/{CANARY_CHATGPT_URL}")),
        )
        .expect("set chatgpt URL");

    let repository_path = repository_directory.path().join(CANARY_REPOSITORY_PATH);
    fs::create_dir(&repository_path).expect("create canary repository");
    ProjectService::new(&database)
        .connect_repository(
            &project.id,
            repository_path.to_str().expect("repository path"),
            None,
        )
        .expect("connect canary repository");

    let resource = ResourceService::new(&database)
        .create(&ResourceCreateInput {
            name: "Canary resource".to_owned(),
            description: "CANARY-RESOURCE-DESCRIPTION".to_owned(),
            category: "llm_api".to_owned(),
            ownership: "owned".to_owned(),
            product_info: "CANARY-RESOURCE-PRODUCT-INFO".to_owned(),
            source_url: Some("https://example.com/CANARY-RESOURCE-SOURCE-URL".to_owned()),
        })
        .expect("create canary resource")
        .resource;
    let account = create_resource_account(
        &database,
        &resource.id,
        &ResourceAccountCreateInput {
            label: "CANARY-ACCOUNT-LABEL".to_owned(),
            email: Some("canary@example.com".to_owned()),
            notes: "CANARY-ACCOUNT-NOTES".to_owned(),
            status: "active".to_owned(),
        },
    )
    .expect("create canary account");
    let allowance_id = merlin::commands::resources::create_resource_allowance(
        &database,
        &resource.id,
        &AllowanceCreateInput {
            name: "Canary allowance".to_owned(),
            scope: "resource_shared".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            initial_amount: Some("100".to_owned()),
            consumed_amount: Some("10".to_owned()),
            remaining_amount: Some("90".to_owned()),
            unit: "credits".to_owned(),
            reset_type: "none".to_owned(),
            reset_at: None,
            expires_at: Some(timestamp(now + Duration::days(2))),
            status: "expected".to_owned(),
            aggregation_group: None,
            aggregation_basis: None,
            notes: CANARY_ALLOWANCE_NOTES.to_owned(),
        },
    )
    .expect("create canary allowance")
    .id;
    let _ = allowance_id;

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");

    let root_id = docs_root_id(&connection, &project.id);
    connection
        .execute(
            "UPDATE docs_roots SET root_kind = 'repository', relative_path = ?2, status = 'active' \
             WHERE id = ?1",
            params![root_id, CANARY_DOCS_RELATIVE_PATH],
        )
        .expect("set canary docs root");
    connection
        .execute(
            "INSERT INTO docs_files (\
                id, project_id, docs_root_id, relative_path, kind, size_bytes, modified_at, \
                file_identity, content_hash, encoding, features_json, status, first_seen_at, \
                last_seen_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, 'markdown', 25, NULL, NULL, ?5, 'utf-8', ?6, 'present', \
                ?7, ?7, ?7)",
            params![
                Uuid::new_v4().to_string(),
                project.id,
                root_id,
                CANARY_DOCUMENT_PATH,
                HASH,
                format!(r#"["{CANARY_DOCUMENT_FEATURE}"]"#),
                created_at
            ],
        )
        .expect("insert canary document metadata");
    let document_path = database
        .data_directory()
        .join("project-store")
        .join(&project.id)
        .join("docs")
        .join(CANARY_DOCUMENT_PATH);
    fs::write(&document_path, b"CANARY-DOCUMENT-BODY").expect("write canary document body");

    connection
        .execute(
            "INSERT INTO api_keys (\
                id, resource_id, account_id, label, credential_reference, masked_identifier, \
                created_at, updated_at, last_used_at, archived_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, NULL, NULL)",
            params![
                Uuid::new_v4().to_string(),
                resource.id,
                account.id,
                CANARY_API_KEY_LABEL,
                format!(
                    "merlin:credential:{}{}",
                    CANARY_CREDENTIAL_REFERENCE,
                    "X".repeat(9)
                ),
                CANARY_MASKED_IDENTIFIER,
                created_at
            ],
        )
        .expect("insert canary API key metadata");
    connection
        .execute(
            "INSERT INTO project_activity_events (\
                id, project_id, source, event_type, summary, occurred_at, external_id, \
                metadata_json, created_at\
             ) VALUES (?1, ?2, 'merlin', 'todo_completed', ?3, ?4, NULL, ?5, ?4)",
            params![
                Uuid::new_v4().to_string(),
                project.id,
                CANARY_ACTIVITY_SUMMARY,
                created_at,
                format!(r#"{{"canary":"{CANARY_ACTIVITY_METADATA}"}}"#)
            ],
        )
        .expect("insert canary activity");

    let payload_path = payload_directory
        .path()
        .join("CANARY-ATTACHMENT-PAYLOAD.bin");
    fs::write(&payload_path, CANARY_ATTACHMENT_PAYLOAD).expect("write canary attachment payload");
    connection
        .execute(
            "INSERT INTO attachments (\
                id, owner_type, owner_id, classification, display_name, storage_reference, \
                content_hash, size_bytes, media_type, encryption_format, encryption_context, \
                status, quarantine_state, quarantined_at, purged_at, created_at, removed_at\
             ) VALUES (?1, 'resource', ?2, 'private', ?3, ?4, ?5, 24, 'text/plain', 'mlattch1', \
                ?6, 'available', 'none', NULL, NULL, ?7, NULL)",
            params![
                Uuid::new_v4().to_string(),
                resource.id,
                CANARY_ATTACHMENT_DISPLAY,
                payload_path.to_string_lossy(),
                HASH,
                CANARY_ATTACHMENT_CONTEXT,
                created_at
            ],
        )
        .expect("insert canary attachment metadata");
    connection
        .execute(
            "INSERT INTO launch_actions (\
                id, owner_type, owner_id, name, action_kind, enabled, executable_path, \
                arguments_json, working_directory, url, folder_path, created_at, updated_at\
             ) VALUES (?1, 'project', ?2, 'Canary project launch', 'application', 1, ?3, ?4, ?5, \
                NULL, NULL, ?6, ?6)",
            params![
                Uuid::new_v4().to_string(),
                project.id,
                format!("C:\\{CANARY_LAUNCH_EXECUTABLE}.exe"),
                format!(r#"["{CANARY_LAUNCH_ARGUMENT}"]"#),
                format!("C:\\{CANARY_LAUNCH_WORKING_DIRECTORY}"),
                created_at
            ],
        )
        .expect("insert canary project launch action");
    insert_url_action(
        &connection,
        "resource",
        &resource.id,
        &format!("https://example.com/{CANARY_LAUNCH_URL}"),
        &created_at,
    );
    let todo = merlin::commands::todos::create_todo(
        &database,
        Some(&project.id),
        "Canary todo",
        CANARY_TODO_DESCRIPTION,
        Some(&date_string(now.date())),
    )
    .expect("create canary todo");
    merlin::commands::milestones::create_milestone(
        &database,
        &project.id,
        "Canary milestone",
        CANARY_MILESTONE_DESCRIPTION,
        Some(&date_string(
            now.date().checked_add(Duration::days(1)).expect("next day"),
        )),
    )
    .expect("create canary milestone");

    insert_sync_operation(
        &connection,
        &project.id,
        &root_id,
        "recovery_required",
        &format!("C:\\{CANARY_SYNC_SOURCE_PATH}\\note.md"),
        &format!("C:\\{CANARY_SYNC_DESTINATION_PATH}\\note.md"),
        Some(CANARY_SYNC_RECOVERY_DETAIL),
        &created_at,
    );
    connection
        .execute(
            "INSERT INTO sync_conflicts (\
                id, project_id, docs_root_id, relative_path, repository_hash, backup_hash, \
                base_hash, repository_head, repository_branch, status, created_at, updated_at, \
                resolution_action, resolved_at, resolved_hash, saved_path, resolved_by\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5, ?7, ?8, 'open', ?9, ?9, \
                NULL, NULL, NULL, NULL, NULL)",
            params![
                Uuid::new_v4().to_string(),
                project.id,
                root_id,
                CANARY_CONFLICT_PATH,
                HASH,
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                CANARY_CONFLICT_HEAD,
                CANARY_CONFLICT_BRANCH,
                created_at
            ],
        )
        .expect("insert canary conflict");

    let snapshot = snapshot_at(&database, now);
    assert!(snapshot.attention_items.iter().any(|item| {
        item.kind == OverviewAttentionKind::SyncRecoveryRequired
            && item.project_id.as_deref() == Some(project.id.as_str())
    }));
    assert!(snapshot.attention_items.iter().any(|item| {
        item.kind == OverviewAttentionKind::SyncConflictsOpen
            && item.project_id.as_deref() == Some(project.id.as_str())
            && item.conflict_count == Some(1)
    }));
    assert!(snapshot
        .attention_items
        .iter()
        .any(|item| item.id == todo.id && item.title == "Canary todo"));

    let value = serde_json::to_value(&snapshot).expect("serialize snapshot");
    assert_forbidden_keys_absent(&value);
    let canaries = [
        CANARY_PROJECT_DESCRIPTION,
        CANARY_CHATGPT_URL,
        CANARY_REPOSITORY_PATH,
        CANARY_DOCS_RELATIVE_PATH,
        CANARY_DOCUMENT_PATH,
        CANARY_DOCUMENT_FEATURE,
        CANARY_CREDENTIAL_REFERENCE,
        CANARY_API_KEY_LABEL,
        CANARY_MASKED_IDENTIFIER,
        CANARY_ACTIVITY_SUMMARY,
        CANARY_ACTIVITY_METADATA,
        CANARY_ATTACHMENT_DISPLAY,
        CANARY_ATTACHMENT_CONTEXT,
        CANARY_ATTACHMENT_PAYLOAD,
        CANARY_LAUNCH_URL,
        CANARY_LAUNCH_EXECUTABLE,
        CANARY_LAUNCH_ARGUMENT,
        CANARY_LAUNCH_WORKING_DIRECTORY,
        CANARY_ALLOWANCE_NOTES,
        CANARY_TODO_DESCRIPTION,
        CANARY_MILESTONE_DESCRIPTION,
        CANARY_SYNC_SOURCE_PATH,
        CANARY_SYNC_DESTINATION_PATH,
        CANARY_SYNC_RECOVERY_DETAIL,
        CANARY_CONFLICT_PATH,
        CANARY_CONFLICT_HEAD,
        CANARY_CONFLICT_BRANCH,
        "CANARY-RESOURCE-DESCRIPTION",
        "CANARY-RESOURCE-PRODUCT-INFO",
        "CANARY-RESOURCE-SOURCE-URL",
        "CANARY-ACCOUNT-LABEL",
        "CANARY-ACCOUNT-NOTES",
        "CANARY-DOCUMENT-BODY",
    ];
    assert_no_canaries(
        &value,
        &canaries,
        &[database.data_directory(), repository_path.as_path()],
    );
}

#[test]
fn invalid_calendar_dates_are_rejected_without_writing() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let now = datetime!(2026-12-15 12:00:00 UTC);
    for invalid in ["", "2026-02-30", "2026-1-1", "2026-13-01", "not-a-date"] {
        let error = OverviewService::new(&database)
            .snapshot_at(invalid, now)
            .expect_err("invalid date must be rejected");
        assert_eq!(error.code, AppErrorCode::InvalidOverview);
    }
    assert!(OverviewService::new(&database)
        .snapshot_at("2026-12-15", now)
        .is_ok());
}
