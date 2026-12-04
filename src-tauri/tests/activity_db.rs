use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard};

use merlin::commands::activity::{list_activity, refresh_activity};
use merlin::commands::docs::{create_document, open_document, save_document};
use merlin::commands::milestones::{create_milestone, set_milestone_status};
use merlin::commands::todos::{create_todo, set_todo_status};
use merlin::db::AppDatabase;
use merlin::services::activity::{
    ActivityEventType, ActivityGitStatus, ActivitySource, MAX_ACTIVITY_SUMMARY_LENGTH,
};
use merlin::services::projects::ProjectService;
use refinery::Target;
use rusqlite::{params, Connection};
use serde_json::Value;

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const PROJECT_ID: &str = "11111111-1111-4111-8111-111111111111";
const OTHER_PROJECT_ID: &str = "22222222-2222-4222-8222-222222222222";
const SECRET_MARKER: &str = "MERLIN_ACTIVITY_SECRET_9f4c2b7e";
const REPOSITORY_MARKER: &str = "REPOSITORY_FILE_CONTENT_c13a90";
const BODY_MARKER: &str = "COMMIT_BODY_c13a90";
const AUTHOR_EMAIL: &str = "merlin@example.invalid";
const HASH_A: &str = "0123456789abcdef0123456789abcdef01234567";
const HASH_B: &str = "89abcdef0123456789abcdef0123456789abcdef";

static GIT_LOCK: Mutex<()> = Mutex::new(());

fn git_lock() -> MutexGuard<'static, ()> {
    GIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn open_database(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open database")
}

fn create_project(database: &AppDatabase, name: &str) -> String {
    ProjectService::new(database)
        .create_project(name, "Activity proof")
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
        .expect("count events")
}

