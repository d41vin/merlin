use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use merlin::commands::launch_actions::{
    create_launch_action, delete_launch_action, list_launch_actions, open_chatgpt_project_url,
    update_launch_action,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::launch::{ProcessSpawner, SystemOpener, ValidatedLaunch};
use merlin::services::launch_actions::{
    LaunchActionInput, LaunchActionKind, LaunchActionService, LaunchArgument,
};
use merlin::services::projects::ProjectService;
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const PROJECT_ID: &str = "11111111-1111-4111-8111-111111111111";
const SECRET_MARKER: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz012345";

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecordedLaunch {
    executable: PathBuf,
    working_directory: PathBuf,
    arguments: Vec<String>,
}

#[derive(Default)]
struct FakeBackend {
    urls: RefCell<Vec<String>>,
    folders: RefCell<Vec<PathBuf>>,
    applications: RefCell<Vec<RecordedLaunch>>,
    terminals: RefCell<Vec<RecordedLaunch>>,
}

impl SystemOpener for FakeBackend {
    fn open_url(&self, url: &str) -> Result<(), merlin::error::AppError> {
        self.urls.borrow_mut().push(url.to_owned());
        Ok(())
    }

    fn open_folder(&self, path: &Path) -> Result<(), merlin::error::AppError> {
        self.folders.borrow_mut().push(path.to_path_buf());
        Ok(())
    }
}

impl ProcessSpawner for FakeBackend {
    fn spawn_application(&self, launch: &ValidatedLaunch) -> Result<(), merlin::error::AppError> {
        self.applications.borrow_mut().push(record(launch));
        Ok(())
    }

    fn spawn_terminal(&self, launch: &ValidatedLaunch) -> Result<(), merlin::error::AppError> {
        self.terminals.borrow_mut().push(record(launch));
        Ok(())
    }
}

fn record(launch: &ValidatedLaunch) -> RecordedLaunch {
    RecordedLaunch {
        executable: launch.executable().to_path_buf(),
        working_directory: launch.working_directory().to_path_buf(),
        arguments: launch.arguments().to_vec(),
    }
}

fn open_database(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open database")
}

fn create_project(database: &AppDatabase, name: &str) -> String {
    ProjectService::new(database)
        .create_project(name, "Launch action proof")
        .expect("create project")
        .id
}

fn connect_repository(database: &AppDatabase, project_id: &str, repository: &Path) {
    ProjectService::new(database)
        .connect_repository(
            project_id,
            repository.to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");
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

fn event_count(database: &AppDatabase, project_id: &str) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .query_row(
            "SELECT count(*) FROM project_activity_events WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .expect("count activity")
}

fn synthetic_executable(directory: &Path) -> PathBuf {
    let executable = directory.join("tool.exe");
    fs::write(&executable, b"fixture, never executed").expect("synthetic executable");
    executable
}

fn action_input(kind: &str) -> LaunchActionInput {
    LaunchActionInput {
        name: "Tool".to_owned(),
        action_kind: kind.to_owned(),
        executable_path: None,
        arguments: Vec::new(),
        working_directory: None,
        url: None,
        folder_path: None,
    }
}

fn application_input(executable: &Path) -> LaunchActionInput {
    let mut input = action_input("application");
    input.executable_path = Some(executable.to_string_lossy().into_owned());
    input
}

#[test]
fn v16_database_upgrades_to_v17_and_reopens_idempotently() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V16 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(16))
            .run(&mut connection)
            .expect("apply migrations through V16");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, 'Preserved project', '', 'active', ?2, ?2)",
                params![PROJECT_ID, "2026-12-01T00:00:00Z"],
            )
            .expect("insert project");
    }

    {
        let database = open_database(directory.path());
        assert!(list_launch_actions(&database, PROJECT_ID)
            .expect("list launch actions")
            .is_empty());
    }

    {
        let database = open_database(directory.path());
        assert_eq!(migration_count(&database), 27, "history must not duplicate");
    }

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let table: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'table' AND name = 'launch_actions'",
            [],
            |row| row.get(0),
        )
        .expect("launch actions table existence");
    assert_eq!(table, 1);
    let index: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'index' AND name = 'launch_actions_owner_order_idx'",
            [],
            |row| row.get(0),
        )
        .expect("launch actions index existence");
    assert_eq!(index, 1);
    let project_name: String = connection
        .query_row(
            "SELECT name FROM projects WHERE id = ?1",
            params![PROJECT_ID],
            |row| row.get(0),
        )
        .expect("read preserved project");
    assert_eq!(project_name, "Preserved project");
}

