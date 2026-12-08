use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use merlin::commands::launch_actions::{
    create_resource_launch_action, list_launch_actions, list_resource_launch_actions,
    set_resource_launch_action_enabled,
};
use merlin::commands::resources::{
    create_resource, create_resource_account, create_resource_allowance, get_resource,
    purge_resource,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::allowances::AllowanceCreateInput;
use merlin::services::launch::{ProcessSpawner, SystemOpener, ValidatedLaunch};
use merlin::services::launch_actions::{
    LaunchActionInput, LaunchActionKind, LaunchActionOwnerType, LaunchActionService, LaunchArgument,
};
use merlin::services::projects::ProjectService;
use merlin::services::resource_accounts::ResourceAccountCreateInput;
use merlin::services::resources::{
    OwnershipStatus, ReadinessState, ResourceCategory, ResourceCreateInput, ResourceListFilters,
    ResourceService,
};
use merlin::services::usage::AllowanceVerifyInput;
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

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

fn count_rows(database: &AppDatabase, sql: &str) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .query_row(sql, [], |row| row.get(0))
        .expect("count rows")
}

fn migration_count(database: &AppDatabase) -> i64 {
    count_rows(database, "SELECT count(*) FROM refinery_schema_history")
}

fn synthetic_executable(directory: &Path) -> PathBuf {
    let executable = directory.join("tool.exe");
    fs::write(&executable, b"fixture, never executed").expect("synthetic executable");
    executable
}

fn resource_input(name: &str, ownership: &str) -> ResourceCreateInput {
    ResourceCreateInput {
        name: name.to_owned(),
        description: String::new(),
        category: "other_developer".to_owned(),
        ownership: ownership.to_owned(),
        product_info: String::new(),
        source_url: None,
    }
}

fn create_owned_resource(database: &AppDatabase, name: &str) -> String {
    create_resource(database, &resource_input(name, "owned"))
        .expect("create owned resource")
        .resource
        .id
}

fn action_input(kind: &str) -> LaunchActionInput {
    LaunchActionInput {
        name: "Action".to_owned(),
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
    input.name = "Application".to_owned();
    input.executable_path = Some(executable.to_string_lossy().into_owned());
    input
}

fn shared_allowance(
    status: &str,
    remaining: Option<&str>,
    expires_at: Option<&str>,
) -> AllowanceCreateInput {
    AllowanceCreateInput {
        name: "Shared quota".to_owned(),
        scope: "resource_shared".to_owned(),
        account_id: None,
        overrides_allowance_id: None,
        initial_amount: Some("100".to_owned()),
        consumed_amount: Some("25".to_owned()),
        remaining_amount: remaining.map(str::to_owned),
        unit: "requests".to_owned(),
        reset_type: "none".to_owned(),
        reset_at: None,
        expires_at: expires_at.map(str::to_owned),
        status: status.to_owned(),
        aggregation_group: None,
        aggregation_basis: None,
        notes: String::new(),
    }
}

fn account_input(status: &str) -> ResourceAccountCreateInput {
    ResourceAccountCreateInput {
        label: "Primary".to_owned(),
        email: None,
        notes: String::new(),
        status: status.to_owned(),
    }
}

fn readiness(database: &AppDatabase, resource_id: &str) -> ReadinessState {
    get_resource(database, resource_id)
        .expect("resource detail")
        .resource
        .readiness
}

fn backdate_resource(database: &AppDatabase, resource_id: &str, archived_at: &str) {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute(
            "UPDATE resources SET archived_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![resource_id, archived_at],
        )
        .expect("backdate archive timestamp");
}

#[test]
fn v26_database_migrates_existing_project_actions_unchanged() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V26 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(26))
            .run(&mut connection)
            .expect("apply migrations through V26");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, 'Preserved project', '', 'active', ?2, ?2)",
                params![
                    "11111111-1111-4111-8111-111111111111",
                    "2026-12-01T00:00:00Z"
                ],
            )
            .expect("insert project");
        connection
            .execute(
                "INSERT INTO launch_actions (\
                    id, project_id, name, action_kind, executable_path, arguments_json, \
                    working_directory, url, folder_path, created_at, updated_at\
                 ) VALUES (?1, ?2, 'Preserved action', 'url', NULL, '[]', NULL, \
                    'https://example.com/preserved', NULL, ?3, ?3)",
                params![
                    "33333333-3333-4333-8333-333333333333",
                    "11111111-1111-4111-8111-111111111111",
                    "2026-12-01T00:00:00Z"
                ],
            )
            .expect("insert preserved project action");
    }

    {
        let database = open_database(directory.path());
        assert_eq!(migration_count(&database), 27, "migration tip is V27");
        let actions = list_launch_actions(&database, "11111111-1111-4111-8111-111111111111")
            .expect("list migrated project actions");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].owner_type, LaunchActionOwnerType::Project);
        assert_eq!(actions[0].owner_id, "11111111-1111-4111-8111-111111111111");
        assert!(actions[0].enabled);
        assert_eq!(actions[0].name, "Preserved action");
        assert_eq!(
            actions[0].url.as_deref(),
            Some("https://example.com/preserved")
        );
        assert_eq!(actions[0].created_at, "2026-12-01T00:00:00Z");
    }

    {
        let database = open_database(directory.path());
        assert_eq!(migration_count(&database), 27, "history must not duplicate");
    }

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let legacy_columns: i64 = connection
        .query_row(
            "SELECT count(*) FROM pragma_table_info('launch_actions') WHERE name = 'project_id'",
            [],
            |row| row.get(0),
        )
        .expect("project_id absence");
    assert_eq!(legacy_columns, 0, "owner columns replace project_id");
    let index: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'index' AND name = 'launch_actions_owner_order_idx'",
            [],
            |row| row.get(0),
        )
        .expect("owner index existence");
    assert_eq!(index, 1);
}