fn all_event_text(database: &AppDatabase) -> String {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    let mut statement = connection
        .prepare("SELECT summary, metadata_json FROM project_activity_events")
        .expect("prepare event text");
    let rows = statement
        .query_map([], |row| {
            Ok(format!(
                "{}\n{}",
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?
            ))
        })
        .expect("query event text");
    rows.map(|row| row.expect("event text"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[allow(clippy::too_many_arguments)]
fn insert_event_row(
    connection: &Connection,
    id: &str,
    project_id: &str,
    source: &str,
    event_type: &str,
    summary: &str,
    occurred_at: &str,
    external_id: Option<&str>,
    metadata_json: &str,
) -> rusqlite::Result<usize> {
    connection.execute(
        "INSERT INTO project_activity_events (\
            id, project_id, source, event_type, summary, occurred_at, external_id, \
            metadata_json, created_at\
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?6)",
        params![
            id,
            project_id,
            source,
            event_type,
            summary,
            occurred_at,
            external_id,
            metadata_json
        ],
    )
}

#[allow(clippy::too_many_arguments)]
fn insert_duplicate_ignored(
    connection: &Connection,
    id: &str,
    project_id: &str,
    source: &str,
    event_type: &str,
    summary: &str,
    occurred_at: &str,
    external_id: Option<&str>,
    metadata_json: &str,
) -> rusqlite::Result<usize> {
    connection.execute(
        "INSERT OR IGNORE INTO project_activity_events (\
            id, project_id, source, event_type, summary, occurred_at, external_id, \
            metadata_json, created_at\
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?6)",
        params![
            id,
            project_id,
            source,
            event_type,
            summary,
            occurred_at,
            external_id,
            metadata_json
        ],
    )
}

fn run_git(repository: &Path, arguments: &[&str]) -> Option<Output> {
    Command::new("git")
        .args(arguments)
        .current_dir(repository)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()
}

fn git_succeeds(repository: &Path, arguments: &[&str]) -> bool {
    run_git(repository, arguments).is_some_and(|output| output.status.success())
}

fn initialize_repository(repository: &Path) -> bool {
    if !git_succeeds(repository, &["init"]) {
        return false;
    }
    if !git_succeeds(repository, &["checkout", "-b", "main"]) {
        return false;
    }
    true
}

fn commit(repository: &Path, message: &str, date: &str) -> bool {
    Command::new("git")
        .arg("-c")
        .arg("user.name=Merlin Test")
        .arg("-c")
        .arg(format!("user.email={AUTHOR_EMAIL}"))
        .arg("commit")
        .arg("--allow-empty")
        .arg("-m")
        .arg(message)
        .current_dir(repository)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn commit_with_body(repository: &Path, message: &str, body: &str, date: &str) -> bool {
    Command::new("git")
        .arg("-c")
        .arg("user.name=Merlin Test")
        .arg("-c")
        .arg(format!("user.email={AUTHOR_EMAIL}"))
        .arg("commit")
        .arg("--allow-empty")
        .arg("-m")
        .arg(message)
        .arg("-m")
        .arg(body)
        .current_dir(repository)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn repository_with_commits(repository: &Path) -> bool {
    fs::create_dir_all(repository).expect("create repository directory");
    if !initialize_repository(repository) {
        return false;
    }
    fs::write(repository.join("private-notes.md"), REPOSITORY_MARKER).expect("write fixture");
    if !git_succeeds(repository, &["add", "."]) {
        return false;
    }
    commit(repository, "initial commit", "2026-01-01T00:00:00Z")
        && commit_with_body(
            repository,
            "fix: $(echo hacked > injected.txt) & echo hi | cat",
            BODY_MARKER,
            "2026-02-01T00:00:00Z",
        )
        && commit(repository, &"long ".repeat(80), "2026-03-01T00:00:00Z")
}

fn snapshot_path() -> Option<OsString> {
    std::env::var_os("PATH")
}

struct PathGuard {
    previous: Option<OsString>,
    _empty: tempfile::TempDir,
}

impl PathGuard {
    fn without_git() -> Self {
        let previous = snapshot_path();
        let empty = tempfile::tempdir().expect("empty PATH directory");
        std::env::set_var("PATH", empty.path());
        Self {
            previous,
            _empty: empty,
        }
    }
}

impl Drop for PathGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => std::env::set_var("PATH", value),
            None => std::env::remove_var("PATH"),
        }
    }
}

#[test]
fn v15_database_upgrades_to_v16_and_reopens_idempotently() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V15 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(15))
            .run(&mut connection)
            .expect("apply migrations through V15");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, 'Preserved project', '', 'active', ?2, ?2)",
                params![PROJECT_ID, "2026-11-28T00:00:00Z"],
            )
            .expect("insert project");
    }

    {
        let database = open_database(directory.path());
        assert!(list_activity(&database, PROJECT_ID)
            .expect("list preserved project activity")
            .is_empty());
        let no_repository =
            refresh_activity(&database, PROJECT_ID).expect("refresh without a repository");
        assert_eq!(no_repository.git_status, ActivityGitStatus::NoRepository);
        assert_eq!(no_repository.imported_count, 0);
        assert_eq!(no_repository.first_commit_at, None);
    }

    {
        let database = open_database(directory.path());
        assert_eq!(migration_count(&database), 24, "history must not duplicate");
    }

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let table: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'table' AND name = 'project_activity_events'",
            [],
            |row| row.get(0),
        )
        .expect("activity table existence");
    assert_eq!(table, 1);
    let unique_index: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'index' AND name = 'project_activity_events_external_id_idx'",
            [],
            |row| row.get(0),
        )
        .expect("external identity index existence");
    assert_eq!(unique_index, 1);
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
fn activity_lists_newest_first_with_a_stable_tie_break_across_reopen() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Ordering project");
    {
        let connection = Connection::open(database.file_path()).expect("activity connection");
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .expect("enable foreign keys");
        for (id, occurred_at, created_at) in [
            (
                "00000000-0000-4000-8000-000000000001",
                "2026-11-30T10:00:00Z",
                "2026-11-30T10:00:00Z",
            ),
            (
                "00000000-0000-4000-8000-000000000003",
                "2026-11-30T10:00:00Z",
                "2026-11-30T10:00:00Z",
            ),
            (
                "00000000-0000-4000-8000-000000000002",
                "2026-11-30T10:00:00Z",
                "2026-11-30T10:00:00Z",
            ),
            (
                "00000000-0000-4000-8000-000000000004",
                "2026-11-30T11:00:00Z",
                "2026-11-30T11:00:00Z",
            ),
        ] {
            insert_event_row(
                &connection,
                id,
                &project_id,
                "merlin",
                "document_changed",
                "Document saved: docs/guide.md",
                occurred_at,
                None,
                "{}",
            )
            .expect("insert event");
            connection
                .execute(
                    "UPDATE project_activity_events SET created_at = ?2 WHERE id = ?1",
                    params![id, created_at],
                )
                .expect("set created_at");
        }
    }

    let expected = vec![
        "00000000-0000-4000-8000-000000000004",
        "00000000-0000-4000-8000-000000000003",
        "00000000-0000-4000-8000-000000000002",
        "00000000-0000-4000-8000-000000000001",
    ];
    let first = list_activity(&database, &project_id).expect("first list");
    assert_eq!(
        first
            .iter()
            .map(|event| event.id.as_str())
            .collect::<Vec<_>>(),
        expected
    );
    let second = list_activity(&database, &project_id).expect("second list");
    assert_eq!(
        second
            .iter()
            .map(|event| event.id.as_str())
            .collect::<Vec<_>>(),
        expected,
        "repeated list calls preserve next/previous ordering"
    );

    {
        let connection = Connection::open(database.file_path()).expect("activity connection");
        insert_event_row(
            &connection,
            "00000000-0000-4000-8000-000000000000",
            &project_id,
            "merlin",
            "todo_completed",
            "Completed todo: Tie",
            "2026-11-30T10:00:00Z",
            None,
            "{}",
        )
        .expect("insert tie event");
    }
    assert_eq!(
        list_activity(&database, &project_id)
            .expect("list after tie insert")
            .iter()
            .map(|event| event.id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "00000000-0000-4000-8000-000000000004",
            "00000000-0000-4000-8000-000000000003",
            "00000000-0000-4000-8000-000000000002",
            "00000000-0000-4000-8000-000000000001",
            "00000000-0000-4000-8000-000000000000",
        ]
    );

    drop(database);
    let reopened = open_database(directory.path());
    assert_eq!(
        list_activity(&reopened, &project_id)
            .expect("list after reopen")
            .iter()
            .map(|event| event.id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "00000000-0000-4000-8000-000000000004",
            "00000000-0000-4000-8000-000000000003",
            "00000000-0000-4000-8000-000000000002",
            "00000000-0000-4000-8000-000000000001",
            "00000000-0000-4000-8000-000000000000",
        ]
    );
}

