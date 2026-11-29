use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::filesystem::hash::{sha256_bytes, sha256_file};
use merlin::services::docs::DocsService;
use merlin::services::docs_backup::DocsBackupService;
use merlin::services::docs_propagation::DocsPropagationService;
use merlin::services::docs_reconciliation::DocsReconciliationService;
use merlin::services::docs_trash::DocsTrashService;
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

fn setup_repository_project(database: &AppDatabase, repository: &Path) -> String {
    write_file(&repository.join("docs"), "guide.md", b"# Guide\n");
    assert!(
        initialize_git(repository),
        "git fixture requires a working Git installation"
    );
    let project = project_service(database)
        .create_project("Trash project", "")
        .expect("create project");
    let RepositoryConnectOutcome::Connected { project } = project_service(database)
        .connect_repository(
            &project.id,
            repository.to_str().expect("repository path"),
            None,
        )
        .expect("connect repository")
    else {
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

fn project_store(database: &AppDatabase, project_id: &str) -> PathBuf {
    PathBuf::from(
        &project_service(database)
            .get_project(project_id)
            .expect("project summary")
            .project_store_path,
    )
}

fn row_counts(database: &AppDatabase) -> (i64, i64, i64, i64) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let tombstones: i64 = connection
        .query_row(
            "SELECT count(*) FROM deletion_tombstones WHERE status = 'active'",
            [],
            |row| row.get(0),
        )
        .expect("tombstones");
    let trash: i64 = connection
        .query_row(
            "SELECT count(*) FROM trash_entries WHERE status = 'available'",
            [],
            |row| row.get(0),
        )
        .expect("trash");
    let baselines: i64 = connection
        .query_row(
            "SELECT count(*) FROM docs_baselines WHERE relative_path = 'guide.md'",
            [],
            |row| row.get(0),
        )
        .expect("baselines");
    let manifest: i64 = connection
        .query_row(
            "SELECT count(*) FROM docs_files WHERE relative_path = 'guide.md'",
            [],
            |row| row.get(0),
        )
        .expect("manifest");
    (tombstones, trash, baselines, manifest)
}

#[test]
fn v9_database_upgrades_to_v10_with_trash_tables() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V9 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(9))
            .run(&mut connection)
            .expect("apply migrations through V9");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES ('project-1', 'Fixture', '', 'active', \
                    '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z')",
                [],
            )
            .expect("insert project");
    }
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V10");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 12);
    for table in ["deletion_tombstones", "trash_entries"] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("table");
        assert_eq!(count, 1, "missing {table}");
    }
}

#[test]
fn explicit_delete_creates_a_durable_tombstone_and_trash_copy() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let original_hash = sha256_bytes(b"# Guide\n");

    let result = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&original_hash))
        .expect("delete document");
    assert_eq!(result.relative_path, "guide.md");
    assert!(result.removed_repository);
    assert!(result.removed_backup);
    assert_eq!(result.trash.content_hash, original_hash);
    assert!(result.trash.payload_available);
    assert!(!repository.path().join("docs").join("guide.md").exists());
    assert!(!backup_docs(&database, &project_id)
        .join("guide.md")
        .exists());
    let (tombstones, trash, baselines, manifest) = row_counts(&database);
    assert_eq!((tombstones, trash, baselines, manifest), (1, 1, 0, 0));
    let versions: i64 = Connection::open(database.file_path())
        .expect("inspect versions")
        .query_row(
            "SELECT count(*) FROM file_versions WHERE relative_path = 'guide.md'",
            [],
            |row| row.get(0),
        )
        .expect("versions");
    assert!(versions >= 2);

    let reconciled = DocsReconciliationService::new(&database)
        .reconcile(&project_id)
        .expect("reconcile after delete");
    assert_eq!(reconciled.status.pending_missing, 0);
    assert!(!reconciled
        .manifest
        .expect("manifest")
        .files
        .iter()
        .any(|file| file.relative_path == "guide.md"));
    let report = DocsPropagationService::new(&database)
        .propagate(&project_id)
        .expect("propagate after delete");
    assert_eq!(report.propagated_to_backup, 0);
    assert_eq!(report.propagated_to_repository, 0);
    assert!(!repository.path().join("docs").join("guide.md").exists());
}

