use std::fs;
use std::path::{Path, PathBuf};

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::filesystem::hash::sha256_bytes;
use merlin::services::docs_backup::{
    BackupInterruptionPoint, DocsBackupOutcome, DocsBackupService, DocsBackupState,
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

fn repository_project(database: &AppDatabase, repository: &Path) -> String {
    let project = project_service(database)
        .create_project("Backup project", "P2-M3 proof")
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
    project.id
}

fn write_file(root: &Path, relative_path: &str, bytes: &[u8]) {
    let path = root.join(relative_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture directory");
    }
    fs::write(path, bytes).expect("write fixture file");
}

fn project_store_docs(database: &AppDatabase, project_id: &str) -> PathBuf {
    Path::new(
        &project_service(database)
            .get_project(project_id)
            .expect("project summary")
            .project_store_path,
    )
    .join("docs")
}

fn write_standard_docs(repository: &Path) {
    let docs = repository.join("docs");
    write_file(
        &docs,
        "guide.md",
        b"# Guide\n\n| Feature | State |\n| --- | --- |\n| Backup | kept |\n\n- [x] Done\n",
    );
    write_file(
        &docs,
        "nested/personal/notes.md",
        b"---\ntitle: Personal\n---\n\n# Notes\n\nKeep me.\n",
    );
    write_file(&docs, "asset.bin", &[0_u8, 159, 146, 150]);
    write_file(&docs, ".git/config", b"[remote]\n\turl = not-a-document\n");
}

#[test]
fn v4_database_upgrades_to_current_and_preserves_manifest_rows() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V4 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(4))
            .run(&mut connection)
            .expect("apply migrations through V4");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, ?2, '', 'planned', ?3, ?3)",
                params![
                    "11111111-1111-4111-8111-111111111111",
                    "Preserved backup project",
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
        connection
            .execute(
                "INSERT INTO docs_files (\
                    id, project_id, docs_root_id, relative_path, kind, size_bytes, encoding, \
                    features_json, status, first_seen_at, last_seen_at, updated_at\
                 ) VALUES (?1, ?2, ?3, 'guide.md', 'markdown', 7, 'utf-8', '[]', 'present', ?4, ?4, ?4)",
                params![
                    "33333333-3333-4333-8333-333333333333",
                    "11111111-1111-4111-8111-111111111111",
                    "22222222-2222-4222-8222-222222222222",
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert manifest row");
    }

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V5");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 22);
    let manifest_path: String = connection
        .query_row("SELECT relative_path FROM docs_files", [], |row| row.get(0))
        .expect("read preserved manifest");
    assert_eq!(manifest_path, "guide.md");
    for table in ["docs_backup_state", "docs_backup_files", "docs_baselines"] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("read backup table");
        assert_eq!(count, 1, "{table} should exist");
    }
}