#[test]
fn git_refresh_imports_bounded_commits_dedupes_and_stores_no_repository_content() {
    let _lock = git_lock();
    let directory = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    if !repository_with_commits(repository.path()) {
        eprintln!("Git activity fixture skipped because git is unavailable");
        return;
    }
    if !git_succeeds(
        repository.path(),
        &[
            "remote",
            "add",
            "origin",
            "https://127.0.0.1:9/never-contacted.git",
        ],
    ) {
        eprintln!("Git activity fixture skipped because remote setup failed");
        return;
    }
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Git project");
    connect_repository(&database, &project_id, repository.path());

    let first = refresh_activity(&database, &project_id).expect("first import");
    assert_eq!(first.git_status, ActivityGitStatus::Available);
    assert_eq!(first.imported_count, 3);
    let first_commit_at = first.first_commit_at.expect("first commit date");
    assert!(
        first_commit_at.starts_with("2026-01-01"),
        "first commit date came from Git: {first_commit_at}"
    );

    let events = list_activity(&database, &project_id).expect("list imported commits");
    assert_eq!(events.len(), 3);
    for event in &events {
        assert_eq!(event.source, ActivitySource::Git);
        assert_eq!(event.event_type, ActivityEventType::GitCommit);
        assert!(event
            .external_id
            .as_deref()
            .is_some_and(|id| id.len() == 40));
        assert!(event.summary.chars().count() <= MAX_ACTIVITY_SUMMARY_LENGTH);
        assert!(event
            .metadata
            .as_object()
            .is_some_and(|value| value.is_empty()));
    }
    assert!(events.iter().any(|event| event
        .summary
        .contains("$(echo hacked > injected.txt) & echo hi | cat")));
    assert!(!repository.path().join("injected.txt").exists());
    assert!(events
        .iter()
        .all(|event| event.summary.chars().count() <= 200));

    let repeated = refresh_activity(&database, &project_id).expect("repeat import");
    assert_eq!(repeated.git_status, ActivityGitStatus::Available);
    assert_eq!(
        repeated.imported_count, 0,
        "commit identity dedupes imports"
    );
    assert_eq!(
        list_activity(&database, &project_id).expect("list").len(),
        3
    );

    assert!(commit(
        repository.path(),
        "follow-up",
        "2026-04-01T00:00:00Z"
    ));
    let incremental = refresh_activity(&database, &project_id).expect("incremental import");
    assert_eq!(incremental.imported_count, 1);
    assert_eq!(
        list_activity(&database, &project_id).expect("list").len(),
        4
    );

    let text = all_event_text(&database);
    assert!(!text.contains(REPOSITORY_MARKER));
    assert!(!text.contains("private-notes.md"));
    assert!(!text.contains(BODY_MARKER));
    assert!(!text.contains(AUTHOR_EMAIL));
    assert!(!text.contains("Merlin Test"));
}