#[test]
fn launch_action_crud_round_trips_every_kind() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "CRUD project");
    let executable = synthetic_executable(directory.path());
    let working = directory.path().join("work");
    fs::create_dir(&working).expect("working directory");
    let folder = directory.path().join("shared folder");
    fs::create_dir(&folder).expect("folder");

    let mut application = application_input(&executable);
    application.name = "PDF tool".to_owned();
    application.arguments = vec![
        LaunchArgument::Literal {
            value: "--mode=direct".to_owned(),
        },
        LaunchArgument::RepositoryPath,
    ];
    application.working_directory = Some(working.to_string_lossy().into_owned());
    let created = create_launch_action(&database, &project_id, &application).expect("create app");
    assert_eq!(created.action_kind, LaunchActionKind::Application);
    assert_eq!(created.arguments.len(), 2);
    assert_eq!(
        created.executable_path.as_deref(),
        executable
            .canonicalize()
            .expect("canonical executable")
            .to_str()
    );

    let mut terminal = application_input(&executable);
    terminal.name = "Shell-free terminal".to_owned();
    terminal.action_kind = "terminal".to_owned();
    let terminal =
        create_launch_action(&database, &project_id, &terminal).expect("create terminal");
    assert_eq!(terminal.action_kind, LaunchActionKind::Terminal);

    let mut url = action_input("url");
    url.name = "Docs".to_owned();
    url.url = Some("https://example.com/a?b=1".to_owned());
    let url = create_launch_action(&database, &project_id, &url).expect("create URL");
    assert_eq!(url.action_kind, LaunchActionKind::Url);
    assert_eq!(url.arguments, Vec::new());

    let mut folder_action = action_input("folder");
    folder_action.name = "Share".to_owned();
    folder_action.folder_path = Some(folder.to_string_lossy().into_owned());
    let folder_action =
        create_launch_action(&database, &project_id, &folder_action).expect("create folder");
    assert_eq!(folder_action.action_kind, LaunchActionKind::Folder);

    let listed = list_launch_actions(&database, &project_id).expect("list");
    assert_eq!(
        listed
            .iter()
            .map(|action| action.name.as_str())
            .collect::<Vec<_>>(),
        ["Docs", "PDF tool", "Share", "Shell-free terminal"]
    );

    let mut renamed = application.clone();
    renamed.name = "PDF tool renamed".to_owned();
    renamed.arguments = vec![LaunchArgument::Literal {
        value: "literal token".to_owned(),
    }];
    let updated =
        update_launch_action(&database, &created.id, &renamed).expect("update launch action");
    assert_eq!(updated.name, "PDF tool renamed");
    assert_eq!(updated.arguments, renamed.arguments);
    assert_eq!(updated.created_at, created.created_at);

    delete_launch_action(&database, &url.id).expect("delete URL action");
    assert_eq!(
        list_launch_actions(&database, &project_id)
            .expect("list after delete")
            .len(),
        3
    );
    assert_eq!(
        delete_launch_action(&database, &url.id)
            .expect_err("delete missing action")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(event_count(&database, &project_id), 0);
}

