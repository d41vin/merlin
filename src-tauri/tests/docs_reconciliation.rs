use std::fs;
use std::path::Path;
use std::process::Command;

use merlin::db::AppDatabase;
use merlin::services::docs_backup::DocsBackupService;
use merlin::services::docs_propagation::DocsPropagationService;
use merlin::services::docs_reconciliation::{
    DocsContextStatus, DocsPendingChangeKind, DocsReconciliationService,
};
use merlin::services::projects::{ProjectService, RepositoryConnectOutcome};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

fn project_service(database: &AppDatabase) -> ProjectService<'_> {
    ProjectService::new(database)
}

fn write_file(root: &Path, relative_path: &str, bytes: &[u8]) {
    let path = root.join(relative_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture directory");
    }
    fs::write(path, bytes).expect("write fixture file");
}

fn run_git(repository: &Path, arguments: &[&str]) -> bool {
    Command::new("git")
        .args(arguments)
        .current_dir(repository)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn initialize_git(repository: &Path) -> bool {
    if !run_git(repository, &["init"]) {
        return false;
    }
    let _ = run_git(repository, &["config", "core.autocrlf", "false"]);
    let _ = run_git(repository, &["config", "core.eol", "lf"]);
    let _ = run_git(repository, &["checkout", "-b", "main"]);
    run_git(repository, &["add", "."])
        && run_git(
            repository,
            &[
                "-c",
                "user.name=Merlin Test",
                "-c",
                "user.email=merlin@example.invalid",
                "commit",
                "-m",
                "initial",
            ],
        )
}

fn setup_project(database: &AppDatabase, repository: &Path) -> String {
    let project = project_service(database)
        .create_project("Reconciliation project", "")
        .expect("create project");
    let outcome = project_service(database)
        .connect_repository(
            &project.id,
            repository.to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");
    let RepositoryConnectOutcome::Connected { project } = outcome else {
        panic!("repository should connect");
    };
    project_service(database)
        .confirm_docs_root(&project.id, "docs")
        .expect("confirm docs root");
    DocsBackupService::new(database)
        .enroll(&project.id)
        .expect("enroll backup");
    project.id
}

#[test]
fn v6_database_upgrades_to_v7_and_creates_reconciliation_tables() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V6 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(6))
            .run(&mut connection)
            .expect("apply migrations through V6");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, 'Preserved reconciliation project', '', 'planned', ?2, ?2)",
                params![
                    "11111111-1111-4111-8111-111111111111",
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert project");
        connection
            .execute(
                "INSERT INTO docs_roots (id, project_id, root_kind, relative_path, status, created_at, updated_at) \
                 VALUES (?1, ?2, 'repository', 'docs', 'active', ?3, ?3)",
                params![
                    "22222222-2222-4222-8222-222222222222",
                    "11111111-1111-4111-8111-111111111111",
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert docs root");
    }

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V7");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 19);
    for table in ["docs_reconciliation_state", "docs_reconciliation_items"] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("read reconciliation table");
        assert_eq!(count, 1, "{table} should exist");
    }
}

#[test]
fn first_reconcile_establishes_git_context_and_reports_no_changes() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    let result = DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("reconcile");
    assert_eq!(result.status.context_status, DocsContextStatus::Available);
    assert!(!result.status.context_changed);
    assert!(!result.status.context_paused);
    assert!(result.status.current_head.is_some());
    assert_eq!(result.status.current_branch.as_deref(), Some("main"));
    assert_eq!(result.status.pending_added, 0);
    assert_eq!(result.status.pending_modified, 0);
    assert_eq!(result.status.pending_missing, 0);
    assert!(result.manifest.is_some());

    let connection = Connection::open(database.file_path()).expect("inspect context");
    let (head, branch): (String, String) = connection
        .query_row(
            "SELECT last_observed_head, last_observed_branch FROM repository_connections",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("read observed context");
    assert_eq!(Some(head), result.status.current_head);
    assert_eq!(Some(branch), result.status.current_branch);
}