#[test]
fn no_repository_and_unavailable_repository_are_honest_and_preserve_events() {
    let _lock = git_lock();
    let directory = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    if !repository_with_commits(repository.path()) {
        eprintln!("Git activity fixture skipped because git is unavailable");
        return;
    }
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Unavailable project");

    let no_repository = refresh_activity(&database, &project_id).expect("no repository refresh");
    assert_eq!(no_repository.git_status, ActivityGitStatus::NoRepository);
    assert_eq!(no_repository.imported_count, 0);
    assert_eq!(no_repository.first_commit_at, None);
    assert!(list_activity(&database, &project_id)
        .expect("list")
        .is_empty());

    connect_repository(&database, &project_id, repository.path());
    assert_eq!(
        refresh_activity(&database, &project_id)
            .expect("import")
            .imported_count,
        3
    );
    fs::remove_dir_all(repository.path()).expect("remove temporary repository");

    let unavailable = refresh_activity(&database, &project_id).expect("unavailable refresh");
    assert_eq!(unavailable.git_status, ActivityGitStatus::Unavailable);
    assert_eq!(unavailable.imported_count, 0);
    assert_eq!(unavailable.first_commit_at, None);
    assert_eq!(
        list_activity(&database, &project_id)
            .expect("prior events remain")
            .len(),
        3
    );
}

#[test]
fn missing_git_executable_returns_unavailable_without_deleting_events() {
    let _lock = git_lock();
    let directory = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    if !repository_with_commits(repository.path()) {
        eprintln!("Git activity fixture skipped because git is unavailable");
        return;
    }
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Missing Git project");
    connect_repository(&database, &project_id, repository.path());
    assert_eq!(
        refresh_activity(&database, &project_id)
            .expect("import")
            .imported_count,
        3
    );

    let unavailable = {
        let _path = PathGuard::without_git();
        refresh_activity(&database, &project_id).expect("refresh with no Git executable")
    };
    assert_eq!(unavailable.git_status, ActivityGitStatus::Unavailable);
    assert_eq!(unavailable.imported_count, 0);
    assert_eq!(unavailable.first_commit_at, None);
    assert_eq!(
        list_activity(&database, &project_id)
            .expect("prior events remain")
            .len(),
        3
    );
}

#[test]
fn shallow_history_does_not_claim_a_true_first_commit() {
    let _lock = git_lock();
    let source = tempfile::tempdir().expect("temporary source repository");
    if !repository_with_commits(source.path()) {
        eprintln!("Git activity fixture skipped because git is unavailable");
        return;
    }
    let parent = tempfile::tempdir().expect("temporary clone parent");
    let clone = parent.path().join("shallow");
    let url = format!(
        "file:///{}",
        source.path().to_string_lossy().replace('\\', "/")
    );
    let cloned = Command::new("git")
        .args(["clone", "--depth", "1", &url])
        .arg(&clone)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !cloned {
        eprintln!("shallow Git activity fixture skipped because clone failed");
        return;
    }
    assert!(git_succeeds(
        &clone,
        &["rev-parse", "--is-shallow-repository"]
    ));
    assert_eq!(
        String::from_utf8_lossy(
            &run_git(&clone, &["rev-parse", "--is-shallow-repository"])
                .expect("read shallow state")
                .stdout
        )
        .trim(),
        "true"
    );

    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Shallow project");
    connect_repository(&database, &project_id, &clone);
    let result = refresh_activity(&database, &project_id).expect("shallow refresh");
    assert_eq!(result.git_status, ActivityGitStatus::Available);
    assert_eq!(result.imported_count, 1);
    assert_eq!(
        result.first_commit_at, None,
        "shallow history cannot establish the true first commit"
    );
}

#[test]
fn project_creation_open_and_refresh_never_fabricate_merlin_activity() {
    let _lock = git_lock();
    let directory = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    if !repository_with_commits(repository.path()) {
        eprintln!("Git activity fixture skipped because git is unavailable");
        return;
    }
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Quiet project");
    assert_eq!(event_count(&database, &project_id), 0);

    let service = ProjectService::new(&database);
    service.list_projects().expect("list projects");
    service.get_project(&project_id).expect("open project");
    service
        .get_project(&project_id)
        .expect("open project again");
    assert_eq!(
        event_count(&database, &project_id),
        0,
        "opening is not activity"
    );

    connect_repository(&database, &project_id, repository.path());
    assert_eq!(
        event_count(&database, &project_id),
        0,
        "connecting is not activity"
    );
    let result = refresh_activity(&database, &project_id).expect("refresh");
    assert_eq!(result.imported_count, 3);
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM project_activity_events WHERE source = 'merlin'"
        ),
        0,
        "refreshing Git activity is not a Merlin work event"
    );
}