#[test]
fn command_validation_rejects_unsafe_configuration_without_echoing_values() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Validation project");
    let executable = synthetic_executable(directory.path());

    let mut secret = application_input(&executable);
    secret.arguments = vec![LaunchArgument::Literal {
        value: SECRET_MARKER.to_owned(),
    }];
    let error = create_launch_action(&database, &project_id, &secret)
        .expect_err("secret argument rejected");
    assert_eq!(error.code, AppErrorCode::InvalidLaunch);
    assert!(!error.message.contains("sk-proj"));
    assert!(!error.message.contains(SECRET_MARKER));

    let denied = directory.path().join("cmd.exe");
    fs::write(&denied, b"fixture").expect("denied host fixture");
    let mut denied_input = application_input(&denied);
    denied_input.name = "Denied".to_owned();
    assert_eq!(
        create_launch_action(&database, &project_id, &denied_input)
            .expect_err("denied host rejected")
            .code,
        AppErrorCode::InvalidLaunch
    );

    let mut non_exe = application_input(&directory.path().join("tool.txt"));
    fs::write(directory.path().join("tool.txt"), b"fixture").expect("text fixture");
    non_exe.name = "Text".to_owned();
    assert_eq!(
        create_launch_action(&database, &project_id, &non_exe)
            .expect_err("non-exe rejected")
            .code,
        AppErrorCode::InvalidLaunch
    );

    let mut invalid_url = action_input("url");
    invalid_url.url = Some("http://example.com".to_owned());
    assert_eq!(
        create_launch_action(&database, &project_id, &invalid_url)
            .expect_err("non-HTTPS URL rejected")
            .code,
        AppErrorCode::InvalidUrl
    );

    let mut mixed = application_input(&executable);
    mixed.name = "Mixed".to_owned();
    mixed.url = Some("https://example.com".to_owned());
    assert_eq!(
        create_launch_action(&database, &project_id, &mixed)
            .expect_err("mixed fields rejected")
            .code,
        AppErrorCode::InvalidLaunch
    );

    assert_eq!(
        list_launch_actions(&database, &project_id)
            .expect("list remains valid")
            .len(),
        0
    );
}

#[test]
fn launch_action_table_enforces_per_kind_field_exclusivity() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Constraint project");
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");

    let insert = |kind: &str,
                  executable: Option<&str>,
                  arguments: &str,
                  working: Option<&str>,
                  url: Option<&str>,
                  folder: Option<&str>|
     -> rusqlite::Result<usize> {
        connection.execute(
            "INSERT INTO launch_actions (\
                id, owner_type, owner_id, name, action_kind, executable_path, arguments_json, \
                working_directory, url, folder_path, enabled, created_at, updated_at\
             ) VALUES (?1, 'project', ?2, 'Fixture', ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?9)",
            params![
                format!("{:?}", (kind, executable, arguments, working, url, folder)),
                project_id,
                kind,
                executable,
                arguments,
                working,
                url,
                folder,
                "2026-12-01T00:00:00Z"
            ],
        )
    };

    assert!(insert("url", None, "[]", None, Some("https://example.com"), None).is_ok());
    assert!(insert(
        "url",
        Some("C:/tool.exe"),
        "[]",
        None,
        Some("https://example.com"),
        None
    )
    .is_err());
    assert!(insert(
        "url",
        None,
        "[\"x\"]",
        None,
        Some("https://example.com"),
        None
    )
    .is_err());
    assert!(insert("folder", None, "[]", None, None, Some("C:/folder")).is_ok());
    assert!(insert(
        "folder",
        None,
        "[]",
        None,
        Some("https://example.com"),
        Some("C:/folder")
    )
    .is_err());
    assert!(insert("application", Some("C:/tool.exe"), "[]", None, None, None).is_ok());
    assert!(insert("application", None, "[]", None, None, None).is_err());
    assert!(insert("application", Some("C:/tool.exe"), "{}", None, None, None).is_err());
    assert!(insert(
        "terminal",
        Some("C:/tool.exe"),
        "[]",
        Some("C:/work"),
        None,
        None
    )
    .is_ok());
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM launch_actions"),
        4
    );
}

#[test]
fn archived_projects_list_but_reject_launch_action_mutation() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Archive project");
    let mut url = action_input("url");
    url.url = Some("https://example.com/project".to_owned());
    let action = create_launch_action(&database, &project_id, &url).expect("create URL");

    ProjectService::new(&database)
        .archive_project(&project_id, Some("Paused"))
        .expect("archive project");

    assert_eq!(
        list_launch_actions(&database, &project_id)
            .expect("archived project lists")
            .len(),
        1
    );
    assert_eq!(
        create_launch_action(&database, &project_id, &url)
            .expect_err("archived create")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        update_launch_action(&database, &action.id, &url)
            .expect_err("archived update")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        delete_launch_action(&database, &action.id)
            .expect_err("archived delete")
            .code,
        AppErrorCode::InvalidLaunch
    );
    let backend = FakeBackend::default();
    assert_eq!(
        LaunchActionService::new(&database)
            .execute_with(&action.id, &backend, &backend)
            .expect_err("archived execute")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        open_chatgpt_project_url(&database, &project_id)
            .expect_err("archived ChatGPT open")
            .code,
        AppErrorCode::InvalidProject
    );

    ProjectService::new(&database)
        .restore_project(&project_id)
        .expect("restore project");
    update_launch_action(&database, &action.id, &url).expect("update after restore");
    delete_launch_action(&database, &action.id).expect("delete after restore");
}

