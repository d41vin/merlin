use std::fs;
use std::path::{Path, PathBuf};

use merlin::commands::todos::{
    create_todo, get_todo, link_todo_doc, list_todos, set_todo_status, unlink_todo_doc, update_todo,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::docs::DocsService;
use merlin::services::projects::ProjectService;
use merlin::services::todos::{TodoService, TodoStatus};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

fn project_service(database: &AppDatabase) -> ProjectService<'_> {
    ProjectService::new(database)
}

fn project_with_doc(
    database: &AppDatabase,
    name: &str,
    relative_path: &str,
    bytes: &[u8],
) -> (String, PathBuf) {
    let project = project_service(database)
        .create_project(name, "Todo link proof")
        .expect("create project");
    let path = Path::new(&project.project_store_path)
        .join("docs")
        .join(relative_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create docs folder");
    }
    fs::write(&path, bytes).expect("write document");
    DocsService::new(database)
        .scan_manifest(&project.id)
        .expect("scan manifest");
    (project.id, path)
}

fn row_count(database: &AppDatabase, sql: &str) -> i64 {
    let connection = Connection::open(database.file_path()).expect("open inspection connection");
    connection
        .query_row(sql, [], |row| row.get(0))
        .expect("count rows")
}

#[test]
fn v13_database_upgrades_to_v14_and_reopens_idempotently() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V13 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(13))
            .run(&mut connection)
            .expect("apply migrations through V13");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, ?2, '', 'active', ?3, ?3)",
                params![
                    "11111111-1111-4111-8111-111111111111",
                    "Preserved project",
                    "2026-11-28T00:00:00Z"
                ],
            )
            .expect("insert project");
    }

    {
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V14");
        let todos = list_todos(&database, Some("11111111-1111-4111-8111-111111111111"))
            .expect("list preserved project todos");
        assert!(todos.is_empty());
        let created = create_todo(
            &database,
            Some("11111111-1111-4111-8111-111111111111"),
            "Migrated todo",
            "Scratchpad",
            Some("2026-12-24"),
        )
        .expect("create todo after migration");
        assert_eq!(created.status, TodoStatus::Todo);
        assert_eq!(created.due_at.as_deref(), Some("2026-12-24"));
    }

    {
        let database = AppDatabase::open_in_data_dir(directory.path())
            .expect("reopen applies migrations idempotently");
        assert_eq!(
            database_error_count(&database),
            15,
            "migration history must not duplicate"
        );
    }

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 15);
    let project_name: String = connection
        .query_row(
            "SELECT name FROM projects WHERE id = '11111111-1111-4111-8111-111111111111'",
            [],
            |row| row.get(0),
        )
        .expect("read preserved project");
    assert_eq!(project_name, "Preserved project");
    for table in ["todos", "todo_docs"] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .expect("table existence query");
        assert_eq!(count, 1, "missing {table}");
    }
}

fn database_error_count(database: &AppDatabase) -> i64 {
    let connection = Connection::open(database.file_path()).expect("open inspection connection");
    connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations")
}

#[test]
fn project_and_standalone_todos_round_trip_across_restart() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let created_ids = {
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
        let (project_id, _) = project_with_doc(&database, "Todo project", "guide.md", b"# Guide\n");
        let project_todo = create_todo(
            &database,
            Some(&project_id),
            "Write the guide",
            "First line\n\nSecond line",
            Some("2026-12-01"),
        )
        .expect("create project todo");
        let standalone = create_todo(&database, None, "Standalone reminder", "", None)
            .expect("create standalone todo");
        update_todo(
            &database,
            &project_todo.id,
            "Write the final guide",
            "Updated scratchpad",
            Some("2026-12-02"),
        )
        .expect("update todo");
        set_todo_status(&database, &project_todo.id, "in_progress").expect("start progress");
        let completed =
            set_todo_status(&database, &project_todo.id, "done").expect("complete todo");
        assert!(completed.completed_at.is_some());
        (
            project_id,
            project_todo.id,
            standalone.id,
            completed.completed_at,
        )
    };

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let project_todos = list_todos(&database, Some(&created_ids.0)).expect("list project todos");
    assert_eq!(project_todos.len(), 1);
    assert_eq!(project_todos[0].title, "Write the final guide");
    assert_eq!(project_todos[0].status, TodoStatus::Done);
    assert_eq!(project_todos[0].due_at.as_deref(), Some("2026-12-02"));
    assert_eq!(
        project_todos[0].completed_at.as_deref(),
        created_ids.3.as_deref()
    );

    let standalone = list_todos(&database, None).expect("list standalone todos");
    assert_eq!(standalone.len(), 1);
    assert_eq!(standalone[0].id, created_ids.2);
    assert_eq!(standalone[0].project_id, None);
    assert!(standalone[0].completed_at.is_none());

    let detail = get_todo(&database, &created_ids.1).expect("read todo detail");
    assert_eq!(detail.description, "Updated scratchpad");
    assert_eq!(detail.project_id.as_deref(), Some(created_ids.0.as_str()));
    assert!(detail.links.is_empty());

    let reopened =
        set_todo_status(&database, &created_ids.1, "todo").expect("reopen completed todo");
    assert_eq!(reopened.status, TodoStatus::Todo);
    assert!(reopened.completed_at.is_none());
}