#[test]
fn todo_milestone_document_archive_and_restore_events_are_factual_and_minimal() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Activity hooks project");

    let todo = create_todo(
        &database,
        Some(&project_id),
        "Ship the slice",
        "Scratchpad content must stay out of activity",
        None,
    )
    .expect("create project todo");
    assert_eq!(event_count(&database, &project_id), 0);
    set_todo_status(&database, &todo.id, "done").expect("complete todo");
    set_todo_status(&database, &todo.id, "done").expect("repeat completion");
    let events = list_activity(&database, &project_id).expect("todo activity");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_type, ActivityEventType::TodoCompleted);
    assert_eq!(events[0].summary, "Completed todo: Ship the slice");
    assert_eq!(events[0].metadata["todoId"], Value::String(todo.id.clone()));
    assert_eq!(events[0].external_id, None);

    let standalone = create_todo(&database, None, "Standalone", "", None).expect("standalone todo");
    set_todo_status(&database, &standalone.id, "done").expect("complete standalone");
    assert_eq!(
        event_count(&database, &project_id),
        1,
        "standalone todos have no project activity"
    );

    let milestone = create_milestone(
        &database,
        &project_id,
        "Launch",
        "Milestone description must not enter activity",
        Some("2026-12-15"),
    )
    .expect("create milestone");
    assert_eq!(event_count(&database, &project_id), 1);
    set_milestone_status(&database, &milestone.id, "completed").expect("complete milestone");
    set_milestone_status(&database, &milestone.id, "completed").expect("repeat status");
    let events = list_activity(&database, &project_id).expect("milestone activity");
    assert_eq!(events.len(), 2);
    let milestone_event = events
        .iter()
        .find(|event| event.event_type == ActivityEventType::MilestoneStatusChanged)
        .expect("milestone event");
    assert!(milestone_event.summary.contains("Launch"));
    assert_eq!(
        milestone_event.metadata["from"],
        Value::String("upcoming".to_owned())
    );
    assert_eq!(
        milestone_event.metadata["to"],
        Value::String("completed".to_owned())
    );

    let document = create_document(
        &database,
        &project_id,
        "docs/notes.md",
        &format!("# Notes\n\n{SECRET_MARKER}\n"),
    )
    .expect("create document");
    assert!(!document.content_hash.is_empty());
    let events = list_activity(&database, &project_id).expect("create activity");
    assert_eq!(events.len(), 3);
    let created_event = events
        .iter()
        .find(|event| event.metadata["action"] == Value::String("created".to_owned()))
        .expect("document create event");
    assert_eq!(created_event.event_type, ActivityEventType::DocumentChanged);
    assert_eq!(
        created_event.metadata["path"],
        Value::String("docs/notes.md".to_owned())
    );

    let opened = open_document(&database, &project_id, "docs/notes.md").expect("open document");
    save_document(
        &database,
        &project_id,
        "docs/notes.md",
        "project_store",
        &opened.content_hash,
        &opened.source,
    )
    .expect("save unchanged document");
    assert_eq!(
        event_count(&database, &project_id),
        3,
        "a save with no content change is not activity"
    );
    save_document(
        &database,
        &project_id,
        "docs/notes.md",
        "project_store",
        &opened.content_hash,
        &format!("# Notes\n\n{SECRET_MARKER}\n\nChanged.\n"),
    )
    .expect("save changed document");
    let events = list_activity(&database, &project_id).expect("save activity");
    assert_eq!(events.len(), 4);
    let saved_event = events
        .iter()
        .find(|event| event.metadata["action"] == Value::String("saved".to_owned()))
        .expect("document save event");
    assert_eq!(saved_event.event_type, ActivityEventType::DocumentChanged);

    ProjectService::new(&database)
        .archive_project(&project_id, Some("Paused"))
        .expect("archive project");
    let archived = list_activity(&database, &project_id).expect("archived activity");
    assert!(archived
        .iter()
        .any(|event| event.event_type == ActivityEventType::ProjectArchived));
    assert_eq!(
        refresh_activity(&database, &project_id)
            .expect("archived refresh")
            .git_status,
        ActivityGitStatus::Unavailable,
        "archived projects do not import Git activity"
    );
    let archived_count = archived.len();
    assert_eq!(
        list_activity(&database, &project_id)
            .expect("archived activity remains")
            .len(),
        archived_count
    );

    ProjectService::new(&database)
        .restore_project(&project_id)
        .expect("restore project");
    let restored = list_activity(&database, &project_id).expect("restored activity");
    assert!(restored
        .iter()
        .any(|event| event.event_type == ActivityEventType::ProjectRestored));
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM project_activity_events WHERE source = 'git'"
        ),
        0
    );

    let text = all_event_text(&database);
    assert!(!text.contains(SECRET_MARKER));
    assert!(!text.contains("Scratchpad content"));
    assert!(!text.contains("Milestone description"));
}