#[test]
fn repository_path_tokens_resolve_with_a_space_in_the_repository_path() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Repository project");
    let repository = tempfile::Builder::new()
        .prefix("merlin repo ")
        .tempdir()
        .expect("repository with a space");
    assert!(repository.path().to_string_lossy().contains(' '));
    connect_repository(&database, &project_id, repository.path());
    let executable = synthetic_executable(directory.path());

    let mut application = application_input(&executable);
    application.arguments = vec![
        LaunchArgument::Literal {
            value: "repository_path".to_owned(),
        },
        LaunchArgument::RepositoryPath,
        LaunchArgument::Literal {
            value: "--flag".to_owned(),
        },
    ];
    let application =
        create_launch_action(&database, &project_id, &application).expect("create application");

    let mut terminal = application_input(&executable);
    terminal.name = "Terminal".to_owned();
    terminal.action_kind = "terminal".to_owned();
    terminal.arguments = vec![LaunchArgument::RepositoryPath];
    let terminal =
        create_launch_action(&database, &project_id, &terminal).expect("create terminal");

    let backend = FakeBackend::default();
    let service = LaunchActionService::new(&database);
    let result = service
        .execute_with(&application.id, &backend, &backend)
        .expect("execute application");
    assert_eq!(result.action_kind, LaunchActionKind::Application);

    let canonical_repository = repository
        .path()
        .canonicalize()
        .expect("canonical repository");
    let applications = backend.applications.borrow();
    assert_eq!(applications.len(), 1);
    assert_eq!(
        applications[0].arguments,
        vec![
            "repository_path".to_owned(),
            canonical_repository.to_string_lossy().into_owned(),
            "--flag".to_owned(),
        ],
        "literal tokens stay literal and the explicit token resolves once"
    );
    assert_eq!(
        applications[0].working_directory,
        executable
            .canonicalize()
            .expect("canonical executable")
            .parent()
            .expect("executable parent")
    );

    service
        .execute_with(&terminal.id, &backend, &backend)
        .expect("execute terminal");
    assert_eq!(backend.terminals.borrow().len(), 1);
    assert!(backend.applications.borrow().len() == 1);
    assert_eq!(event_count(&database, &project_id), 0);
}

#[test]
fn url_folder_and_untyped_application_work_without_a_repository() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "No repository project");
    let executable = synthetic_executable(directory.path());
    let folder = directory.path().join("open me");
    fs::create_dir(&folder).expect("folder");
    let backend = FakeBackend::default();
    let service = LaunchActionService::new(&database);

    let mut url = action_input("url");
    url.name = "URL".to_owned();
    url.url = Some("https://example.com/chat".to_owned());
    let url = create_launch_action(&database, &project_id, &url).expect("create URL");
    service
        .execute_with(&url.id, &backend, &backend)
        .expect("open URL without repository");
    assert_eq!(
        backend.urls.borrow().as_slice(),
        ["https://example.com/chat"]
    );

    let mut folder_action = action_input("folder");
    folder_action.name = "Folder".to_owned();
    folder_action.folder_path = Some(folder.to_string_lossy().into_owned());
    let folder_action =
        create_launch_action(&database, &project_id, &folder_action).expect("create folder");
    service
        .execute_with(&folder_action.id, &backend, &backend)
        .expect("open folder without repository");
    assert_eq!(
        backend.folders.borrow().as_slice(),
        [folder.canonicalize().expect("canonical folder")]
    );

    let application = application_input(&executable);
    let application =
        create_launch_action(&database, &project_id, &application).expect("create application");
    service
        .execute_with(&application.id, &backend, &backend)
        .expect("application without repository tokens");
    assert_eq!(backend.applications.borrow().len(), 1);

    let mut repository_action = application_input(&executable);
    repository_action.name = "Repository action".to_owned();
    repository_action.arguments = vec![LaunchArgument::RepositoryPath];
    let repository_action = create_launch_action(&database, &project_id, &repository_action)
        .expect("create repository action");
    assert_eq!(
        service
            .execute_with(&repository_action.id, &backend, &backend)
            .expect_err("repository token without a repository")
            .code,
        AppErrorCode::LaunchUnavailable
    );

    fs::remove_dir(&folder).expect("remove folder");
    assert_eq!(
        service
            .execute_with(&folder_action.id, &backend, &backend)
            .expect_err("missing folder")
            .code,
        AppErrorCode::LaunchUnavailable
    );
    assert_eq!(event_count(&database, &project_id), 0);
}

