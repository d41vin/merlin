use merlin::commands::milestones::{
    create_milestone, list_milestones, set_milestone_status, update_milestone,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::milestones::{MilestoneStatus, MilestoneSummary};
use merlin::services::projects::ProjectService;
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const PROJECT_ID: &str = "11111111-1111-4111-8111-111111111111";

fn create_project(database: &AppDatabase, name: &str) -> String {
    ProjectService::new(database)
        .create_project(name, "Milestone proof")
        .expect("create project")
        .id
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

#[allow(clippy::too_many_arguments)]
fn insert_milestone(
    database: &AppDatabase,
    project_id: &str,
    id: &str,
    title: &str,
    target_date: Option<&str>,
    status: &str,
    created_at: &str,
) {
    let connection = Connection::open(database.file_path()).expect("direct milestone connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    connection
        .execute(
            "INSERT INTO milestones (\
                id, project_id, title, description, target_date, status, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, '', ?4, ?5, ?6, ?6)",
            params![id, project_id, title, target_date, status, created_at],
        )
        .expect("insert milestone");
}

fn names(milestones: &[MilestoneSummary]) -> Vec<&str> {
    milestones
        .iter()
        .map(|milestone| milestone.title.as_str())
        .collect()
}

#[test]
fn v14_database_upgrades_to_v15_and_reopens_idempotently() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V14 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(14))
            .run(&mut connection)
            .expect("apply migrations through V14");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, 'Preserved project', '', 'active', ?2, ?2)",
                params![PROJECT_ID, "2026-11-28T00:00:00Z"],
            )
            .expect("insert project");
    }

    {
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V15");
        assert!(list_milestones(&database, PROJECT_ID)
            .expect("list preserved project milestones")
            .is_empty());
        let created = create_milestone(
            &database,
            PROJECT_ID,
            "Migrated milestone",
            "Description",
            Some("2026-12-24"),
        )
        .expect("create milestone after migration");
        assert_eq!(created.status, MilestoneStatus::Upcoming);
        assert_eq!(created.target_date.as_deref(), Some("2026-12-24"));
    }

    {
        let database = AppDatabase::open_in_data_dir(directory.path())
            .expect("reopen applies migrations idempotently");
        assert_eq!(migration_count(&database), 22, "history must not duplicate");
    }

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let tables: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'milestones'",
            [],
            |row| row.get(0),
        )
        .expect("milestone table existence");
    assert_eq!(tables, 1);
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
fn milestones_round_trip_optional_fields_and_all_statuses_across_restart() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (project_id, first_id, untitled_id) = {
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
        let project_id = create_project(&database, "Milestone project");
        let first = create_milestone(
            &database,
            &project_id,
            "  Launch  ",
            "  Release notes  ",
            Some(" 2026-12-15 "),
        )
        .expect("create milestone");
        assert_eq!(first.title, "Launch");
        assert_eq!(first.description, "Release notes");
        assert_eq!(first.target_date.as_deref(), Some("2026-12-15"));
        assert_eq!(first.status, MilestoneStatus::Upcoming);

        let untitled = create_milestone(&database, &project_id, "   ", "", None)
            .expect("create optional milestone");
        assert_eq!(untitled.title, "");
        assert_eq!(untitled.target_date, None);

        let completed =
            set_milestone_status(&database, &first.id, "completed").expect("complete milestone");
        assert_eq!(completed.status, MilestoneStatus::Completed);
        let updated = update_milestone(
            &database,
            &first.id,
            "Launch final",
            "Updated description",
            None,
        )
        .expect("edit completed milestone");
        assert_eq!(updated.status, MilestoneStatus::Completed);
        assert_eq!(updated.target_date, None);
        set_milestone_status(&database, &first.id, "cancelled").expect("cancel milestone");
        set_milestone_status(&database, &first.id, "upcoming").expect("reopen milestone");
        let completed_again =
            set_milestone_status(&database, &first.id, "completed").expect("complete again");
        assert_eq!(completed_again.status, MilestoneStatus::Completed);
        (project_id, first.id, untitled.id)
    };

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let milestones = list_milestones(&database, &project_id).expect("list milestones");
    assert_eq!(names(&milestones), vec!["", "Launch final"]);
    let first = milestones
        .iter()
        .find(|milestone| milestone.id == first_id)
        .expect("first milestone");
    assert_eq!(first.status, MilestoneStatus::Completed);
    assert_eq!(first.description, "Updated description");
    assert_eq!(first.target_date, None);
    let untitled = milestones
        .iter()
        .find(|milestone| milestone.id == untitled_id)
        .expect("untitled milestone");
    assert_eq!(untitled.title, "");
    assert_eq!(untitled.status, MilestoneStatus::Upcoming);

    let cleared = update_milestone(&database, &untitled_id, "", "", Some("   "))
        .expect("blank target date clears");
    assert_eq!(cleared.target_date, None);
    let cancelled =
        set_milestone_status(&database, &untitled_id, "cancelled").expect("cancel untitled");
    assert_eq!(cancelled.status, MilestoneStatus::Cancelled);
    drop(database);

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("reopen again");
    let persisted = list_milestones(&database, &project_id).expect("list after restart");
    assert_eq!(
        persisted
            .iter()
            .find(|milestone| milestone.id == untitled_id)
            .expect("cancelled milestone")
            .status,
        MilestoneStatus::Cancelled
    );
}

