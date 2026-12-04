use std::fs;
use std::path::Path;

use merlin::commands::projects::{
    archive_project, restore_project, set_chatgpt_project_url, update_project,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::projects::{
    DocsRootKind, DocsRootStatus, ProjectService, ProjectStatus, RepositoryConnectOutcome,
    PROJECT_STORE_DIRECTORIES,
};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

fn project_service(database: &AppDatabase) -> ProjectService<'_> {
    ProjectService::new(database)
}

fn create_project(
    database: &AppDatabase,
    name: &str,
) -> merlin::services::projects::ProjectSummary {
    project_service(database)
        .create_project(name, "Test project")
        .expect("create project")
}

#[test]
fn v2_database_upgrades_to_v3_and_preserves_settings_and_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    let v1_history = {
        let mut connection = Connection::open(&database_path).expect("open V2 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(2))
            .run(&mut connection)
            .expect("apply V1 and V2 through Refinery");
        connection
            .execute(
                "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)",
                params!["custom.setting", r#"{"value":42}"#, "2026-01-02T03:04:05Z"],
            )
            .expect("insert custom setting");
        connection
            .query_row(
                "SELECT version, name, applied_on, checksum FROM refinery_schema_history WHERE version = 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .expect("read V1 history")
    };

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V3");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 25);
    let preserved: String = connection
        .query_row(
            "SELECT value_json FROM settings WHERE key = 'custom.setting'",
            [],
            |row| row.get(0),
        )
        .expect("read custom setting");
    assert_eq!(preserved, r#"{"value":42}"#);
    let current_v1_history = connection
        .query_row(
            "SELECT version, name, applied_on, checksum FROM refinery_schema_history WHERE version = 1",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .expect("read preserved V1 history");
    assert_eq!(current_v1_history, v1_history);
}

#[test]
fn project_without_repository_creates_project_store_and_survives_reopen() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let created = create_project(&database, "Store-backed project");

    assert_eq!(created.status, ProjectStatus::Planned);
    assert!(created.project_store_ready);
    let docs_root = created.docs_root.expect("project-store docs root");
    assert_eq!(docs_root.kind, DocsRootKind::ProjectStore);
    assert_eq!(docs_root.status, DocsRootStatus::Active);
    assert!(docs_root.available);
    assert_eq!(
        Path::new(&docs_root.path).parent(),
        Some(Path::new(&created.project_store_path))
    );
    for directory_name in PROJECT_STORE_DIRECTORIES {
        assert!(Path::new(&created.project_store_path)
            .join(directory_name)
            .is_dir());
    }
    drop(database);

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened = project_service(&database)
        .get_project(&created.id)
        .expect("reload project");
    assert_eq!(reopened.id, created.id);
    assert_eq!(reopened.name, "Store-backed project");
    assert!(reopened.project_store_ready);
}

#[test]
fn repository_docs_root_is_detected_confirmed_and_never_created_implicitly() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    fs::create_dir(repository.path().join("docs")).expect("create detected docs folder");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = create_project(&database, "Repository project");

    let outcome = project_service(&database)
        .connect_repository(
            &project.id,
            repository.path().to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");
    let RepositoryConnectOutcome::Connected { project: connected } = outcome else {
        panic!("expected a connected repository");
    };
    assert!(connected.repository.as_ref().expect("repository").available);
    assert_eq!(
        connected.docs_root.as_ref().expect("docs root").status,
        DocsRootStatus::Skipped
    );

    let detection = project_service(&database)
        .detect_docs_root(&project.id)
        .expect("detect docs root");
    assert_eq!(detection.candidate_relative_path.as_deref(), Some("docs"));

    let confirmed = project_service(&database)
        .confirm_docs_root(&project.id, "docs")
        .expect("confirm docs root");
    let docs_root = confirmed.docs_root.clone().expect("confirmed docs root");
    assert_eq!(docs_root.kind, DocsRootKind::Repository);
    assert_eq!(docs_root.status, DocsRootStatus::Active);
    assert_eq!(docs_root.relative_path, "docs");
    assert_eq!(
        Path::new(&docs_root.path),
        repository
            .path()
            .join("docs")
            .canonicalize()
            .expect("canonical docs")
    );
    project_service(&database)
        .confirm_docs_root(&project.id, "docs")
        .expect("confirm docs root again");
    let connection = Connection::open(database.file_path()).expect("inspect docs roots");
    let root_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM docs_roots WHERE project_id = ?1",
            params![project.id],
            |row| row.get(0),
        )
        .expect("count docs roots");
    assert_eq!(root_count, 1);
    fs::remove_dir(repository.path().join("docs")).expect("remove docs folder");
    let missing = project_service(&database)
        .get_project(&project.id)
        .expect("reload missing docs root");
    let missing_root = missing.docs_root.expect("missing docs root");
    assert_eq!(missing_root.status, DocsRootStatus::Missing);
    assert!(!missing_root.available);
}

#[test]
fn docs_root_skip_and_create_require_explicit_actions() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = create_project(&database, "Repository project");

    project_service(&database)
        .connect_repository(
            &project.id,
            repository.path().to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");
    assert!(!repository.path().join("docs").exists());

    let detection = project_service(&database)
        .detect_docs_root(&project.id)
        .expect("detect docs root");
    assert_eq!(detection.candidate_relative_path, None);

    let skipped = project_service(&database)
        .skip_docs_root(&project.id)
        .expect("skip docs root");
    assert_eq!(
        skipped.docs_root.as_ref().expect("docs root").status,
        DocsRootStatus::Skipped
    );
    assert!(!repository.path().join("docs").exists());

    let created = project_service(&database)
        .create_docs_root(&project.id)
        .expect("create docs root");
    assert!(repository.path().join("docs").is_dir());
    assert_eq!(
        created.docs_root.as_ref().expect("docs root").kind,
        DocsRootKind::Repository
    );
}

#[test]
fn duplicate_repository_path_or_remote_identity_returns_existing_project() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let first_repository = tempfile::tempdir().expect("first repository");
    let second_repository = tempfile::tempdir().expect("second repository");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let first = create_project(&database, "First project");
    let second = create_project(&database, "Second project");
    let first_path = first_repository.path().to_str().expect("first path");
    let second_path = second_repository.path().to_str().expect("second path");

    project_service(&database)
        .connect_repository(
            &first.id,
            first_path,
            Some("https://example.com/team/repo.git"),
        )
        .expect("connect first repository");

    let duplicate_path = project_service(&database)
        .connect_repository(&second.id, first_path, None)
        .expect("attempt duplicate path");
    match duplicate_path {
        RepositoryConnectOutcome::AlreadyConnected {
            existing_project_id,
            existing_project_name,
            ..
        } => {
            assert_eq!(existing_project_id, first.id);
            assert_eq!(existing_project_name, "First project");
        }
        _ => panic!("duplicate path should not connect a second project"),
    }

    let duplicate_remote = project_service(&database)
        .connect_repository(
            &second.id,
            second_path,
            Some("https://example.com/team/repo.git"),
        )
        .expect("attempt duplicate remote identity");
    match duplicate_remote {
        RepositoryConnectOutcome::AlreadyConnected {
            existing_project_id,
            ..
        } => assert_eq!(existing_project_id, first.id),
        _ => panic!("duplicate remote identity should not connect a second project"),
    }
}

#[test]
fn path_validation_rejects_relative_missing_and_escape_attempts() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let outside = tempfile::tempdir().expect("outside directory");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = create_project(&database, "Path validation");

    let relative = project_service(&database)
        .connect_repository(&project.id, "relative/path", None)
        .expect_err("relative path must be rejected");
    assert_eq!(relative.code, AppErrorCode::InvalidRepository);

    let missing = project_service(&database)
        .connect_repository(
            &project.id,
            outside
                .path()
                .join("missing-repository")
                .to_str()
                .expect("missing path"),
            None,
        )
        .expect_err("missing path must be rejected");
    assert_eq!(missing.code, AppErrorCode::InvalidRepository);

    project_service(&database)
        .connect_repository(
            &project.id,
            repository.path().to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");

    let traversal = project_service(&database)
        .confirm_docs_root(&project.id, "../outside")
        .expect_err("traversal must be rejected");
    assert_eq!(traversal.code, AppErrorCode::InvalidDocsRoot);

    let absolute = project_service(&database)
        .confirm_docs_root(&project.id, outside.path().to_str().expect("outside path"))
        .expect_err("absolute docs path must be rejected");
    assert_eq!(absolute.code, AppErrorCode::InvalidDocsRoot);

    let missing_folder = project_service(&database)
        .confirm_docs_root(&project.id, "not-created")
        .expect_err("missing docs folder must be rejected");
    assert_eq!(missing_folder.code, AppErrorCode::InvalidDocsRoot);
}

#[test]
fn repository_must_not_contain_or_be_inside_application_data() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let application_data = data.path().join("application-data");
    fs::create_dir(&application_data).expect("create application data");
    let database = AppDatabase::open_in_data_dir(&application_data).expect("open database");
    let project = create_project(&database, "Containment");

    let inside = project_service(&database)
        .connect_repository(
            &project.id,
            application_data.to_str().expect("application data path"),
            None,
        )
        .expect_err("repository inside application data must be rejected");
    assert_eq!(inside.code, AppErrorCode::InvalidRepository);

    let contains = project_service(&database)
        .connect_repository(
            &project.id,
            data.path().to_str().expect("data parent path"),
            None,
        )
        .expect_err("repository containing application data must be rejected");
    assert_eq!(contains.code, AppErrorCode::InvalidRepository);
}