#[test]
fn resource_launch_action_crud_round_trips_every_kind_without_activity() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource_id = create_owned_resource(&database, "Action resource");
    let executable = synthetic_executable(directory.path());
    let folder = directory.path().join("open me");
    fs::create_dir(&folder).expect("folder");
    let working = directory.path().join("work");
    fs::create_dir(&working).expect("working directory");

    let mut application = application_input(&executable);
    application.arguments = vec![
        LaunchArgument::Literal {
            value: "--mode=typed".to_owned(),
        },
        LaunchArgument::Literal {
            value: "literal repository_path token".to_owned(),
        },
    ];
    application.working_directory = Some(working.to_string_lossy().into_owned());
    let created = create_resource_launch_action(&database, &resource_id, &application)
        .expect("create resource application");
    assert_eq!(created.owner_type, LaunchActionOwnerType::Resource);
    assert_eq!(created.owner_id, resource_id);
    assert!(created.enabled);
    assert_eq!(created.action_kind, LaunchActionKind::Application);
    assert_eq!(created.arguments.len(), 2);

    let mut terminal = application_input(&executable);
    terminal.name = "Terminal".to_owned();
    terminal.action_kind = "terminal".to_owned();
    create_resource_launch_action(&database, &resource_id, &terminal).expect("create terminal");

    let mut url = action_input("url");
    url.name = "Docs".to_owned();
    url.url = Some("https://example.com/console".to_owned());
    let url =
        create_resource_launch_action(&database, &resource_id, &url).expect("create URL action");

    let mut folder_action = action_input("folder");
    folder_action.name = "Share".to_owned();
    folder_action.folder_path = Some(folder.to_string_lossy().into_owned());
    create_resource_launch_action(&database, &resource_id, &folder_action)
        .expect("create folder action");

    let listed = list_resource_launch_actions(&database, &resource_id).expect("list resource");
    assert_eq!(
        listed
            .iter()
            .map(|action| action.name.as_str())
            .collect::<Vec<_>>(),
        ["Application", "Docs", "Share", "Terminal"]
    );
    assert!(listed
        .iter()
        .all(|action| action.owner_type == LaunchActionOwnerType::Resource));

    let mut renamed = application.clone();
    renamed.name = "Application renamed".to_owned();
    renamed.arguments = vec![LaunchArgument::Literal {
        value: "plain".to_owned(),
    }];
    let updated =
        merlin::commands::launch_actions::update_launch_action(&database, &created.id, &renamed)
            .expect("update resource action");
    assert_eq!(updated.name, "Application renamed");
    assert_eq!(updated.created_at, created.created_at);

    let disabled =
        set_resource_launch_action_enabled(&database, &created.id, false).expect("disable action");
    assert!(!disabled.enabled);

    merlin::commands::launch_actions::delete_launch_action(&database, &url.id)
        .expect("delete URL action");
    assert_eq!(
        list_resource_launch_actions(&database, &resource_id)
            .expect("list after delete")
            .len(),
        3
    );
    assert_eq!(
        count_rows(&database, "SELECT count(*) FROM project_activity_events"),
        0
    );
    assert_eq!(
        count_rows(&database, "SELECT count(*) FROM usage_records"),
        0
    );
}