#[test]
fn enrollment_copies_the_docs_root_records_baselines_and_survives_restart() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_standard_docs(repository.path());
    let canary = "MERLIN_BACKUP_CONTENT_CANARY_DO_NOT_STORE";
    write_file(
        &repository.path().join("docs"),
        "canary.md",
        format!("# Canary\n\n{canary}\n").as_bytes(),
    );
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let service = DocsBackupService::new(&database);

    let initial = service.status(&project_id).expect("initial backup status");
    assert_eq!(initial.state, DocsBackupState::NotCreated);
    assert!(initial.repository_backed);
    assert!(initial.repository_available);
    assert_eq!(initial.file_count, 0);

    let report = service.enroll(&project_id).expect("enroll backup");
    assert_eq!(report.summary.state, DocsBackupState::Current);
    assert_eq!(report.summary.file_count, 4);
    assert_eq!(report.summary.baseline_count, 4);
    assert_eq!(report.copied, 4);
    assert_eq!(report.preserved, 0);
    assert_eq!(report.missing, 0);

    let backup_docs = project_store_docs(&database, &project_id);
    for relative_path in [
        "guide.md",
        "nested/personal/notes.md",
        "asset.bin",
        "canary.md",
    ] {
        let source = fs::read(repository.path().join("docs").join(relative_path)).expect("source");
        let backup = fs::read(backup_docs.join(relative_path)).expect("backup");
        assert_eq!(source, backup, "{relative_path} should be byte-identical");
    }
    assert!(!backup_docs.join(".git").exists());
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("source unchanged"),
        fs::read(backup_docs.join("guide.md")).expect("backup")
    );

    let connection = Connection::open(database.file_path()).expect("inspect baselines");
    let baseline_count: i64 = connection
        .query_row("SELECT count(*) FROM docs_baselines", [], |row| row.get(0))
        .expect("count baselines");
    assert_eq!(baseline_count, 4);
    let mismatched: i64 = connection
        .query_row(
            "SELECT count(*) FROM docs_baselines WHERE repository_hash <> backup_hash",
            [],
            |row| row.get(0),
        )
        .expect("compare baseline hashes");
    assert_eq!(mismatched, 0);
    let guide_hash: String = connection
        .query_row(
            "SELECT repository_hash FROM docs_baselines WHERE relative_path = 'guide.md'",
            [],
            |row| row.get(0),
        )
        .expect("read guide baseline");
    assert_eq!(
        guide_hash,
        sha256_bytes(
            fs::read(repository.path().join("docs").join("guide.md"))
                .expect("read guide")
                .as_slice()
        )
    );
    drop(connection);

    let already = service
        .enroll(&project_id)
        .expect_err("second enrollment must require refresh");
    assert_eq!(already.code, AppErrorCode::DocsBackup);

    drop(database);
    let database = AppDatabase::open_in_data_dir(data.path()).expect("reopen database");
    let reopened = DocsBackupService::new(&database)
        .status(&project_id)
        .expect("restarted status");
    assert_eq!(reopened.state, DocsBackupState::Current);
    assert_eq!(reopened.file_count, 4);
    assert_eq!(reopened.baseline_count, 4);
    assert!(reopened.last_verified_at.is_some());

    for entry in fs::read_dir(data.path()).expect("data entries") {
        let path = entry.expect("data entry").path();
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if file_name.starts_with("merlin.sqlite3") {
            let bytes = fs::read(&path).expect("read database file");
            assert!(
                !bytes
                    .windows(canary.len())
                    .any(|window| window == canary.as_bytes()),
                "document content must not be stored in SQLite"
            );
        }
    }
}