#[test]
fn external_modification_and_addition_become_pending_and_update_the_manifest() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    let service = DocsReconciliationService::new(&database);
    service.reconcile(&project_id).expect("initial reconcile");

    write_file(&repository.path().join("docs"), "guide.md", b"# Changed\n");
    write_file(&repository.path().join("docs"), "new.md", b"# New\n");
    let result = service.reconcile(&project_id).expect("reconcile changes");
    assert_eq!(result.status.pending_modified, 1);
    assert_eq!(result.status.pending_added, 1);
    assert_eq!(result.status.pending_missing, 0);
    let guide = result
        .status
        .items
        .iter()
        .find(|item| item.relative_path == "guide.md")
        .expect("guide pending");
    assert_eq!(guide.kind, DocsPendingChangeKind::Modified);
    assert!(guide.reference_hash.is_some());
    assert!(guide.current_hash.is_some());
    let added = result
        .status
        .items
        .iter()
        .find(|item| item.relative_path == "new.md")
        .expect("new pending");
    assert_eq!(added.kind, DocsPendingChangeKind::Added);
    assert!(added.reference_hash.is_none());
    let manifest = result.manifest.expect("manifest");
    assert!(manifest
        .files
        .iter()
        .any(|file| file.relative_path == "new.md"));
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repo source"),
        b"# Changed\n"
    );
}

#[test]
fn missing_repository_file_is_ambiguous_and_the_backup_is_preserved() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    let service = DocsReconciliationService::new(&database);
    service.reconcile(&project_id).expect("initial reconcile");
    let backup_guide = Path::new(
        &project_service(&database)
            .get_project(&project_id)
            .expect("summary")
            .project_store_path,
    )
    .join("docs")
    .join("guide.md");
    assert!(backup_guide.exists());

    fs::remove_file(repository.path().join("docs").join("guide.md")).expect("remove source");
    let result = service.reconcile(&project_id).expect("reconcile missing");
    assert_eq!(result.status.pending_missing, 1);
    let item = &result.status.items[0];
    assert_eq!(item.kind, DocsPendingChangeKind::Missing);
    assert!(item.current_hash.is_none());
    assert!(item.reference_hash.is_some());
    assert!(backup_guide.exists(), "backup must not be deleted");

    let summary = project_service(&database)
        .get_project(&project_id)
        .expect("summary");
    let project_store = Path::new(&summary.project_store_path);
    let connection = Connection::open(database.file_path()).expect("inspect versions");
    let (side, reason, storage_reference): (String, String, String) = connection
        .query_row(
            "SELECT side, reason, storage_reference FROM file_versions \
             WHERE relative_path = 'guide.md'",
            params![],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("missing-file recovery version");
    assert_eq!(side, "backup");
    assert_eq!(reason, "checkpoint");
    let snapshot = fs::read(project_store.join(&storage_reference)).expect("read snapshot");
    assert_eq!(snapshot, b"# Guide\n");

    service.reconcile(&project_id).expect("repeat reconcile");
    let count: i64 = connection
        .query_row(
            "SELECT count(*) FROM file_versions WHERE relative_path = 'guide.md'",
            params![],
            |row| row.get(0),
        )
        .expect("version count");
    assert_eq!(
        count, 1,
        "repeated reconciliation deduplicates the snapshot"
    );
}

#[test]
fn branch_change_pauses_and_clears_when_the_original_context_returns() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Main\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    let service = DocsReconciliationService::new(&database);
    let initial = service.reconcile(&project_id).expect("initial reconcile");
    assert_eq!(initial.status.current_branch.as_deref(), Some("main"));

    assert!(run_git(repository.path(), &["checkout", "-b", "other"]));
    write_file(&repository.path().join("docs"), "guide.md", b"# Other\n");
    assert!(run_git(repository.path(), &["add", "."]));
    assert!(run_git(
        repository.path(),
        &[
            "-c",
            "user.name=Merlin Test",
            "-c",
            "user.email=merlin@example.invalid",
            "commit",
            "-m",
            "other",
        ],
    ));
    let changed = service.reconcile(&project_id).expect("reconcile branch");
    assert_eq!(changed.status.current_branch.as_deref(), Some("other"));
    assert_eq!(changed.status.last_observed_branch.as_deref(), Some("main"));
    assert!(changed.status.context_changed);
    assert!(changed.status.context_paused);
    assert_eq!(changed.status.context_status, DocsContextStatus::Available);

    assert!(run_git(repository.path(), &["checkout", "main"]));
    let restored = service.reconcile(&project_id).expect("reconcile main");
    assert_eq!(restored.status.current_branch.as_deref(), Some("main"));
    assert!(!restored.status.context_changed);
    assert!(!restored.status.context_paused);
    assert_eq!(restored.status.pending_modified, 0);
}