#[test]
fn restore_recreates_both_copies_and_advances_the_baseline() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let hash = sha256_bytes(b"# Guide\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&hash))
        .expect("delete document");

    let restored = DocsTrashService::new(&database)
        .restore(&project_id, &deleted.trash.id)
        .expect("restore document");
    assert_eq!(restored.content_hash, hash);
    assert!(restored.baseline_advanced);
    assert_eq!(
        restored.restored_sides,
        vec!["repository".to_owned(), "backup".to_owned()]
    );
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Guide\n"
    );
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Guide\n"
    );
    let (tombstones, trash, baselines, _) = row_counts(&database);
    assert_eq!((tombstones, trash, baselines), (0, 0, 1));
    let (repo_hash, backup_hash): (String, String) = Connection::open(database.file_path())
        .expect("inspect baseline")
        .query_row(
            "SELECT repository_hash, backup_hash FROM docs_baselines WHERE relative_path = 'guide.md'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("baseline");
    assert_eq!(repo_hash, hash);
    assert_eq!(backup_hash, hash);
    let connection = Connection::open(database.file_path()).expect("inspect trash");
    let status: String = connection
        .query_row(
            "SELECT status FROM trash_entries WHERE id = ?1",
            params![deleted.trash.id],
            |row| row.get(0),
        )
        .expect("trash status");
    assert_eq!(status, "restored");
}

#[test]
fn export_creates_a_verified_copy_and_keeps_trash_available() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let hash = sha256_bytes(b"# Guide\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&hash))
        .expect("delete document");

    let exported = DocsTrashService::new(&database)
        .export(&project_id, &deleted.trash.id)
        .expect("export trash");
    assert_eq!(exported.content_hash, hash);
    let export_path = PathBuf::from(&exported.export_path);
    assert!(export_path.starts_with(project_store(&database, &project_id)));
    assert_eq!(fs::read(&export_path).expect("export"), b"# Guide\n");
    assert_eq!(sha256_file(&export_path).expect("export hash"), hash);
    assert_eq!(
        DocsTrashService::new(&database)
            .list(&project_id)
            .expect("trash")
            .len(),
        1
    );
}

#[test]
fn purge_removes_the_payload_and_rejects_a_second_restore() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let hash = sha256_bytes(b"# Guide\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&hash))
        .expect("delete document");

    let purged = DocsTrashService::new(&database)
        .purge(&project_id, &deleted.trash.id)
        .expect("purge");
    assert!(purged.purged);
    assert_eq!(
        DocsTrashService::new(&database)
            .list(&project_id)
            .expect("trash")
            .len(),
        0
    );
    let error = DocsTrashService::new(&database)
        .restore(&project_id, &deleted.trash.id)
        .expect_err("purged trash cannot be restored");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    let (tombstones, trash, _, _) = row_counts(&database);
    assert_eq!((tombstones, trash), (0, 0));
}

#[test]
fn divergent_copies_are_not_deleted() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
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
    let error = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", None)
        .expect_err("divergent copies must be refused");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Repository\n"
    );
    assert_eq!(
        fs::read(backup_docs(&database, &project_id).join("guide.md")).expect("backup"),
        b"# Backup\n"
    );
    assert!(DocsTrashService::new(&database)
        .list(&project_id)
        .expect("trash")
        .is_empty());
}

#[test]
fn changed_expected_hash_and_invalid_paths_are_refused() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let error = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&"f".repeat(64)))
        .expect_err("stale hash must be refused");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    assert!(DocsTrashService::new(&database)
        .list(&project_id)
        .expect("trash")
        .is_empty());

    let error = DocsTrashService::new(&database)
        .delete(&project_id, "../outside.md", None)
        .expect_err("traversal must be refused");
    assert_eq!(error.code, AppErrorCode::PathOutsideRoot);
    write_file(&repository.path().join("docs"), "asset.bin", &[0_u8, 1, 2]);
    let error = DocsTrashService::new(&database)
        .delete(&project_id, "asset.bin", None)
        .expect_err("non-Markdown files are not document deletions");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
}