#[test]
fn resource_launch_actions_reject_unsafe_configuration_with_content_free_errors() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource_id = create_owned_resource(&database, "Validation resource");
    let executable = synthetic_executable(directory.path());

    let mut token = application_input(&executable);
    token.arguments = vec![LaunchArgument::RepositoryPath];
    let error =
        create_resource_launch_action(&database, &resource_id, &token).expect_err("token denied");
    assert_eq!(error.code, AppErrorCode::InvalidLaunch);
    assert!(!error
        .message
        .contains(executable.to_string_lossy().as_ref()));

    let mut secret_label = application_input(&executable);
    secret_label.name = format!("Tool {SECRET_MARKER}");
    let error = create_resource_launch_action(&database, &resource_id, &secret_label)
        .expect_err("secret label denied");
    assert_eq!(error.code, AppErrorCode::InvalidLaunch);
    assert!(!error.message.contains(SECRET_MARKER));

    let mut secret_argument = application_input(&executable);
    secret_argument.arguments = vec![LaunchArgument::Literal {
        value: SECRET_MARKER.to_owned(),
    }];
    let error = create_resource_launch_action(&database, &resource_id, &secret_argument)
        .expect_err("secret argument denied");
    assert_eq!(error.code, AppErrorCode::InvalidLaunch);
    assert!(!error.message.contains(SECRET_MARKER));

    let mut secret_url = action_input("url");
    secret_url.url = Some(format!("https://example.com/{SECRET_MARKER}"));
    let error = create_resource_launch_action(&database, &resource_id, &secret_url)
        .expect_err("secret URL denied");
    assert_eq!(error.code, AppErrorCode::InvalidLaunch);
    assert!(!error.message.contains(SECRET_MARKER));

    let mut plain_http = action_input("url");
    plain_http.url = Some("http://example.com".to_owned());
    assert_eq!(
        create_resource_launch_action(&database, &resource_id, &plain_http)
            .expect_err("non-HTTPS denied")
            .code,
        AppErrorCode::InvalidUrl
    );

    let denied = directory.path().join("cmd.exe");
    fs::write(&denied, b"fixture").expect("denied host fixture");
    let denied_input = application_input(&denied);
    assert_eq!(
        create_resource_launch_action(&database, &resource_id, &denied_input)
            .expect_err("shell host denied")
            .code,
        AppErrorCode::InvalidLaunch
    );

    let mut non_exe = application_input(&directory.path().join("tool.txt"));
    fs::write(directory.path().join("tool.txt"), b"fixture").expect("text fixture");
    non_exe.name = "Text".to_owned();
    assert_eq!(
        create_resource_launch_action(&database, &resource_id, &non_exe)
            .expect_err("non-exe denied")
            .code,
        AppErrorCode::InvalidLaunch
    );

    assert!(list_resource_launch_actions(&database, &resource_id)
        .expect("list")
        .is_empty());
}