#[test]
fn project_store_creation_is_idempotent_and_isolated() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let first = create_project(&database, "First");
    let second = create_project(&database, "Second");
    assert_ne!(first.project_store_path, second.project_store_path);
    assert!(Path::new(&first.project_store_path).is_dir());
    assert!(Path::new(&second.project_store_path).is_dir());
    let data_root = data.path().canonicalize().expect("canonical data root");
    assert!(Path::new(&first.project_store_path).starts_with(&data_root));
    assert!(Path::new(&second.project_store_path).starts_with(&data_root));

    drop(database);
    let database = AppDatabase::open_in_data_dir(data.path()).expect("reopen database");
    let reopened = project_service(&database)
        .get_project(&first.id)
        .expect("reload first project");
    assert!(reopened.project_store_ready);
    assert!(Path::new(&reopened.project_store_path)
        .join("docs")
        .is_dir());
}

#[test]
fn v12_database_upgrades_to_v13_and_preserves_existing_project_data() {
    const LEGACY_PROJECT_ID: &str = "11111111-1111-4111-8111-111111111111";
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V12 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(12))
            .run(&mut connection)
            .expect("apply V1 through V12 through Refinery");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, 'archived', ?4, ?4)",
                params![
                    LEGACY_PROJECT_ID,
                    "Legacy archived project",
                    "Existing V3 project data",
                    "2026-01-02T03:04:05Z"
                ],
            )
            .expect("insert V3 project");
    }

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V13");
    let project = project_service(&database)
        .get_project(LEGACY_PROJECT_ID)
        .expect("read upgraded project");
    assert_eq!(project.name, "Legacy archived project");
    assert_eq!(project.description, "Existing V3 project data");
    assert_eq!(project.status, ProjectStatus::Archived);
    assert_eq!(project.archived_at, None);
    assert_eq!(project.archive_reason, None);
    assert_eq!(project.status_before_archive, None);
    assert_eq!(project.chatgpt_project_url, None);
    drop(database);

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 25);
    let columns: i64 = connection
        .query_row(
            "SELECT count(*) FROM pragma_table_info('projects') \
             WHERE name IN ('archived_at', 'archive_reason', 'chatgpt_project_url', \
                'status_before_archive')",
            [],
            |row| row.get(0),
        )
        .expect("count lifecycle columns");
    assert_eq!(columns, 4);
    drop(connection);

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen V13 database");
    let restored = project_service(&database)
        .restore_project(LEGACY_PROJECT_ID)
        .expect("restore legacy archived project");
    assert_eq!(restored.status, ProjectStatus::Planned);
    assert_eq!(restored.archived_at, None);
    assert_eq!(restored.archive_reason, None);
    assert_eq!(restored.status_before_archive, None);
}