#[test]
fn project_list_derives_the_next_upcoming_milestone() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let project_id = create_project(&database, "Derivation project");
    let other_project_id = create_project(&database, "No milestones project");

    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-00000000000a",
        "dated later",
        Some("2026-12-20"),
        "upcoming",
        "2026-01-01T00:00:00Z",
    );
    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-00000000000b",
        "dated tie later creation",
        Some("2026-12-01"),
        "upcoming",
        "2026-06-01T00:00:00Z",
    );
    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-00000000000c",
        "dated tie earliest creation",
        Some("2026-12-01"),
        "upcoming",
        "2026-01-01T00:00:00Z",
    );
    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-00000000000d",
        "completed earliest",
        Some("2026-01-01"),
        "completed",
        "2026-01-01T00:00:00Z",
    );
    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-00000000000e",
        "cancelled earliest",
        Some("2026-01-02"),
        "cancelled",
        "2026-01-01T00:00:00Z",
    );
    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-00000000000f",
        "undated earlier creation",
        None,
        "upcoming",
        "2025-01-01T00:00:00Z",
    );
    insert_milestone(
        &database,
        &project_id,
        "00000000-0000-4000-8000-000000000010",
        "undated later creation",
        None,
        "upcoming",
        "2026-03-01T00:00:00Z",
    );

    let listed = ProjectService::new(&database)
        .list_projects()
        .expect("list projects");
    let project = listed
        .iter()
        .find(|project| project.id == project_id)
        .expect("derivation project");
    let next = project.next_milestone.as_ref().expect("next milestone");
    assert_eq!(next.title, "dated tie earliest creation");
    assert_eq!(next.target_date.as_deref(), Some("2026-12-01"));

    set_milestone_status(
        &database,
        "00000000-0000-4000-8000-00000000000c",
        "completed",
    )
    .expect("complete tie winner");
    let next = current_next(&database, &project_id).expect("next after completion");
    assert_eq!(next.title, "dated tie later creation");
    set_milestone_status(
        &database,
        "00000000-0000-4000-8000-00000000000b",
        "cancelled",
    )
    .expect("cancel remaining tie");
    assert_eq!(
        current_next(&database, &project_id)
            .expect("next after cancellation")
            .title,
        "dated later"
    );
    set_milestone_status(
        &database,
        "00000000-0000-4000-8000-00000000000a",
        "completed",
    )
    .expect("complete last dated");
    assert_eq!(
        current_next(&database, &project_id)
            .expect("undated fallback")
            .title,
        "undated earlier creation"
    );
    set_milestone_status(
        &database,
        "00000000-0000-4000-8000-00000000000f",
        "cancelled",
    )
    .expect("cancel first undated");
    assert_eq!(
        current_next(&database, &project_id)
            .expect("second undated")
            .title,
        "undated later creation"
    );
    set_milestone_status(
        &database,
        "00000000-0000-4000-8000-000000000010",
        "completed",
    )
    .expect("complete last upcoming");
    assert!(current_next(&database, &project_id).is_none());

    let other = listed
        .iter()
        .find(|project| project.id == other_project_id)
        .expect("project without milestones");
    assert!(other.next_milestone.is_none());
}

fn current_next(
    database: &AppDatabase,
    project_id: &str,
) -> Option<merlin::services::projects::NextMilestoneSummary> {
    ProjectService::new(database)
        .get_project(project_id)
        .expect("get project")
        .next_milestone
}