#[test]
fn activity_table_enforces_git_identity_merlin_identity_and_deduplication() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let project_id = create_project(&database, "Constraint project");
    let connection = Connection::open(database.file_path()).expect("activity connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");

    assert!(insert_event_row(
        &connection,
        "00000000-0000-4000-8000-000000000001",
        &project_id,
        "git",
        "git_commit",
        "Commit without identity",
        "2026-11-30T10:00:00Z",
        None,
        "{}",
    )
    .is_err());
    assert!(insert_event_row(
        &connection,
        "00000000-0000-4000-8000-000000000002",
        &project_id,
        "merlin",
        "todo_completed",
        "Merlin event with commit identity",
        "2026-11-30T10:00:00Z",
        Some(HASH_A),
        "{}",
    )
    .is_err());
    assert!(insert_event_row(
        &connection,
        "00000000-0000-4000-8000-000000000003",
        &project_id,
        "git",
        "todo_completed",
        "Git event with a Merlin type",
        "2026-11-30T10:00:00Z",
        Some(HASH_A),
        "{}",
    )
    .is_err());
    assert!(insert_event_row(
        &connection,
        "00000000-0000-4000-8000-000000000004",
        &project_id,
        "merlin",
        "todo_completed",
        "   ",
        "2026-11-30T10:00:00Z",
        None,
        "{}",
    )
    .is_err());

    assert_eq!(
        insert_event_row(
            &connection,
            "00000000-0000-4000-8000-000000000005",
            &project_id,
            "git",
            "git_commit",
            "First import",
            "2026-11-30T10:00:00Z",
            Some(HASH_A),
            "{}",
        )
        .expect("insert Git event"),
        1
    );
    assert_eq!(
        insert_duplicate_ignored(
            &connection,
            "00000000-0000-4000-8000-000000000006",
            &project_id,
            "git",
            "git_commit",
            "Duplicate identity",
            "2026-11-30T10:00:00Z",
            Some(HASH_A),
            "{}",
        )
        .expect("deduplicate Git event"),
        0
    );
    assert_eq!(
        insert_event_row(
            &connection,
            "00000000-0000-4000-8000-000000000007",
            &project_id,
            "git",
            "git_commit",
            "Second project commit",
            "2026-11-30T10:00:00Z",
            Some(HASH_B),
            "{}",
        )
        .expect("insert second Git event"),
        1
    );

    let events = list_activity(&database, &project_id).expect("list constrained events");
    assert_eq!(events.len(), 2);
    assert!(events
        .iter()
        .all(|event| event.source == ActivitySource::Git));
    assert_eq!(
        events
            .iter()
            .map(|event| event.external_id.as_deref().unwrap_or_default())
            .collect::<Vec<_>>()
            .len(),
        2
    );
    assert!(events
        .iter()
        .any(|event| event.external_id.as_deref() == Some(HASH_A)));
    assert!(events
        .iter()
        .any(|event| event.external_id.as_deref() == Some(HASH_B)));
    assert_eq!(
        event_count(&database, &project_id),
        2,
        "the same project cannot store the same commit identity twice"
    );
}

#[test]
fn activity_for_missing_or_invalid_projects_is_content_free() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let missing = list_activity(&database, OTHER_PROJECT_ID).expect_err("missing project accepted");
    assert_eq!(missing.code, merlin::error::AppErrorCode::InvalidActivity);
    assert!(!missing.message.contains(OTHER_PROJECT_ID));
    let invalid =
        refresh_activity(&database, "not-a-project").expect_err("invalid project accepted");
    assert_eq!(invalid.code, merlin::error::AppErrorCode::InvalidActivity);
    assert!(!invalid.message.contains("not-a-project"));
}