#[test]
fn chatgpt_project_url_opens_externally_and_archived_projects_are_read_only() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "ChatGPT project");
    let projects = ProjectService::new(&database);
    projects
        .set_chatgpt_project_url(&project_id, Some("https://chatgpt.com/g/merlin"))
        .expect("save URL");
    let backend = FakeBackend::default();

    projects
        .open_chatgpt_url_with_opener(&project_id, &backend)
        .expect("open ChatGPT URL without a repository");
    assert_eq!(
        backend.urls.borrow().as_slice(),
        ["https://chatgpt.com/g/merlin"]
    );

    assert_eq!(
        projects
            .set_chatgpt_project_url(&project_id, Some("http://example.com"))
            .expect_err("non-HTTPS URL")
            .code,
        AppErrorCode::InvalidUrl
    );
    assert_eq!(event_count(&database, &project_id), 0);

    projects
        .archive_project(&project_id, None)
        .expect("archive project");
    assert_eq!(
        projects
            .set_chatgpt_project_url(&project_id, Some("https://example.com/other"))
            .expect_err("archived URL mutation")
            .code,
        AppErrorCode::InvalidProject
    );
    assert_eq!(
        projects
            .open_chatgpt_url_with_opener(&project_id, &backend)
            .expect_err("archived ChatGPT open")
            .code,
        AppErrorCode::InvalidProject
    );
    assert_eq!(
        open_chatgpt_project_url(&database, &project_id)
            .expect_err("command rejects archived project")
            .code,
        AppErrorCode::InvalidProject
    );

    projects.restore_project(&project_id).expect("restore");
    projects
        .set_chatgpt_project_url(&project_id, None)
        .expect("clear URL");
    assert_eq!(
        projects
            .open_chatgpt_url_with_opener(&project_id, &backend)
            .expect_err("missing URL")
            .code,
        AppErrorCode::InvalidProject
    );
}

#[test]
fn launch_failures_are_content_free_and_missing_configuration_is_honest() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Failure project");
    let executable = synthetic_executable(directory.path());
    let backend = FakeBackend::default();
    let service = LaunchActionService::new(&database);

    let mut application = application_input(&executable);
    application.arguments = vec![LaunchArgument::RepositoryPath];
    let application =
        create_launch_action(&database, &project_id, &application).expect("create application");
    let error = service
        .execute_with(&application.id, &backend, &backend)
        .expect_err("missing repository");
    assert_eq!(error.code, AppErrorCode::LaunchUnavailable);
    assert!(!error.message.contains(&project_id));
    assert!(!error.message.contains("C:"));

    let mut missing = application_input(&executable);
    missing.name = "Missing".to_owned();
    let missing = create_launch_action(&database, &project_id, &missing).expect("create");
    fs::remove_file(&executable).expect("remove executable");
    let error = service
        .execute_with(&missing.id, &backend, &backend)
        .expect_err("missing executable");
    assert_eq!(error.code, AppErrorCode::LaunchUnavailable);
    assert!(!error.message.contains("tool.exe"));
    assert!(!error.message.contains("C:"));

    let mut invalid_action = action_input("url");
    invalid_action.name = "Invalid URL".to_owned();
    invalid_action.url = Some("https://example.com".to_owned());
    let invalid_action =
        create_launch_action(&database, &project_id, &invalid_action).expect("create URL");
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute(
            "UPDATE launch_actions SET url = 'http://unsafe.example' WHERE id = ?1",
            params![invalid_action.id],
        )
        .expect("tamper stored URL");
    let error = service
        .execute_with(&invalid_action.id, &backend, &backend)
        .expect_err("tampered URL");
    assert_eq!(error.code, AppErrorCode::InvalidLaunch);
    assert!(!error.message.contains("unsafe.example"));
    assert_eq!(event_count(&database, &project_id), 0);
}