#[test]
fn disabled_and_archived_resource_actions_never_execute() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource_id = create_owned_resource(&database, "Execution guard resource");
    let mut url = action_input("url");
    url.url = Some("https://example.com/guard".to_owned());
    let action = create_resource_launch_action(&database, &resource_id, &url).expect("create URL");
    let backend = FakeBackend::default();
    let service = LaunchActionService::new(&database);

    set_resource_launch_action_enabled(&database, &action.id, false).expect("disable");
    assert_eq!(
        service
            .execute_with(&action.id, &backend, &backend)
            .expect_err("disabled action")
            .code,
        AppErrorCode::LaunchUnavailable
    );
    assert!(backend.urls.borrow().is_empty());

    set_resource_launch_action_enabled(&database, &action.id, true).expect("enable");
    service
        .execute_with(&action.id, &backend, &backend)
        .expect("enabled action");
    assert_eq!(
        backend.urls.borrow().as_slice(),
        ["https://example.com/guard"]
    );

    merlin::commands::resources::archive_resource(&database, &resource_id, None)
        .expect("archive resource");
    assert_eq!(
        service
            .execute_with(&action.id, &backend, &backend)
            .expect_err("archived resource")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        create_resource_launch_action(&database, &resource_id, &url)
            .expect_err("archived create")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        set_resource_launch_action_enabled(&database, &action.id, false)
            .expect_err("archived toggle")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        merlin::commands::launch_actions::delete_launch_action(&database, &action.id)
            .expect_err("archived delete")
            .code,
        AppErrorCode::InvalidLaunch
    );
    assert_eq!(
        list_resource_launch_actions(&database, &resource_id)
            .expect("archived resource lists")
            .len(),
        1
    );
    assert_eq!(
        readiness(&database, &resource_id),
        ReadinessState::Unavailable
    );
}

#[test]
fn launching_a_resource_creates_no_activity_usage_or_balance_change() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource_id = create_owned_resource(&database, "Launch resource");
    let executable = synthetic_executable(directory.path());
    let folder = directory.path().join("folder");
    fs::create_dir(&folder).expect("folder");
    create_resource_allowance(
        &database,
        &resource_id,
        &shared_allowance("expected", Some("75"), None),
    )
    .expect("create allowance");
    let backend = FakeBackend::default();
    let service = LaunchActionService::new(&database);

    let mut application = application_input(&executable);
    application.arguments = vec![
        LaunchArgument::Literal {
            value: "first".to_owned(),
        },
        LaunchArgument::Literal {
            value: "second".to_owned(),
        },
    ];
    let application =
        create_resource_launch_action(&database, &resource_id, &application).expect("create app");

    let mut terminal = application_input(&executable);
    terminal.name = "Terminal".to_owned();
    terminal.action_kind = "terminal".to_owned();
    let terminal =
        create_resource_launch_action(&database, &resource_id, &terminal).expect("create terminal");

    let mut url = action_input("url");
    url.name = "URL".to_owned();
    url.url = Some("https://example.com/launch".to_owned());
    let url = create_resource_launch_action(&database, &resource_id, &url).expect("create URL");

    let mut folder_action = action_input("folder");
    folder_action.name = "Folder".to_owned();
    folder_action.folder_path = Some(folder.to_string_lossy().into_owned());
    let folder_action = create_resource_launch_action(&database, &resource_id, &folder_action)
        .expect("create folder");

    let before = get_resource(&database, &resource_id).expect("detail before launch");
    assert_eq!(before.resource.readiness, ReadinessState::Available);
    let before_allowance = before.shared_allowances[0].clone();

    service
        .execute_with(&application.id, &backend, &backend)
        .expect("execute application");
    service
        .execute_with(&terminal.id, &backend, &backend)
        .expect("execute terminal");
    service
        .execute_with(&url.id, &backend, &backend)
        .expect("execute URL");
    service
        .execute_with(&folder_action.id, &backend, &backend)
        .expect("execute folder");

    assert_eq!(
        backend.applications.borrow()[0].arguments,
        ["first".to_owned(), "second".to_owned()]
    );
    assert_eq!(backend.terminals.borrow().len(), 1);
    assert_eq!(
        backend.urls.borrow().as_slice(),
        ["https://example.com/launch"]
    );
    assert_eq!(
        backend.folders.borrow().as_slice(),
        [folder.canonicalize().expect("canonical folder")]
    );

    let after = get_resource(&database, &resource_id).expect("detail after launch");
    assert_eq!(after.resource.readiness, ReadinessState::Available);
    assert_eq!(after.shared_allowances[0], before_allowance);
    assert!(after.shared_allowances[0].last_verified_at.is_none());
    assert_eq!(after.usage_records.len(), 0);
    assert_eq!(
        count_rows(&database, "SELECT count(*) FROM project_activity_events"),
        0
    );
    assert_eq!(
        count_rows(&database, "SELECT count(*) FROM usage_records"),
        0
    );
    assert_eq!(
        count_rows(
            &database,
            "SELECT count(*) FROM resource_history_events \
             WHERE event_type LIKE '%launch%'"
        ),
        0
    );
}