#[test]
fn refresh_updates_only_source_changes_and_never_overwrites_a_divergent_backup() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let docs = repository.path().join("docs");
    write_file(&docs, "a.md", b"# A1\n");
    write_file(&docs, "b.md", b"# B1\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let service = DocsBackupService::new(&database);
    service.enroll(&project_id).expect("enroll backup");
    let backup_docs = project_store_docs(&database, &project_id);

    fs::write(docs.join("a.md"), b"# A2\n").expect("change source A");
    let report = service.refresh(&project_id).expect("refresh source change");
    assert_eq!(report.summary.state, DocsBackupState::Current);
    assert_eq!(report.copied, 1);
    assert_eq!(report.unchanged, 1);
    assert_eq!(
        fs::read(backup_docs.join("a.md")).expect("backup A"),
        b"# A2\n"
    );
    assert_eq!(
        fs::read(backup_docs.join("b.md")).expect("backup B"),
        b"# B1\n"
    );

    fs::write(backup_docs.join("b.md"), b"# B-EXTERNAL\n").expect("change backup B");
    let divergent = service
        .refresh(&project_id)
        .expect("refresh divergent backup");
    assert_eq!(divergent.summary.state, DocsBackupState::RecoveryRequired);
    assert_eq!(divergent.summary.divergent_count, 1);
    assert_eq!(divergent.preserved, 1);
    assert_eq!(
        fs::read(backup_docs.join("b.md")).expect("divergent backup preserved"),
        b"# B-EXTERNAL\n"
    );
    assert_eq!(
        fs::read(docs.join("b.md")).expect("source B unchanged"),
        b"# B1\n"
    );

    fs::write(docs.join("b.md"), b"# B2\n").expect("change source B");
    let both_changed = service.refresh(&project_id).expect("refresh both changes");
    assert_eq!(
        both_changed.summary.state,
        DocsBackupState::RecoveryRequired
    );
    assert_eq!(
        fs::read(backup_docs.join("b.md")).expect("divergent backup still preserved"),
        b"# B-EXTERNAL\n"
    );
    assert_eq!(fs::read(docs.join("b.md")).expect("source B2"), b"# B2\n");

    let connection = Connection::open(database.file_path()).expect("inspect baseline");
    let state: String = connection
        .query_row(
            "SELECT state FROM docs_baselines WHERE relative_path = 'b.md'",
            [],
            |row| row.get(0),
        )
        .expect("read divergent baseline");
    assert_eq!(state, "recovery_required");
    drop(connection);

    // Restoring the backup to its last baseline lets the safe protocol carry the repository
    // change forward without overwriting an unexpected copy.
    fs::write(backup_docs.join("b.md"), b"# B1\n").expect("restore baseline backup");
    let recovered = service
        .refresh(&project_id)
        .expect("refresh restored backup");
    assert_eq!(recovered.summary.state, DocsBackupState::Current);
    assert_eq!(
        fs::read(backup_docs.join("b.md")).expect("backup B2"),
        b"# B2\n"
    );
    assert_eq!(fs::read(docs.join("b.md")).expect("source B2"), b"# B2\n");

    let idempotent = service.refresh(&project_id).expect("idempotent refresh");
    assert_eq!(idempotent.summary.state, DocsBackupState::Current);
    assert_eq!(idempotent.copied, 0);
    assert_eq!(idempotent.unchanged, 2);
    assert_eq!(idempotent.summary.baseline_count, 2);
}

#[test]
fn missing_sources_are_ambiguous_and_the_backup_is_preserved() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let docs = repository.path().join("docs");
    write_file(&docs, "guide.md", b"# Guide\n");
    write_file(&docs, "removed.md", b"# Removed\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let service = DocsBackupService::new(&database);
    service.enroll(&project_id).expect("enroll backup");
    let backup_docs = project_store_docs(&database, &project_id);

    fs::remove_file(docs.join("removed.md")).expect("remove source file");
    let report = service
        .refresh(&project_id)
        .expect("refresh missing source");
    assert_eq!(report.summary.state, DocsBackupState::Stale);
    assert_eq!(report.summary.missing_source_count, 1);
    assert_eq!(report.missing, 1);
    assert_eq!(
        fs::read(backup_docs.join("removed.md")).expect("backup preserved"),
        b"# Removed\n"
    );
    let connection = Connection::open(database.file_path()).expect("inspect missing baseline");
    let state: String = connection
        .query_row(
            "SELECT state FROM docs_baselines WHERE relative_path = 'removed.md'",
            [],
            |row| row.get(0),
        )
        .expect("read missing baseline");
    assert_eq!(state, "stale");
    drop(connection);

    fs::write(docs.join("removed.md"), b"# Removed\n").expect("restore source file");
    write_file(&docs, "added.md", b"# Added\n");
    let restored = service
        .refresh(&project_id)
        .expect("refresh restored source");
    assert_eq!(restored.summary.state, DocsBackupState::Current);
    assert_eq!(restored.summary.missing_source_count, 0);
    assert_eq!(restored.copied, 1);
    assert_eq!(
        fs::read(backup_docs.join("added.md")).expect("added backup"),
        b"# Added\n"
    );
    assert_eq!(
        fs::read(backup_docs.join("removed.md")).expect("restored backup"),
        b"# Removed\n"
    );
}

