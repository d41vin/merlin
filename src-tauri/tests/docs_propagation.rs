use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use merlin::db::AppDatabase;
use merlin::filesystem::hash::sha256_bytes;
use merlin::filesystem::sync::InterruptionPoint;
use merlin::services::docs_backup::DocsBackupService;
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
        .create_project("Propagation project", "")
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

fn baseline_hashes(database: &AppDatabase) -> (String, String) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    connection
        .query_row(
            "SELECT repository_hash, backup_hash FROM docs_baselines WHERE relative_path = 'guide.md'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("baseline hashes")
}

#[test]
fn v7_database_upgrades_with_sync_identity_and_conflict_tables() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V7 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(7))
            .run(&mut connection)
            .expect("apply migrations through V7");
        connection
            .execute(
                "INSERT INTO sync_operations (\
                    operation_id, source_side, destination_side, source_path, destination_path, \
                    staging_path, snapshot_path, baseline_hash, expected_source_hash, \
                    expected_destination_hash, intended_result_hash, repository_context, state, \
                    created_at, updated_at\
                 ) VALUES (?1, 'repository', 'backup', 's', 'd', 'st', 'sn', ?2, ?2, ?2, ?2, 'ctx', \
                    'committed', ?3, ?3)",
                params![
                    "11111111-1111-4111-8111-111111111111",
                    "0".repeat(64),
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert old sync operation");
    }
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V8");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 17);
    let operation_kind: String = connection
        .query_row("SELECT operation_kind FROM sync_operations", [], |row| {
            row.get(0)
        })
        .expect("read operation kind");
    assert_eq!(operation_kind, "prototype");
    let conflict_table: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'sync_conflicts'",
            [],
            |row| row.get(0),
        )
        .expect("read conflict table");
    assert_eq!(conflict_table, 1);
}

#[test]
fn repository_only_change_propagates_to_backup_and_advances_baseline() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(
        &repository.path().join("docs"),
        "guide.md",
        b"# Repository\n",
    );
    DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("reconcile change");

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert!(!report.paused);
    assert_eq!(report.propagated_to_backup, 1);
    assert_eq!(report.propagated_to_repository, 0);
    assert_eq!(report.conflicts_created, 0);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Repository\n"
    );
    let (repo_hash, backup_hash) = baseline_hashes(&database);
    assert_eq!(repo_hash, sha256_bytes(b"# Repository\n"));
    assert_eq!(backup_hash, repo_hash);
    let connection = Connection::open(database.file_path()).expect("inspect sync");
    let finalized: i64 = connection
        .query_row(
            "SELECT count(*) FROM sync_operations WHERE docs_finalized = 1 AND state = 'committed'",
            [],
            |row| row.get(0),
        )
        .expect("finalized operations");
    assert_eq!(finalized, 1);
    let versions: i64 = connection
        .query_row("SELECT count(*) FROM file_versions", [], |row| row.get(0))
        .expect("checkpoint versions");
    assert_eq!(versions, 2);
}

#[test]
fn backup_only_change_propagates_to_repository() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(
        &backup_docs(&database, &project_id),
        "guide.md",
        b"# Backup edit\n",
    );

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert_eq!(report.propagated_to_repository, 1);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Backup edit\n"
    );
    assert_eq!(
        baseline_hashes(&database).0,
        sha256_bytes(b"# Backup edit\n")
    );
}

#[test]
fn identical_changes_synchronize_without_a_file_write() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(&repository.path().join("docs"), "guide.md", b"# Same\n");
    write_file(
        &backup_docs(&database, &project_id),
        "guide.md",
        b"# Same\n",
    );

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert_eq!(report.synchronized, 1);
    assert_eq!(report.conflicts_created, 0);
    assert_eq!(baseline_hashes(&database).0, sha256_bytes(b"# Same\n"));
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Same\n"
    );
}

#[test]
fn divergent_changes_create_a_conflict_and_preserve_both_copies() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(
        &repository.path().join("docs"),
        "guide.md",
        b"# Repository\n",
    );
    write_file(
        &backup_docs(&database, &project_id),
        "guide.md",
        b"# Backup\n",
    );
    let before = baseline_hashes(&database);

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert_eq!(report.conflicts_created, 1);
    assert_eq!(report.conflicts[0].relative_path, "guide.md");
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Repository\n"
    );
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Backup\n"
    );
    assert_eq!(baseline_hashes(&database), before);
    let connection = Connection::open(database.file_path()).expect("inspect conflict");
    let conflicts: i64 = connection
        .query_row(
            "SELECT count(*) FROM sync_conflicts WHERE status = 'open'",
            [],
            |row| row.get(0),
        )
        .expect("open conflicts");
    assert_eq!(conflicts, 1);
}