#[test]
fn join_table_enforces_uniqueness_and_cascades_links_with_the_todo() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let (project_id, _) =
        project_with_doc(&database, "Link project", "notes/guide.md", b"# Guide\n");
    let todo = create_todo(&database, Some(&project_id), "Link docs", "", None).expect("todo");

    link_todo_doc(&database, &todo.id, &project_id, "notes/guide.md").expect("link once");
    let linked = link_todo_doc(&database, &todo.id, &project_id, "notes/guide.md")
        .expect("duplicate link is idempotent");
    assert_eq!(linked.links.len(), 1);
    assert_eq!(
        row_count(&database, "SELECT count(*) FROM todo_docs"),
        1,
        "duplicate links must not create rows"
    );

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    let missing_todo = connection.execute(
        "INSERT INTO todo_docs (id, todo_id, project_id, relative_path, created_at) \
         VALUES ('22222222-2222-4222-8222-222222222222', \
            '33333333-3333-4333-8333-333333333333', ?1, 'notes/guide.md', ?2)",
        params![project_id, "2026-11-30T00:00:00Z"],
    );
    assert!(missing_todo.is_err(), "dangling todo link must fail");
    let duplicate = connection.execute(
        "INSERT INTO todo_docs (id, todo_id, project_id, relative_path, created_at) \
         VALUES ('44444444-4444-4444-8444-444444444444', ?1, ?2, 'notes/guide.md', ?3)",
        params![todo.id, project_id, "2026-11-30T00:00:00Z"],
    );
    assert!(
        duplicate.is_err(),
        "duplicate link must fail the unique key"
    );
    drop(connection);

    let removed = unlink_todo_doc(&database, &todo.id, &linked.links[0].id).expect("unlink");
    assert!(removed.links.is_empty());

    link_todo_doc(&database, &todo.id, &project_id, "notes/guide.md").expect("link again");
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute("DELETE FROM todos WHERE id = ?1", params![todo.id])
        .expect("remove todo directly to inspect cascade");
    let remaining: i64 = connection
        .query_row("SELECT count(*) FROM todo_docs", [], |row| row.get(0))
        .expect("count links");
    assert_eq!(remaining, 0, "todo removal cascades only its link rows");
    let projects: i64 = connection
        .query_row("SELECT count(*) FROM projects", [], |row| row.get(0))
        .expect("count projects");
    assert_eq!(projects, 1, "project data is preserved");
}

#[test]
fn command_validation_rejects_invalid_values_with_content_free_errors() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let (project_id, _) =
        project_with_doc(&database, "Validation project", "guide.md", b"# Guide\n");

    for (title, due, expected) in [
        ("   ", None, AppErrorCode::InvalidTodo),
        ("Title", Some("2026-02-30"), AppErrorCode::InvalidTodo),
        ("Title", Some("2026-2-1"), AppErrorCode::InvalidTodo),
        ("bad\u{7f}title", None, AppErrorCode::InvalidTodo),
    ] {
        let error = create_todo(&database, Some(&project_id), title, "", due)
            .expect_err("invalid todo accepted");
        assert_eq!(error.code, expected);
        assert!(!error.message.contains(title));
    }

    let oversized = "x".repeat(201);
    let error = create_todo(&database, Some(&project_id), &oversized, "", None)
        .expect_err("oversized title accepted");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);

    let error = create_todo(
        &database,
        Some("99999999-9999-4999-8999-999999999999"),
        "Missing project",
        "",
        None,
    )
    .expect_err("missing project accepted");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);

    let todo = create_todo(&database, Some(&project_id), "Valid todo", "", None).expect("todo");
    let error = get_todo(&database, "not-a-uuid").expect_err("invalid todo ID accepted");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);
    let error = list_todos(&database, Some("not-a-project")).expect_err("invalid project ID");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);
    let error = set_todo_status(&database, &todo.id, "blocked").expect_err("bad status accepted");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);

    let standalone = create_todo(&database, None, "Standalone", "", None).expect("standalone");
    let error = link_todo_doc(&database, &standalone.id, &project_id, "missing.md")
        .expect_err("missing manifest doc accepted");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);
    let error = update_todo(&database, &todo.id, "", "", None).expect_err("blank title accepted");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);
}