#[test]
fn unavailable_repository_supports_explicit_deferral_then_enrollment() {
    let parent = tempfile::tempdir().expect("temporary parent");
    let repository = parent.path().join("repository");
    write_file(&repository.join("docs"), "guide.md", b"# Guide\n");
    let data = parent.path().join("data");
    fs::create_dir(&data).expect("create data directory");
    let database = AppDatabase::open_in_data_dir(&data).expect("open database");
    let project_id = repository_project(&database, &repository);
    let service = DocsBackupService::new(&database);

    fs::remove_dir_all(repository.join("docs")).expect("make Docs root unavailable");
    let unavailable = service.status(&project_id).expect("unavailable status");
    assert_eq!(unavailable.state, DocsBackupState::NotCreated);
    assert!(unavailable.repository_backed);
    assert!(!unavailable.repository_available);
    let error = service
        .enroll(&project_id)
        .expect_err("unavailable repository cannot enroll");
    assert_eq!(error.code, AppErrorCode::DocsBackup);

    let deferred = service.defer(&project_id).expect("defer backup");
    assert_eq!(deferred.state, DocsBackupState::Deferred);
    assert!(!deferred.repository_available);
    assert!(deferred.enrolled_at.is_none());

    write_file(&repository.join("docs"), "guide.md", b"# Guide\n");
    let ready = service.status(&project_id).expect("ready deferred status");
    assert_eq!(ready.state, DocsBackupState::Deferred);
    assert!(ready.repository_available);
    let report = service.enroll(&project_id).expect("enroll after deferral");
    assert_eq!(report.summary.state, DocsBackupState::Current);
    assert!(report.summary.enrolled_at.is_some());
}

#[test]
fn store_only_projects_have_no_repository_baseline() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = project_service(&database)
        .create_project("Store only", "")
        .expect("create project");
    let service = DocsBackupService::new(&database);
    let status = service.status(&project.id).expect("store-only status");
    assert_eq!(status.state, DocsBackupState::StoreOnly);
    assert!(!status.repository_backed);
    assert!(status.docs_root_configured);
    assert_eq!(status.file_count, 0);
    assert_eq!(status.baseline_count, 0);

    let error = service
        .enroll(&project.id)
        .expect_err("store-only project cannot enroll a repository backup");
    assert_eq!(error.code, AppErrorCode::DocsBackup);
    let connection = Connection::open(database.file_path()).expect("inspect baselines");
    let baselines: i64 = connection
        .query_row("SELECT count(*) FROM docs_baselines", [], |row| row.get(0))
        .expect("count baselines");
    assert_eq!(baselines, 0);
}

#[test]
fn first_enrollment_adopts_identical_files_and_preserves_divergent_ones() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let docs = repository.path().join("docs");
    write_file(&docs, "guide.md", b"# Same\n");
    write_file(&docs, "other.md", b"# Other\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let backup_docs = project_store_docs(&database, &project_id);
    write_file(&backup_docs, "guide.md", b"# Same\n");
    let service = DocsBackupService::new(&database);
    let adopted = service.enroll(&project_id).expect("adopt identical backup");
    assert_eq!(adopted.summary.state, DocsBackupState::Current);
    assert_eq!(adopted.copied, 1);
    assert_eq!(adopted.unchanged, 1);
    assert_eq!(adopted.summary.baseline_count, 2);

    let divergent_data = tempfile::tempdir().expect("divergent data directory");
    let divergent_repository = tempfile::tempdir().expect("divergent repository");
    write_file(
        &divergent_repository.path().join("docs"),
        "guide.md",
        b"# Source\n",
    );
    let divergent_database =
        AppDatabase::open_in_data_dir(divergent_data.path()).expect("open divergent database");
    let divergent_project = repository_project(&divergent_database, divergent_repository.path());
    let divergent_backup = project_store_docs(&divergent_database, &divergent_project);
    write_file(
        &divergent_backup,
        "guide.md",
        b"# Existing diverged backup\n",
    );
    let divergent_service = DocsBackupService::new(&divergent_database);
    let preserved = divergent_service
        .enroll(&divergent_project)
        .expect("enroll with divergent backup");
    assert_eq!(preserved.summary.state, DocsBackupState::RecoveryRequired);
    assert_eq!(preserved.summary.file_count, 1);
    assert_eq!(preserved.summary.baseline_count, 0);
    assert_eq!(preserved.summary.divergent_count, 1);
    assert_eq!(preserved.preserved, 1);
    assert_eq!(
        fs::read(divergent_backup.join("guide.md")).expect("divergent copy"),
        b"# Existing diverged backup\n"
    );
}

