use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::filesystem::hash::sha256_bytes;
use merlin::filesystem::sync::InterruptionPoint;
use merlin::services::docs_backup::DocsBackupService;
use merlin::services::docs_conflicts::{DocsConflictAction, DocsConflictService};
use merlin::services::docs_propagation::{DocsPropagationOutcome, DocsPropagationService};
use merlin::services::docs_reconciliation::DocsReconciliationService;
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
        .create_project("Conflict project", "")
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
    DocsReconciliationService::new(database)
        .reconcile(&project.id)
        .expect("initial reconcile");
    project.id
}

fn backup_docs(database: &AppDatabase, project_id: &str) -> PathBuf {
    Path::new(
        &project_service(database)
            .get_project(project_id)
            .expect("project summary")
            .project_store_path,
    )
    .join("docs")
}

fn baseline_hashes(database: &AppDatabase, relative_path: &str) -> (String, String) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    connection
        .query_row(
            "SELECT repository_hash, backup_hash FROM docs_baselines WHERE relative_path = ?1",
            params![relative_path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("baseline hashes")
}

fn create_divergent_conflict(
    database: &AppDatabase,
    repository: &Path,
) -> (String, String, String, String) {
    write_file(&repository.join("docs"), "guide.md", b"# Base\n");
    assert!(
        initialize_git(repository),
        "git fixture requires a working Git installation"
    );
    let project_id = setup_project(database, repository);
    write_file(&repository.join("docs"), "guide.md", b"# Repository\n");
    write_file(
        &backup_docs(database, &project_id),
        "guide.md",
        b"# Backup\n",
    );
    DocsReconciliationService::new(database)
        .reconcile(&project_id)
        .expect("reconcile divergence");
    let report = DocsPropagationService::new(database)
        .propagate(&project_id)
        .expect("propagate to conflict");
    assert_eq!(report.conflicts_created, 1);
    let conflict = report.conflicts.into_iter().next().expect("conflict");
    (
        project_id,
        conflict.id,
        conflict.repository_hash.expect("repository hash"),
        conflict.backup_hash.expect("backup hash"),
    )
}

fn conflict_row(
    database: &AppDatabase,
) -> (String, Option<String>, Option<String>, Option<String>) {
    let connection = Connection::open(database.file_path()).expect("inspect conflict");
    connection
        .query_row(
            "SELECT status, resolution_action, resolved_hash, saved_path FROM sync_conflicts",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("conflict row")
}

#[test]
fn v8_database_upgrades_to_v9_with_conflict_resolution_columns() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V8 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(8))
            .run(&mut connection)
            .expect("apply migrations through V8");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES ('project-1', 'Fixture', '', 'active', \
                    '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z')",
                [],
            )
            .expect("insert project");
        connection
            .execute(
                "INSERT INTO docs_roots (\
                    id, project_id, root_kind, relative_path, status, created_at, updated_at\
                 ) VALUES ('root-1', 'project-1', 'project_store', '', 'active', \
                    '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z')",
                [],
            )
            .expect("insert docs root");
        connection
            .execute(
                "INSERT INTO sync_conflicts (\
                    id, project_id, docs_root_id, relative_path, status, created_at, updated_at\
                 ) VALUES ('conflict-1', 'project-1', 'root-1', 'guide.md', 'open', \
                    '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z')",
                [],
            )
            .expect("insert old conflict");
    }
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V9");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 19);
    let (status, action): (String, Option<String>) = connection
        .query_row(
            "SELECT status, resolution_action FROM sync_conflicts WHERE id = 'conflict-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("read upgraded conflict");
    assert_eq!(status, "open");
    assert_eq!(action, None);
    let columns: Vec<String> = {
        let mut statement = connection
            .prepare("PRAGMA table_info('sync_conflicts')")
            .expect("table info");
        let rows = statement
            .query_map([], |row| row.get::<_, String>(1))
            .expect("columns");
        rows.map(|column| column.expect("column")).collect()
    };
    for column in [
        "resolution_action",
        "resolved_at",
        "resolved_hash",
        "saved_path",
        "resolved_by",
    ] {
        assert!(columns.contains(&column.to_owned()), "missing {column}");
    }
}