#[test]
fn detached_head_and_missing_git_are_reported_without_assuming_a_match() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    let service = DocsReconciliationService::new(&database);
    service.reconcile(&project_id).expect("initial reconcile");

    assert!(run_git(repository.path(), &["checkout", "--detach"]));
    let detached = service.reconcile(&project_id).expect("detached reconcile");
    assert_eq!(detached.status.context_status, DocsContextStatus::Detached);
    assert!(detached.status.context_changed);
    assert!(detached.status.context_paused);

    fs::remove_dir_all(repository.path().join(".git")).expect("remove git metadata");
    let unavailable = service
        .reconcile(&project_id)
        .expect("missing git reconcile");
    assert_eq!(
        unavailable.status.context_status,
        DocsContextStatus::Unavailable
    );
    assert!(unavailable.status.context_paused);
}

#[test]
fn unavailable_docs_root_preserves_the_previous_pending_view() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    let service = DocsReconciliationService::new(&database);
    service.reconcile(&project_id).expect("initial reconcile");
    write_file(&repository.path().join("docs"), "new.md", b"# New\n");
    let changed = service.reconcile(&project_id).expect("reconcile addition");
    assert_eq!(changed.status.pending_added, 1);

    fs::remove_dir_all(repository.path().join("docs")).expect("remove docs root");
    let unavailable = service
        .reconcile(&project_id)
        .expect("reconcile unavailable");
    assert!(!unavailable.status.docs_root_available);
    assert!(unavailable.manifest.is_none());
    assert_eq!(unavailable.status.pending_added, 1);
    assert!(unavailable.status.context_paused);
}

#[test]
fn store_only_reconciliation_has_no_git_context_or_pending_changes() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = project_service(&database)
        .create_project("Store only", "")
        .expect("create project");
    let docs_root_summary = project.docs_root.expect("docs root");
    let docs_root = Path::new(&docs_root_summary.path);
    write_file(docs_root, "notes.md", b"# Notes\n");
    let result = DocsReconciliationService::new(&database)
        .reconcile(&project.id)
        .expect("reconcile store only");
    assert_eq!(
        result.status.context_status,
        DocsContextStatus::NotApplicable
    );
    assert!(!result.status.context_changed);
    assert!(!result.status.context_paused);
    assert_eq!(result.status.pending_added, 0);
    assert!(result.manifest.is_some());
}

#[test]
fn explicit_context_acknowledgement_preserves_old_branch_files_without_resurrection() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    assert!(initialize_git(repository.path()));
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("initial reconcile");

    assert!(run_git(repository.path(), &["checkout", "-b", "feature"]));
    fs::remove_file(repository.path().join("docs").join("guide.md"))
        .expect("remove guide on feature branch");
    assert!(run_git(repository.path(), &["add", "-A"]));
    assert!(run_git(
        repository.path(),
        &[
            "-c",
            "user.name=Merlin Test",
            "-c",
            "user.email=merlin@example.invalid",
            "commit",
            "-m",
            "remove guide",
        ]
    ));
    let paused = DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("reconcile branch switch");
    assert!(paused.status.context_paused);
    assert_eq!(paused.status.pending_missing, 1);

    let acknowledged = DocsReconciliationService::new(&database)
        .acknowledge_context(&project_id)
        .expect("acknowledge context");
    assert!(!acknowledged.status.context_paused);
    assert!(!acknowledged.status.context_changed);
    assert_eq!(
        acknowledged.status.current_branch.as_deref(),
        Some("feature")
    );
    assert_eq!(acknowledged.status.pending_missing, 1);

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate after acknowledgement");
    assert!(!report.paused);
    assert_eq!(report.propagated_to_repository, 0);
    assert_eq!(report.propagated_to_backup, 0);
    assert!(!repository.path().join("docs").join("guide.md").exists());
    let backup = Path::new(
        &project_service(&database)
            .get_project(&project_id)
            .expect("project")
            .project_store_path,
    )
    .join("docs")
    .join("guide.md");
    assert_eq!(
        fs::read(backup).expect("old-branch backup retained"),
        b"# Guide\n"
    );
}