#[test]
fn project_lifecycle_round_trips_through_reopen() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let created = create_project(&database, "Lifecycle project");

    let updated = project_service(&database)
        .update_project(
            &created.id,
            "  Renamed project  ",
            "  Edited without a repository  ",
            "active",
        )
        .expect("update project");
    assert_eq!(updated.name, "Renamed project");
    assert_eq!(updated.description, "Edited without a repository");
    assert_eq!(updated.status, ProjectStatus::Active);
    assert!(updated.repository.is_none());
    assert!(updated.updated_at >= created.updated_at);

    let archived = project_service(&database)
        .archive_project(&created.id, Some("  waiting for client review  "))
        .expect("archive project");
    assert_eq!(archived.status, ProjectStatus::Archived);
    assert!(archived.archived_at.is_some());
    assert_eq!(
        archived.archive_reason.as_deref(),
        Some("waiting for client review")
    );
    assert_eq!(archived.status_before_archive, Some(ProjectStatus::Active));
    drop(database);

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened = project_service(&database)
        .get_project(&created.id)
        .expect("reload archived project");
    assert_eq!(reopened.status, ProjectStatus::Archived);
    assert_eq!(reopened.archive_reason, archived.archive_reason);
    assert_eq!(reopened.archived_at, archived.archived_at);
    assert_eq!(reopened.status_before_archive, Some(ProjectStatus::Active));
    assert_eq!(reopened.name, "Renamed project");

    let restored = project_service(&database)
        .restore_project(&created.id)
        .expect("restore project");
    assert_eq!(restored.status, ProjectStatus::Active);
    assert_eq!(restored.archived_at, None);
    assert_eq!(restored.archive_reason, None);
    assert_eq!(restored.status_before_archive, None);
    drop(database);

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database again");
    let reopened = project_service(&database)
        .get_project(&created.id)
        .expect("reload restored project");
    assert_eq!(reopened.status, ProjectStatus::Active);
    assert_eq!(reopened.archived_at, None);
}