#[test]
fn readiness_truth_table_uses_enabled_resource_routes_and_capacity() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let service = ResourceService::new(&database);

    // Owned, non-archived, no declared route: Unknown is not Available and not zero.
    let no_route = create_owned_resource(&database, "No route");
    assert_eq!(readiness(&database, &no_route), ReadinessState::Unknown);

    // Enabled route with no allowance requirement: Available.
    let free = create_owned_resource(&database, "Free tool");
    let mut free_action = action_input("url");
    free_action.url = Some("https://example.com/free".to_owned());
    let free_action = create_resource_launch_action(&database, &free, &free_action).expect("route");
    assert_eq!(readiness(&database, &free), ReadinessState::Available);

    // Disabled route: Unavailable until a route is enabled again.
    set_resource_launch_action_enabled(&database, &free_action.id, false).expect("disable");
    assert_eq!(readiness(&database, &free), ReadinessState::Unavailable);
    set_resource_launch_action_enabled(&database, &free_action.id, true).expect("enable");
    assert_eq!(readiness(&database, &free), ReadinessState::Available);

    // Potential and archived ownership are never Available even with a route.
    let potential = create_resource(&database, &resource_input("Potential", "potential"))
        .expect("create potential")
        .resource
        .id;
    let mut potential_action = action_input("url");
    potential_action.url = Some("https://example.com/potential".to_owned());
    create_resource_launch_action(&database, &potential, &potential_action).expect("route");
    assert_eq!(
        readiness(&database, &potential),
        ReadinessState::Unavailable
    );

    let archived = create_owned_resource(&database, "Archived route");
    let mut archived_action = action_input("url");
    archived_action.url = Some("https://example.com/archived".to_owned());
    create_resource_launch_action(&database, &archived, &archived_action).expect("route");
    merlin::commands::resources::archive_resource(&database, &archived, None).expect("archive");
    assert_eq!(readiness(&database, &archived), ReadinessState::Unavailable);

    // Shared Expected capacity is Available; Verified is established only through
    // the explicit verification action and is also Available.
    let expected = create_owned_resource(&database, "Shared expected");
    let mut expected_route = action_input("url");
    expected_route.url = Some("https://example.com/shared-expected".to_owned());
    create_resource_launch_action(&database, &expected, &expected_route).expect("route");
    create_resource_allowance(
        &database,
        &expected,
        &shared_allowance("expected", Some("75"), None),
    )
    .expect("allowance");
    assert_eq!(readiness(&database, &expected), ReadinessState::Available);

    let verified = create_owned_resource(&database, "Shared verified");
    let mut verified_route = action_input("url");
    verified_route.url = Some("https://example.com/shared-verified".to_owned());
    create_resource_launch_action(&database, &verified, &verified_route).expect("route");
    let verified_allowance = create_resource_allowance(
        &database,
        &verified,
        &shared_allowance("expected", Some("75"), None),
    )
    .expect("allowance");
    merlin::commands::resources::verify_resource_allowance(
        &database,
        &verified,
        &verified_allowance.id,
        &AllowanceVerifyInput {
            verified_at: None,
            initial_amount: Some("100".to_owned()),
            consumed_amount: Some("25".to_owned()),
            remaining_amount: Some("75".to_owned()),
        },
    )
    .expect("explicit verification");
    assert_eq!(readiness(&database, &verified), ReadinessState::Available);

    // Shared Unknown and Stale stay Unknown, never Available.
    for (name, status) in [("Shared unknown", "unknown"), ("Shared stale", "stale")] {
        let id = create_owned_resource(&database, name);
        let mut route = action_input("url");
        route.url = Some("https://example.com/uncertain".to_owned());
        create_resource_launch_action(&database, &id, &route).expect("route");
        create_resource_allowance(&database, &id, &shared_allowance(status, Some("75"), None))
            .expect("allowance");
        assert_eq!(
            readiness(&database, &id),
            ReadinessState::Unknown,
            "{status}"
        );
    }

    // Expired shared allowance with no account route: Unavailable.
    let expired = create_owned_resource(&database, "Expired shared");
    let mut expired_route = action_input("url");
    expired_route.url = Some("https://example.com/expired".to_owned());
    create_resource_launch_action(&database, &expired, &expired_route).expect("route");
    create_resource_allowance(
        &database,
        &expired,
        &shared_allowance("expected", Some("75"), Some("2020-01-01T00:00:00Z")),
    )
    .expect("allowance");
    assert_eq!(readiness(&database, &expired), ReadinessState::Unavailable);

    // Active account with Expected capacity is Available; Idle is not.
    let active = create_owned_resource(&database, "Active account");
    let mut active_route = action_input("url");
    active_route.url = Some("https://example.com/active".to_owned());
    create_resource_launch_action(&database, &active, &active_route).expect("route");
    let active_account =
        create_resource_account(&database, &active, &account_input("active")).expect("account");
    let mut account_allowance = shared_allowance("expected", Some("10"), None);
    account_allowance.scope = "account_specific".to_owned();
    account_allowance.account_id = Some(active_account.id.clone());
    create_resource_allowance(&database, &active, &account_allowance).expect("allowance");
    assert_eq!(readiness(&database, &active), ReadinessState::Available);

    let idle = create_owned_resource(&database, "Idle account");
    let mut idle_route = action_input("url");
    idle_route.url = Some("https://example.com/idle".to_owned());
    create_resource_launch_action(&database, &idle, &idle_route).expect("route");
    let idle_account =
        create_resource_account(&database, &idle, &account_input("idle")).expect("account");
    let mut idle_allowance = shared_allowance("expected", Some("10"), None);
    idle_allowance.scope = "account_specific".to_owned();
    idle_allowance.account_id = Some(idle_account.id.clone());
    create_resource_allowance(&database, &idle, &idle_allowance).expect("allowance");
    assert_eq!(readiness(&database, &idle), ReadinessState::Unavailable);

    // An override replaces the shared allowance only for that account. A shared
    // expired allowance plus an Active account with an Expected override is Available.
    let override_resource = create_owned_resource(&database, "Override replaces shared");
    let mut override_route = action_input("url");
    override_route.url = Some("https://example.com/override".to_owned());
    create_resource_launch_action(&database, &override_resource, &override_route).expect("route");
    let shared = create_resource_allowance(
        &database,
        &override_resource,
        &shared_allowance("unknown", None, None),
    )
    .expect("shared allowance");
    let override_account =
        create_resource_account(&database, &override_resource, &account_input("active"))
            .expect("account");
    let mut override_allowance = shared_allowance("expected", Some("10"), None);
    override_allowance.scope = "account_specific".to_owned();
    override_allowance.account_id = Some(override_account.id.clone());
    override_allowance.overrides_allowance_id = Some(shared.id.clone());
    create_resource_allowance(&database, &override_resource, &override_allowance)
        .expect("override allowance");
    assert_eq!(
        readiness(&database, &override_resource),
        ReadinessState::Available,
        "the Active account override replaces the unknown shared allowance"
    );

    // The same truth table drives list filters and list summaries.
    let available = service
        .list(&ResourceListFilters {
            readiness: Some(ReadinessState::Available),
            ..ResourceListFilters::default()
        })
        .expect("available filter");
    assert!(
        available.iter().any(|resource| resource.id == free),
        "enabled free route is listed as Available"
    );
    assert!(
        available
            .iter()
            .all(|resource| resource.ownership == OwnershipStatus::Owned),
        "only owned resources can be Available"
    );
    let unknown = service
        .list(&ResourceListFilters {
            readiness: Some(ReadinessState::Unknown),
            ..ResourceListFilters::default()
        })
        .expect("unknown filter");
    assert!(unknown.iter().any(|resource| resource.id == no_route));
    assert!(unknown
        .iter()
        .all(|resource| resource.readiness == ReadinessState::Unknown));
    let unavailable = service
        .list(&ResourceListFilters {
            readiness: Some(ReadinessState::Unavailable),
            ..ResourceListFilters::default()
        })
        .expect("unavailable filter");
    assert!(
        unavailable.iter().any(|resource| resource.id == expired),
        "expired shared allowance is Unavailable"
    );
    assert!(unavailable
        .iter()
        .all(|resource| resource.category == ResourceCategory::OtherDeveloper));
    let archived_list = service
        .list(&ResourceListFilters {
            ownership: Some(OwnershipStatus::Archived),
            readiness: Some(ReadinessState::Unavailable),
            ..ResourceListFilters::default()
        })
        .expect("archived unavailable filter");
    assert!(
        archived_list.iter().any(|resource| resource.id == archived),
        "archived resource stays Unavailable"
    );
}