#[test]
fn store_only_projects_delete_and_restore_without_a_repository_baseline() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = project_service(&database)
        .create_project("Store only", "")
        .expect("create project");
    let summary = project_service(&database)
        .get_project(&project.id)
        .expect("project summary");
    let store_docs = Path::new(&summary.docs_root.as_ref().expect("docs root").path).to_path_buf();
    write_file(&store_docs, "note.md", b"# Note\n");
    DocsReconciliationService::new(&database)
        .reconcile(&project.id)
        .expect("reconcile");
    let hash = sha256_bytes(b"# Note\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project.id, "note.md", Some(&hash))
        .expect("delete");
    assert!(!store_docs.join("note.md").exists());
    assert_eq!(
        DocsTrashService::new(&database)
            .list(&project.id)
            .expect("trash")
            .len(),
        1
    );
    let restored = DocsTrashService::new(&database)
        .restore(&project.id, &deleted.trash.id)
        .expect("restore");
    assert_eq!(restored.restored_sides, vec!["project_store".to_owned()]);
    assert!(!restored.baseline_advanced);
    assert_eq!(
        fs::read(store_docs.join("note.md")).expect("note"),
        b"# Note\n"
    );
}

#[test]
fn missing_payload_blocks_restore_without_deleting_anything() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let hash = sha256_bytes(b"# Guide\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&hash))
        .expect("delete document");
    let connection = Connection::open(database.file_path()).expect("inspect trash");
    let reference: String = connection
        .query_row(
            "SELECT payload_reference FROM trash_entries WHERE id = ?1",
            params![deleted.trash.id],
            |row| row.get(0),
        )
        .expect("payload reference");
    fs::remove_file(project_store(&database, &project_id).join(reference))
        .expect("remove payload fixture");
    let error = DocsTrashService::new(&database)
        .restore(&project_id, &deleted.trash.id)
        .expect_err("missing payload must fail");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    assert!(!repository.path().join("docs").join("guide.md").exists());
    assert_eq!(
        DocsTrashService::new(&database)
            .list(&project_id)
            .expect("trash")
            .len(),
        1
    );
}

#[test]
fn restore_never_overwrites_an_existing_file() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let hash = sha256_bytes(b"# Guide\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&hash))
        .expect("delete document");
    write_file(
        &repository.path().join("docs"),
        "guide.md",
        b"# Reappeared\n",
    );
    let error = DocsTrashService::new(&database)
        .restore(&project_id, &deleted.trash.id)
        .expect_err("existing file must not be overwritten");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("repository"),
        b"# Reappeared\n"
    );
    assert!(!backup_docs(&database, &project_id)
        .join("guide.md")
        .exists());
}

#[test]
fn trash_entries_survive_restart() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    {
        let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
        let project_id = setup_repository_project(&database, repository.path());
        let hash = sha256_bytes(b"# Guide\n");
        DocsTrashService::new(&database)
            .delete(&project_id, "guide.md", Some(&hash))
            .expect("delete document");
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("reopen database");
    let projects = project_service(&database)
        .list_projects()
        .expect("projects");
    let project_id = &projects[0].id;
    assert_eq!(
        DocsTrashService::new(&database)
            .list(project_id)
            .expect("trash")
            .len(),
        1
    );
    let manifest = DocsService::new(&database)
        .get_manifest(project_id)
        .expect("manifest");
    assert!(!manifest
        .files
        .iter()
        .any(|file| file.relative_path == "guide.md"));
}

#[test]
fn a_deleted_repository_does_not_delete_the_project_or_trash() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = setup_repository_project(&database, repository.path());
    let hash = sha256_bytes(b"# Guide\n");
    let deleted = DocsTrashService::new(&database)
        .delete(&project_id, "guide.md", Some(&hash))
        .expect("delete document");
    drop(database);
    fs::remove_dir_all(repository.path()).expect("remove repository directory");

    let database = AppDatabase::open_in_data_dir(data.path()).expect("reopen database");
    let project = project_service(&database)
        .get_project(&project_id)
        .expect("project survives");
    assert!(!project.repository.expect("repository record").available);
    assert!(!project.docs_root.expect("docs root record").available);
    assert_eq!(
        DocsTrashService::new(&database)
            .list(&project_id)
            .expect("trash")
            .len(),
        1
    );
    let error = DocsTrashService::new(&database)
        .restore(&project_id, &deleted.trash.id)
        .expect_err("restore waits for the repository to return");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
}