#[test]
fn keep_repository_resolution_advances_the_baseline_and_records_audit() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, backup_hash) =
        create_divergent_conflict(&database, repository.path());

    let detail = DocsConflictService::new(&database)
        .detail(&project_id, &conflict_id)
        .expect("conflict detail");
    assert!(detail.context_matches);
    assert_eq!(detail.repository.source.as_deref(), Some("# Repository\n"));
    assert_eq!(detail.backup.source.as_deref(), Some("# Backup\n"));
    assert!(detail.base_hash.is_some());
    assert_eq!(detail.base.content_hash, detail.base_hash);
    assert!(
        detail.base.source.is_none(),
        "an externally edited base is not retained without a checkpoint"
    );
    assert!(detail
        .available_actions
        .contains(&DocsConflictAction::KeepRepository));

    let resolution = DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::KeepRepository,
            Some(&repository_hash),
            Some(&backup_hash),
            None,
        )
        .expect("resolve conflict");
    assert_eq!(resolution.resolved_hash, repository_hash);
    assert!(resolution.baseline_advanced);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Repository\n"
    );
    assert_eq!(
        baseline_hashes(&database, "guide.md"),
        (repository_hash.clone(), repository_hash.clone())
    );
    let (status, action, resolved_hash, saved_path) = conflict_row(&database);
    assert_eq!(status, "resolved");
    assert_eq!(action.as_deref(), Some("keep_repository"));
    assert_eq!(resolved_hash.as_deref(), Some(repository_hash.as_str()));
    assert_eq!(saved_path, None);
    assert_eq!(
        DocsConflictService::new(&database)
            .detail(&project_id, &conflict_id)
            .expect_err("resolved conflicts are not open")
            .code,
        AppErrorCode::Conflict
    );
}

#[test]
fn keep_backup_resolution_writes_the_repository_copy() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, backup_hash) =
        create_divergent_conflict(&database, repository.path());

    DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::KeepBackup,
            Some(&repository_hash),
            Some(&backup_hash),
            None,
        )
        .expect("resolve conflict");
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Backup\n"
    );
    assert_eq!(
        baseline_hashes(&database, "guide.md"),
        (backup_hash.clone(), backup_hash.clone())
    );
}

#[test]
fn save_both_preserves_the_backup_version_as_a_separate_document() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, backup_hash) =
        create_divergent_conflict(&database, repository.path());

    let resolution = DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::SaveBoth,
            Some(&repository_hash),
            Some(&backup_hash),
            None,
        )
        .expect("resolve conflict");
    let saved_path = resolution.saved_path.expect("saved copy path");
    assert!(saved_path.starts_with("guide (backup conflict "));
    assert!(saved_path.ends_with(".md"));
    assert_eq!(
        fs::read(repository.path().join("docs").join(&saved_path)).expect("saved copy"),
        b"# Backup\n"
    );
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Repository\n"
    );
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Repository\n"
    );
    assert_eq!(
        baseline_hashes(&database, "guide.md"),
        (repository_hash.clone(), repository_hash.clone())
    );
    let (_, action, _, stored_path) = conflict_row(&database);
    assert_eq!(action.as_deref(), Some("save_both"));
    assert_eq!(stored_path.as_deref(), Some(saved_path.as_str()));
}

#[test]
fn resolved_content_is_written_to_both_copies_after_checkpoints() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, backup_hash) =
        create_divergent_conflict(&database, repository.path());

    let merged = "# Merged\n\nBoth sides combined.\n";
    let resolution = DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::ResolvedContent,
            Some(&repository_hash),
            Some(&backup_hash),
            Some(merged),
        )
        .expect("resolve conflict");
    assert_eq!(resolution.resolved_hash, sha256_bytes(merged.as_bytes()));
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        merged.as_bytes()
    );
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        merged.as_bytes()
    );
    assert_eq!(
        baseline_hashes(&database, "guide.md"),
        (
            sha256_bytes(merged.as_bytes()),
            sha256_bytes(merged.as_bytes())
        )
    );
    let connection = Connection::open(database.file_path()).expect("inspect versions");
    let versions: i64 = connection
        .query_row(
            "SELECT count(*) FROM file_versions WHERE relative_path = 'guide.md'",
            [],
            |row| row.get(0),
        )
        .expect("versions");
    assert!(versions >= 2, "both sides should be checkpointed");
}

#[test]
fn changed_side_invalidates_resolution_without_writing() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, backup_hash) =
        create_divergent_conflict(&database, repository.path());
    write_file(
        &repository.path().join("docs"),
        "guide.md",
        b"# Changed again\n",
    );

    let error = DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::KeepBackup,
            Some(&repository_hash),
            Some(&backup_hash),
            None,
        )
        .expect_err("changed side must be refused");
    assert_eq!(error.code, AppErrorCode::Conflict);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Changed again\n"
    );
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Backup\n"
    );
    assert_eq!(conflict_row(&database).0, "open");
}

#[test]
fn stale_expected_hashes_are_refused() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, _) =
        create_divergent_conflict(&database, repository.path());

    let error = DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::KeepRepository,
            Some(&repository_hash),
            Some(&"f".repeat(64)),
            None,
        )
        .expect_err("stale hashes must be refused");
    assert_eq!(error.code, AppErrorCode::Conflict);
    assert_eq!(conflict_row(&database).0, "open");
}

#[test]
fn changed_branch_context_pauses_resolution() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let (project_id, conflict_id, repository_hash, backup_hash) =
        create_divergent_conflict(&database, repository.path());
    assert!(run_git(repository.path(), &["checkout", "-b", "other"]));

    let error = DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict_id,
            DocsConflictAction::KeepRepository,
            Some(&repository_hash),
            Some(&backup_hash),
            None,
        )
        .expect_err("context change must pause resolution");
    assert_eq!(error.code, AppErrorCode::Conflict);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Backup\n"
    );
    assert_eq!(conflict_row(&database).0, "open");
}