#[test]
fn deterministic_interruption_at_each_publication_stage_records_no_baseline() {
    for point in [
        BackupInterruptionPoint::AfterStagingWrite,
        BackupInterruptionPoint::AfterPublishBeforeVerify,
        BackupInterruptionPoint::AfterVerifyBeforeCommit,
    ] {
        let data = tempfile::tempdir().expect("temporary data directory");
        let repository = tempfile::tempdir().expect("temporary repository");
        write_file(&repository.path().join("docs"), "guide.md", b"# V1\n");
        let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
        let project_id = repository_project(&database, repository.path());
        let service = DocsBackupService::new(&database);

        let outcome = service
            .enroll_with_interruption(&project_id, Some(point))
            .expect("run interrupted enrollment");
        match outcome {
            DocsBackupOutcome::Interrupted(reported) => assert_eq!(reported, point),
            DocsBackupOutcome::Completed(_) => panic!("{point:?} should interrupt"),
        }
        let interrupted_status = service.status(&project_id).expect("interrupted status");
        assert_eq!(interrupted_status.state, DocsBackupState::NotCreated);
        assert_eq!(interrupted_status.baseline_count, 0);
        assert_eq!(interrupted_status.file_count, 0);
        let backup_docs = project_store_docs(&database, &project_id);
        match point {
            BackupInterruptionPoint::AfterStagingWrite => {
                assert!(!backup_docs.join("guide.md").exists());
                assert!(
                    has_staging_file(&backup_docs),
                    "the interrupted staging file remains for diagnosis"
                );
            }
            BackupInterruptionPoint::AfterPublishBeforeVerify
            | BackupInterruptionPoint::AfterVerifyBeforeCommit => {
                assert_eq!(
                    fs::read(backup_docs.join("guide.md")).expect("published destination"),
                    b"# V1\n"
                );
            }
        }

        let recovered = service
            .enroll(&project_id)
            .expect("recover interrupted enrollment");
        assert_eq!(recovered.summary.state, DocsBackupState::Current);
        assert_eq!(recovered.summary.baseline_count, 1);
        assert_eq!(
            fs::read(backup_docs.join("guide.md")).expect("recovered backup"),
            b"# V1\n"
        );
    }
}

fn has_staging_file(root: &Path) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if has_staging_file(&path) {
                return true;
            }
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if name.starts_with(".merlin-backup-") && name.ends_with(".staged") {
            return true;
        }
    }
    false
}