#[test]
fn command_validation_rejects_bad_values_and_archived_projects() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let project_id = create_project(&database, "Validation project");

    for (title, target_date) in [
        ("bad\u{7f}title", None),
        ("Valid", Some("2026-02-30")),
        ("Valid", Some("2026-2-1")),
        ("Valid", Some("2026-11-30T00:00:00Z")),
    ] {
        let error = create_milestone(&database, &project_id, title, "", target_date)
            .expect_err("invalid milestone accepted");
        assert_eq!(error.code, AppErrorCode::InvalidMilestone);
        assert!(!error.message.contains(title));
    }
    let oversized = "x".repeat(201);
    assert_eq!(
        create_milestone(&database, &project_id, &oversized, "", None)
            .expect_err("oversized title")
            .code,
        AppErrorCode::InvalidMilestone
    );
    let oversized_description = "x".repeat(10_001);
    assert_eq!(
        create_milestone(&database, &project_id, "", &oversized_description, None)
            .expect_err("oversized description")
            .code,
        AppErrorCode::InvalidMilestone
    );
    assert_eq!(
        create_milestone(&database, "not-a-project", "Title", "", None)
            .expect_err("invalid project ID")
            .code,
        AppErrorCode::InvalidMilestone
    );
    assert_eq!(
        create_milestone(
            &database,
            "22222222-2222-4222-8222-222222222222",
            "Title",
            "",
            None
        )
        .expect_err("missing project")
        .code,
        AppErrorCode::InvalidMilestone
    );

    let milestone =
        create_milestone(&database, &project_id, "Valid milestone", "", None).expect("milestone");
    assert_eq!(
        update_milestone(&database, "not-a-milestone", "Title", "", None)
            .expect_err("invalid milestone ID")
            .code,
        AppErrorCode::InvalidMilestone
    );
    assert_eq!(
        update_milestone(
            &database,
            "33333333-3333-4333-8333-333333333333",
            "Title",
            "",
            None
        )
        .expect_err("missing milestone")
        .code,
        AppErrorCode::InvalidMilestone
    );
    assert_eq!(
        set_milestone_status(&database, &milestone.id, "done")
            .expect_err("invalid status")
            .code,
        AppErrorCode::InvalidMilestone
    );
    assert_eq!(
        list_milestones(&database, "not-a-project")
            .expect_err("invalid list project")
            .code,
        AppErrorCode::InvalidMilestone
    );

    ProjectService::new(&database)
        .archive_project(&project_id, Some("paused"))
        .expect("archive project");
    let readable = list_milestones(&database, &project_id).expect("archived milestones readable");
    assert_eq!(readable.len(), 1);
    for result in [
        create_milestone(&database, &project_id, "After archive", "", None).map(|_| ()),
        update_milestone(&database, &milestone.id, "Changed", "", None).map(|_| ()),
        set_milestone_status(&database, &milestone.id, "completed").map(|_| ()),
    ] {
        assert_eq!(
            result
                .expect_err("archived milestone mutation accepted")
                .code,
            AppErrorCode::InvalidMilestone
        );
    }

    ProjectService::new(&database)
        .restore_project(&project_id)
        .expect("restore project");
    let updated = update_milestone(&database, &milestone.id, "After restore", "", None)
        .expect("milestone editable after restore");
    assert_eq!(updated.title, "After restore");
}

#[test]
fn milestone_changes_emit_only_merlin_activity_and_no_git_data() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
    let project_id = create_project(&database, "Quiet project");
    let project_updated_at: String = {
        let connection = Connection::open(database.file_path()).expect("inspection connection");
        connection
            .query_row(
                "SELECT updated_at FROM projects WHERE id = ?1",
                params![project_id],
                |row| row.get(0),
            )
            .expect("project timestamp")
    };
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        0
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM repository_connections"),
        0
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM sync_operations"),
        0
    );

    let milestone = create_milestone(
        &database,
        &project_id,
        "Quiet milestone",
        "",
        Some("2026-12-01"),
    )
    .expect("create milestone");
    update_milestone(
        &database,
        &milestone.id,
        "Quiet milestone edited",
        "No activity",
        None,
    )
    .expect("edit milestone");
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        0,
        "creating or editing a milestone is not activity"
    );

    set_milestone_status(&database, &milestone.id, "completed").expect("complete milestone");
    set_milestone_status(&database, &milestone.id, "completed").expect("repeat the same status");
    set_milestone_status(&database, &milestone.id, "cancelled").expect("cancel milestone");

    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM project_activity_events"),
        2,
        "only actual status changes are activity"
    );
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM project_activity_events WHERE source = 'git'"
        ),
        0,
        "milestone changes never fabricate Git activity"
    );
    assert_eq!(
        scalar_count(
            &database,
            "SELECT count(*) FROM project_activity_events \
             WHERE source = 'merlin' AND event_type = 'milestone_status_changed'"
        ),
        2
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM repository_connections"),
        0
    );
    assert_eq!(
        scalar_count(&database, "SELECT count(*) FROM sync_operations"),
        0
    );
    let project_updated_at_after: String = {
        let connection = Connection::open(database.file_path()).expect("inspection connection");
        connection
            .query_row(
                "SELECT updated_at FROM projects WHERE id = ?1",
                params![project_id],
                |row| row.get(0),
            )
            .expect("project timestamp")
    };
    assert_eq!(
        project_updated_at_after, project_updated_at,
        "milestone changes must not masquerade as project activity"
    );
}