#[test]
fn missing_repository_copy_can_be_restored_from_the_backup_explicitly() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    assert!(initialize_git(repository.path()));
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    fs::remove_file(repository.path().join("docs").join("guide.md")).expect("remove repository");
    write_file(
        &backup_docs(&database, &project_id),
        "guide.md",
        b"# Backup edit\n",
    );
    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate to conflict");
    assert_eq!(report.conflicts_created, 1);
    let conflict = report.conflicts.into_iter().next().expect("conflict");
    assert_eq!(conflict.repository_hash, None);
    let detail = DocsConflictService::new(&database)
        .detail(&project_id, &conflict.id)
        .expect("detail");
    assert!(!detail
        .available_actions
        .contains(&DocsConflictAction::KeepRepository));
    assert!(!detail
        .available_actions
        .contains(&DocsConflictAction::SaveBoth));
    assert!(detail
        .available_actions
        .contains(&DocsConflictAction::KeepBackup));

    DocsConflictService::new(&database)
        .resolve(
            &project_id,
            &conflict.id,
            DocsConflictAction::KeepBackup,
            None,
            conflict.backup_hash.as_deref(),
            None,
        )
        .expect("restore from backup");
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("restored"),
        b"# Backup edit\n"
    );
}

#[test]
fn recovery_list_reports_prepared_operations_and_discard_preserves_files() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    assert!(initialize_git(repository.path()));
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(&repository.path().join("docs"), "guide.md", b"# Changed\n");
    let outcome = DocsPropagationService::new(&database)
        .propagate_with_interruption(&project_id, Some(InterruptionPoint::AfterPrepared))
        .expect("interrupted propagation");
    assert!(matches!(
        outcome,
        DocsPropagationOutcome::Interrupted(InterruptionPoint::AfterPrepared)
    ));
    let operations = DocsConflictService::new(&database)
        .recovery_operations(&project_id)
        .expect("recovery list");
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].state, "prepared");
    assert!(operations[0].can_discard);
    assert!(!operations[0].can_retry);

    DocsConflictService::new(&database)
        .discard_prepared(&project_id, &operations[0].operation_id)
        .expect("discard prepared record");
    assert!(DocsConflictService::new(&database)
        .recovery_operations(&project_id)
        .expect("recovery list")
        .is_empty());
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Base\n"
    );

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate after replan");
    assert_eq!(report.propagated_to_backup, 1);
}

#[test]
fn staged_recovery_is_retried_and_not_discarded() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    assert!(initialize_git(repository.path()));
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(&repository.path().join("docs"), "guide.md", b"# Changed\n");
    let outcome = DocsPropagationService::new(&database)
        .propagate_with_interruption(&project_id, Some(InterruptionPoint::AfterStaged))
        .expect("interrupted propagation");
    assert!(matches!(
        outcome,
        DocsPropagationOutcome::Interrupted(InterruptionPoint::AfterStaged)
    ));
    let operations = DocsConflictService::new(&database)
        .recovery_operations(&project_id)
        .expect("recovery list");
    assert_eq!(operations[0].state, "staged");
    assert!(operations[0].can_retry);
    assert!(!operations[0].can_discard);
    let error = DocsConflictService::new(&database)
        .discard_prepared(&project_id, &operations[0].operation_id)
        .expect_err("staged operations cannot be discarded");
    assert_eq!(error.code, AppErrorCode::Conflict);

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("recover staged operation");
    assert_eq!(report.propagated_to_backup, 0);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Changed\n"
    );
    assert_eq!(
        baseline_hashes(&database, "guide.md").0,
        sha256_bytes(b"# Changed\n")
    );
}

#[test]
fn recovery_required_operation_is_explained_without_offering_unsafe_deletion() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    assert!(initialize_git(repository.path()));
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(
        &repository.path().join("docs"),
        "guide.md",
        b"# Repository change\n",
    );
    let outcome = DocsPropagationService::new(&database)
        .propagate_with_interruption(&project_id, Some(InterruptionPoint::AfterReplacingIntent))
        .expect("interrupted propagation");
    assert!(matches!(
        outcome,
        DocsPropagationOutcome::Interrupted(InterruptionPoint::AfterReplacingIntent)
    ));
    write_file(
        &backup_docs(&database, &project_id),
        "guide.md",
        b"# External backup change\n",
    );
    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("recover propagation");
    assert_eq!(report.propagated_to_backup, 0);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# External backup change\n"
    );
    let operations = DocsConflictService::new(&database)
        .recovery_operations(&project_id)
        .expect("recovery list");
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].state, "recovery_required");
    assert!(!operations[0].can_retry);
    assert!(!operations[0].can_discard);
    assert!(operations[0].snapshot_available);
    assert!(operations[0]
        .explanation
        .contains("Both copies and any recovery snapshot are preserved"));
}