#[test]
fn chatgpt_project_url_round_trips_and_invalid_values_never_replace_the_stored_url() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let project = create_project(&database, "URL project");

    let saved = project_service(&database)
        .set_chatgpt_project_url(&project.id, Some("https://chatgpt.com/g/example-project"))
        .expect("save ChatGPT project URL");
    assert_eq!(
        saved.chatgpt_project_url.as_deref(),
        Some("https://chatgpt.com/g/example-project")
    );

    let rejected = project_service(&database)
        .set_chatgpt_project_url(&project.id, Some("http://chatgpt.com/g/insecure"))
        .expect_err("non-HTTPS URL must be rejected");
    assert_eq!(rejected.code, AppErrorCode::InvalidUrl);
    let unchanged = project_service(&database)
        .get_project(&project.id)
        .expect("reload project");
    assert_eq!(
        unchanged.chatgpt_project_url.as_deref(),
        Some("https://chatgpt.com/g/example-project")
    );

    let rejected = project_service(&database)
        .set_chatgpt_project_url(&project.id, Some("https://example.com/has space"))
        .expect_err("whitespace URL must be rejected");
    assert_eq!(rejected.code, AppErrorCode::InvalidUrl);
    let rejected = project_service(&database)
        .set_chatgpt_project_url(&project.id, Some("https://example.com\\path"))
        .expect_err("backslash URL must be rejected");
    assert_eq!(rejected.code, AppErrorCode::InvalidUrl);

    let cleared = project_service(&database)
        .set_chatgpt_project_url(&project.id, Some("   "))
        .expect("clear URL");
    assert_eq!(cleared.chatgpt_project_url, None);
    drop(database);

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened = project_service(&database)
        .get_project(&project.id)
        .expect("reload project after reopen");
    assert_eq!(reopened.chatgpt_project_url, None);
}