#[cfg(windows)]
#[test]
fn links_are_not_followed_into_or_out_of_the_backup_when_the_os_permits_the_fixture() {
    use std::os::windows::fs::symlink_dir;

    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let outside = tempfile::tempdir().expect("outside directory");
    write_file(outside.path(), "outside-secret.md", b"# Outside\n");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    if symlink_dir(
        outside.path(),
        repository.path().join("docs").join("linked"),
    )
    .is_err()
    {
        eprintln!("source link fixture skipped because the OS denied link creation");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let service = DocsBackupService::new(&database);
    let report = service
        .enroll(&project_id)
        .expect("enroll with source link");
    assert_eq!(report.summary.state, DocsBackupState::Current);
    assert_eq!(report.skipped, 1);
    let backup_docs = project_store_docs(&database, &project_id);
    assert!(!backup_docs.join("linked").exists());
    assert!(!has_file_named(&backup_docs, "outside-secret.md"));

    let destination_data = tempfile::tempdir().expect("destination data directory");
    let destination_repository = tempfile::tempdir().expect("destination repository");
    let destination_outside = tempfile::tempdir().expect("destination outside directory");
    write_file(
        &destination_repository.path().join("docs"),
        "nested/guide.md",
        b"# Nested guide\n",
    );
    let destination_database =
        AppDatabase::open_in_data_dir(destination_data.path()).expect("open destination database");
    let destination_project =
        repository_project(&destination_database, destination_repository.path());
    let destination_backup = project_store_docs(&destination_database, &destination_project);
    fs::create_dir_all(&destination_backup).expect("create backup root");
    if symlink_dir(
        destination_outside.path(),
        destination_backup.join("nested"),
    )
    .is_err()
    {
        eprintln!("destination link fixture skipped because the OS denied link creation");
        return;
    }
    let destination_service = DocsBackupService::new(&destination_database);
    let destination_report = destination_service
        .enroll(&destination_project)
        .expect("enroll with destination link");
    assert_eq!(
        destination_report.summary.state,
        DocsBackupState::RecoveryRequired
    );
    assert_eq!(destination_report.summary.divergent_count, 1);
    assert!(!destination_outside.path().join("guide.md").exists());
}

#[cfg(windows)]
fn has_file_named(root: &Path, name: &str) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if has_file_named(&path, name) {
                return true;
            }
            continue;
        }
        if path.file_name().and_then(|value| value.to_str()) == Some(name) {
            return true;
        }
    }
    false
}

#[test]
fn missing_backup_root_is_reported_and_refresh_recreates_verified_copies() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let service = DocsBackupService::new(&database);
    service.enroll(&project_id).expect("enroll backup");
    let backup_docs = project_store_docs(&database, &project_id);
    fs::remove_dir_all(&backup_docs).expect("remove backup directory");

    let missing = service.status(&project_id).expect("missing backup status");
    assert_eq!(missing.state, DocsBackupState::RecoveryRequired);
    assert!(!missing.backup_root_available);
    assert_eq!(missing.baseline_count, 1);

    let restored = service.refresh(&project_id).expect("recreate backup");
    assert_eq!(restored.summary.state, DocsBackupState::Current);
    assert!(restored.summary.backup_root_available);
    assert_eq!(
        fs::read(backup_docs.join("guide.md")).expect("restored backup"),
        b"# Guide\n"
    );
}

#[test]
fn changing_the_docs_root_requires_a_rebuilt_backup_snapshot() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "one.md", b"# One\n");
    write_file(
        &repository.path().join("documentation"),
        "two.md",
        b"# Two\n",
    );
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path());
    let service = DocsBackupService::new(&database);
    service.enroll(&project_id).expect("enroll first root");
    let backup_docs = project_store_docs(&database, &project_id);
    assert!(backup_docs.join("one.md").exists());

    project_service(&database)
        .confirm_docs_root(&project_id, "documentation")
        .expect("confirm replacement Docs root");
    let changed = service.status(&project_id).expect("changed root status");
    assert_eq!(changed.state, DocsBackupState::RecoveryRequired);
    assert!(changed.docs_root_changed);

    let rebuilt = service
        .refresh(&project_id)
        .expect("rebuild backup snapshot");
    assert_eq!(rebuilt.summary.state, DocsBackupState::Current);
    assert!(!rebuilt.summary.docs_root_changed);
    assert_eq!(rebuilt.summary.file_count, 1);
    assert_eq!(
        fs::read(backup_docs.join("two.md")).expect("new root backup"),
        b"# Two\n"
    );
    assert!(
        backup_docs.join("one.md").exists(),
        "old backup bytes are preserved rather than deleted"
    );
}