#[test]
fn new_repository_file_propagates_to_backup_with_atomic_creation() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(&repository.path().join("docs"), "new.md", b"# New\n");
    DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("reconcile addition");

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert_eq!(report.propagated_to_backup, 1);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("new.md")).expect("new backup"),
        b"# New\n"
    );
    let connection = Connection::open(database.file_path()).expect("inspect baseline");
    let count: i64 = connection
        .query_row(
            "SELECT count(*) FROM docs_baselines WHERE relative_path = 'new.md'",
            [],
            |row| row.get(0),
        )
        .expect("new baseline");
    assert_eq!(count, 1);
}

#[test]
fn new_backup_file_propagates_to_repository() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(
        &backup_docs(&database, &project_id),
        "offline.md",
        b"# Offline\n",
    );

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert_eq!(report.propagated_to_repository, 1);
    assert_eq!(
        fs::read(repository.path().join("docs").join("offline.md")).expect("offline file"),
        b"# Offline\n"
    );
}

#[test]
fn missing_repository_file_is_not_deleted_and_changed_backup_conflicts() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    fs::remove_file(repository.path().join("docs").join("guide.md")).expect("remove repo file");
    write_file(
        &backup_docs(&database, &project_id),
        "guide.md",
        b"# Backup edit\n",
    );

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert_eq!(report.conflicts_created, 1);
    assert!(!repository.path().join("docs").join("guide.md").exists());
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup preserved"),
        b"# Backup edit\n"
    );
}

#[test]
fn changed_branch_context_pauses_propagation() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(&repository.path().join("docs"), "guide.md", b"# Changed\n");
    assert!(run_git(repository.path(), &["checkout", "-b", "other"]));

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate");
    assert!(report.paused);
    assert!(report.paused_reason.is_some());
    assert_eq!(report.propagated_to_backup, 0);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Base\n"
    );
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Changed\n"
    );
}

#[test]
fn interrupted_propagation_recovers_and_finalizes_exactly_once() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_project(&database, repository.path());
    write_file(&repository.path().join("docs"), "guide.md", b"# Changed\n");
    DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("reconcile change");

    let outcome = DocsPropagationService::new(&database)
        .propagate_with_interruption(&project_id, Some(InterruptionPoint::AfterReplacingIntent))
        .expect("interrupted propagation");
    match outcome {
        DocsPropagationOutcome::Interrupted(InterruptionPoint::AfterReplacingIntent) => {}
        other => panic!("expected interruption, got {other:?}"),
    }
    assert_eq!(baseline_hashes(&database).0, sha256_bytes(b"# Base\n"));

    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("recover propagation");
    assert_eq!(report.propagated_to_backup, 0);
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Changed\n"
    );
    assert_eq!(baseline_hashes(&database).0, sha256_bytes(b"# Changed\n"));
    let connection = Connection::open(database.file_path()).expect("inspect operation");
    let (state, finalized): (String, i64) = connection
        .query_row(
            "SELECT state, docs_finalized FROM sync_operations",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("sync operation");
    assert_eq!(state, "committed");
    assert_eq!(finalized, 1);
}

#[test]
fn propagation_without_a_backup_pauses_without_writing() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Base\n");
    if !initialize_git(repository.path()) {
        eprintln!("git fixture skipped because git is unavailable");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = project_service(&database)
        .create_project("No backup", "")
        .expect("create project");
    let RepositoryConnectOutcome::Connected { project } = project_service(&database)
        .connect_repository(
            &project.id,
            repository.path().to_str().expect("repository path"),
            None,
        )
        .expect("connect repository")
    else {
        panic!("repository should connect");
    };
    project_service(&database)
        .confirm_docs_root(&project.id, "docs")
        .expect("confirm docs root");
    let report = DocsPropagationService::new(&database)
        .propagate(&project.id)
        .expect("propagate");
    assert!(report.paused);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Base\n"
    );
}