#[test]
fn list_and_detail_reads_survive_an_unavailable_repository() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let repository_path = repository.path().to_path_buf();
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = create_project(&database, "Repository project");
    project_service(&database)
        .connect_repository(
            &project.id,
            repository_path.to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");
    fs::remove_dir_all(&repository_path).expect("remove repository directory");

    let listed = project_service(&database)
        .list_projects()
        .expect("list projects while the repository is unavailable");
    let listed_project = listed
        .iter()
        .find(|candidate| candidate.id == project.id)
        .expect("listed project");
    let repository_summary = listed_project
        .repository
        .as_ref()
        .expect("repository summary");
    assert!(!repository_summary.available);
    assert_eq!(listed_project.status, ProjectStatus::Planned);

    let detail = project_service(&database)
        .get_project(&project.id)
        .expect("read missing project repository");
    assert!(!detail.repository.expect("repository summary").available);
}

#[test]
fn lifecycle_commands_validate_ids_statuses_reasons_and_urls() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let project = create_project(&database, "Command validation");

    let invalid_id = update_project(&database, "not-a-project-id", "Name", "", "active")
        .expect_err("invalid project ID");
    assert_eq!(invalid_id.code, AppErrorCode::InvalidProject);

    let invalid_status =
        update_project(&database, &project.id, "Name", "", "bogus").expect_err("invalid status");
    assert_eq!(invalid_status.code, AppErrorCode::InvalidProject);

    let archived_status = update_project(&database, &project.id, "Name", "", "archived")
        .expect_err("archived status requires the archive action");
    assert_eq!(archived_status.code, AppErrorCode::InvalidProject);

    let empty_name =
        update_project(&database, &project.id, "   ", "", "active").expect_err("empty name");
    assert_eq!(empty_name.code, AppErrorCode::InvalidProject);

    let missing = archive_project(&database, "22222222-2222-4222-8222-222222222222", None)
        .expect_err("missing project");
    assert_eq!(missing.code, AppErrorCode::InvalidProject);

    let long_reason = "x".repeat(2_001);
    let invalid_reason = archive_project(&database, &project.id, Some(&long_reason))
        .expect_err("oversized archive reason");
    assert_eq!(invalid_reason.code, AppErrorCode::InvalidProject);

    let non_archived_restore =
        restore_project(&database, &project.id).expect_err("restore of a non-archived project");
    assert_eq!(non_archived_restore.code, AppErrorCode::InvalidProject);

    let archived = archive_project(&database, &project.id, None).expect("archive project");
    assert_eq!(archived.archive_reason, None);
    let archived_update = update_project(&database, &project.id, "Blocked", "", "active")
        .expect_err("archived projects cannot be edited directly");
    assert_eq!(archived_update.code, AppErrorCode::InvalidProject);
    let archived_archive = archive_project(&database, &project.id, None)
        .expect_err("archived projects cannot be archived again");
    assert_eq!(archived_archive.code, AppErrorCode::InvalidProject);

    let restored = restore_project(&database, &project.id).expect("restore project");
    assert_eq!(restored.status, ProjectStatus::Planned);
    let second_restore = restore_project(&database, &project.id)
        .expect_err("restored projects cannot be restored again");
    assert_eq!(second_restore.code, AppErrorCode::InvalidProject);

    let invalid_url = set_chatgpt_project_url(&database, &project.id, Some("ftp://example.com"))
        .expect_err("non-HTTPS URL");
    assert_eq!(invalid_url.code, AppErrorCode::InvalidUrl);
    let saved = set_chatgpt_project_url(
        &database,
        &project.id,
        Some("https://chatgpt.com/g/command-validation"),
    )
    .expect("save URL");
    assert_eq!(
        saved.chatgpt_project_url.as_deref(),
        Some("https://chatgpt.com/g/command-validation")
    );
}

#[cfg(windows)]
#[test]
fn docs_root_symlink_escape_is_rejected_when_the_os_permits_the_fixture() {
    use std::os::windows::fs::symlink_dir;

    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let outside = tempfile::tempdir().expect("outside directory");
    if symlink_dir(outside.path(), repository.path().join("linked-docs")).is_err() {
        eprintln!("symlink escape fixture skipped because the OS denied symlink creation");
        return;
    }
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = create_project(&database, "Symlink escape");
    project_service(&database)
        .connect_repository(
            &project.id,
            repository.path().to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");

    let error = project_service(&database)
        .confirm_docs_root(&project.id, "linked-docs")
        .expect_err("symlink escape must be rejected");
    assert_eq!(error.code, AppErrorCode::InvalidDocsRoot);
}