#[test]
fn resource_purge_inventory_includes_launch_actions() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource_id = create_owned_resource(&database, "Purge action resource");
    let mut url = action_input("url");
    url.url = Some("https://example.com/purge".to_owned());
    create_resource_launch_action(&database, &resource_id, &url).expect("create action");
    assert_eq!(
        count_rows(&database, "SELECT count(*) FROM launch_actions"),
        1
    );

    merlin::commands::resources::archive_resource(&database, &resource_id, None)
        .expect("archive resource");
    backdate_resource(&database, &resource_id, "2020-01-01T00:00:00Z");
    let result = purge_resource(&database, &resource_id, true).expect("purge resource");
    assert_eq!(result.counts.launch_actions, 1);
    assert_eq!(
        count_rows(&database, "SELECT count(*) FROM launch_actions"),
        0
    );
    assert_eq!(count_rows(&database, "SELECT count(*) FROM resources"), 0);
}

#[test]
fn project_launch_actions_keep_their_phase_three_behavior() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project = ProjectService::new(&database)
        .create_project("Project actions", "")
        .expect("create project");
    let executable = synthetic_executable(directory.path());

    let mut application = application_input(&executable);
    application.arguments = vec![
        LaunchArgument::Literal {
            value: "repository_path".to_owned(),
        },
        LaunchArgument::RepositoryPath,
    ];
    let action = merlin::commands::launch_actions::create_launch_action(
        &database,
        &project.id,
        &application,
    )
    .expect("create project application");
    assert_eq!(action.owner_type, LaunchActionOwnerType::Project);
    assert_eq!(action.owner_id, project.id);
    assert!(action.enabled);
    assert_eq!(action.arguments.len(), 2);
}