#[test]
fn archived_projects_keep_todos_read_only_and_standalone_todos_remain_editable() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let (project_id, _) = project_with_doc(&database, "Archived project", "guide.md", b"# Guide\n");
    let project_todo =
        create_todo(&database, Some(&project_id), "Before archive", "", None).expect("todo");
    project_service(&database)
        .archive_project(&project_id, Some("done"))
        .expect("archive project");

    let listed = list_todos(&database, Some(&project_id)).expect("archived todos stay readable");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].title, "Before archive");

    let error = create_todo(&database, Some(&project_id), "After archive", "", None)
        .expect_err("archived project accepted a new todo");
    assert_eq!(error.code, AppErrorCode::InvalidTodo);
    for result in [
        update_todo(&database, &project_todo.id, "Changed", "", None).map(|_| ()),
        set_todo_status(&database, &project_todo.id, "done").map(|_| ()),
        link_todo_doc(&database, &project_todo.id, &project_id, "guide.md").map(|_| ()),
    ] {
        assert_eq!(
            result.expect_err("archived todo mutation accepted").code,
            AppErrorCode::InvalidTodo
        );
    }

    let standalone = create_todo(&database, None, "Standalone", "", None).expect("standalone");
    let updated = update_todo(&database, &standalone.id, "Still editable", "", None)
        .expect("standalone todo update");
    assert_eq!(updated.title, "Still editable");
    let started =
        set_todo_status(&database, &standalone.id, "in_progress").expect("standalone todo status");
    assert_eq!(started.status, TodoStatus::InProgress);
    let linked = link_todo_doc(&database, &standalone.id, &project_id, "guide.md")
        .expect("standalone may link any project's Docs");
    assert_eq!(linked.links.len(), 1);
    assert!(linked.links[0].available);
    assert_eq!(linked.links[0].project_name, "Archived project");
}

#[test]
fn todo_changes_never_touch_document_bytes_or_create_files() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let bytes = b"---\ntitle: Guide\n---\n\n# Guide\r\n\r\nKeep every byte.\n";
    let (project_id, path) = project_with_doc(&database, "Byte-safe project", "guide.md", bytes);
    let before = fs::read(&path).expect("read document before todo changes");
    let directory_listing = |root: &Path| {
        let mut entries: Vec<String> = fs::read_dir(root)
            .expect("read docs folder")
            .map(|entry| {
                entry
                    .expect("docs entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        entries.sort();
        entries
    };
    let docs_folder = path.parent().expect("docs folder").to_path_buf();
    let listing_before = directory_listing(&docs_folder);

    let todo = create_todo(
        &database,
        Some(&project_id),
        "Protect the document",
        "Scratchpad text",
        Some("2026-12-03"),
    )
    .expect("create todo");
    link_todo_doc(&database, &todo.id, &project_id, "guide.md").expect("link document");
    update_todo(
        &database,
        &todo.id,
        "Protect the document still",
        "Different scratchpad",
        None,
    )
    .expect("edit todo");
    set_todo_status(&database, &todo.id, "done").expect("complete todo");
    let detail = get_todo(&database, &todo.id).expect("todo detail");
    assert_eq!(detail.links.len(), 1);
    assert!(detail.links[0].available);

    let after = fs::read(&path).expect("read document after todo changes");
    assert_eq!(before, after, "todo changes must not mutate document bytes");
    assert_eq!(listing_before, directory_listing(&docs_folder));
    let manifest = DocsService::new(&database)
        .get_manifest(&project_id)
        .expect("manifest");
    let guide = manifest
        .files
        .iter()
        .find(|file| file.relative_path == "guide.md")
        .expect("guide in manifest");
    assert_eq!(
        guide.content_hash,
        Some(merlin::filesystem::hash::sha256_bytes(bytes))
    );
}

#[test]
fn todo_service_lists_only_standalone_todos_for_a_missing_project_scope() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let (project_id, _) = project_with_doc(&database, "Scoped project", "guide.md", b"# Guide\n");
    let project_todo =
        create_todo(&database, Some(&project_id), "Project todo", "", None).expect("project todo");
    let standalone =
        create_todo(&database, None, "Standalone todo", "", None).expect("standalone todo");

    let scoped = TodoService::new(&database)
        .list(Some(&project_id))
        .expect("project scope");
    assert_eq!(scoped.len(), 1);
    assert_eq!(scoped[0].id, project_todo.id);
    let unscoped = TodoService::new(&database)
        .list(None)
        .expect("standalone scope");
    assert_eq!(unscoped.len(), 1);
    assert_eq!(unscoped[0].id, standalone.id);
    assert_eq!(unscoped[0].project_id, None);
}
