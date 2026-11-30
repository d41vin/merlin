use std::path::{Component, Path};

use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::db::docs::{DocsFileRecord, DocsFilesRepository};
use crate::db::projects::{ProjectRecord, ProjectsRepository};
use crate::db::todos::{TodoDocumentRecord, TodoRecord, TodosRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::activity::{record_merlin_event_best_effort, ActivityEventType};
use crate::services::date::normalize_date_only;
use crate::services::projects::ProjectStatus;

const MAX_TODO_TITLE_LENGTH: usize = 200;
const MAX_SCRATCHPAD_LENGTH: usize = 20_000;
const MAX_RELATIVE_PATH_LENGTH: usize = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    Todo,
    InProgress,
    Done,
}

impl TodoStatus {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "todo" => Some(Self::Todo),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoSummary {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub status: TodoStatus,
    pub due_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoLinkSummary {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub relative_path: String,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoDetail {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub description: String,
    pub status: TodoStatus,
    pub due_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub links: Vec<TodoLinkSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TodoStatusTransition {
    pub(crate) status: TodoStatus,
    pub(crate) completed_at: Option<String>,
}

pub struct TodoService<'a> {
    database: &'a AppDatabase,
    todos: TodosRepository<'a>,
    projects: ProjectsRepository<'a>,
    files: DocsFilesRepository<'a>,
}

impl<'a> TodoService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            todos: TodosRepository::new(database),
            projects: ProjectsRepository::new(database),
            files: DocsFilesRepository::new(database),
        }
    }

    /// `None` lists only standalone todos (`project_id IS NULL`).
    pub fn list(&self, project_id: Option<&str>) -> Result<Vec<TodoSummary>, AppError> {
        let project_id = match project_id {
            Some(project_id) => {
                let project = self.project(project_id)?;
                Some(project.id)
            }
            None => None,
        };
        self.todos
            .list(project_id.as_deref())?
            .iter()
            .map(TodoSummary::from_record)
            .collect()
    }

    pub fn get(&self, todo_id: &str) -> Result<TodoDetail, AppError> {
        let todo = self.todo(todo_id)?;
        self.detail(&todo)
    }

    pub fn create(
        &self,
        project_id: Option<&str>,
        title: &str,
        description: &str,
        due_at: Option<&str>,
    ) -> Result<TodoDetail, AppError> {
        let project_id = match project_id {
            Some(project_id) => {
                let project = self.project(project_id)?;
                self.ensure_project_mutable(&project)?;
                Some(project.id)
            }
            None => None,
        };
        let title = validate_title(title)?;
        let description = validate_scratchpad(description)?;
        let due_at = normalize_due_date(due_at)?;
        let timestamp = utc_timestamp()?;
        let todo = TodoRecord {
            id: Uuid::new_v4().to_string(),
            project_id,
            title,
            description,
            status: TodoStatus::Todo.as_str().to_owned(),
            due_at,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            completed_at: None,
        };
        self.todos.insert(&todo)?;
        self.detail(&todo)
    }

    pub fn update(
        &self,
        todo_id: &str,
        title: &str,
        description: &str,
        due_at: Option<&str>,
    ) -> Result<TodoDetail, AppError> {
        let todo = self.todo(todo_id)?;
        self.ensure_mutable(&todo)?;
        let title = validate_title(title)?;
        let description = validate_scratchpad(description)?;
        let due_at = normalize_due_date(due_at)?;
        let timestamp = utc_timestamp()?;
        if !self.todos.update_details(
            &todo.id,
            &title,
            &description,
            due_at.as_deref(),
            &timestamp,
        )? {
            return Err(invalid_todo("todo could not be updated"));
        }
        let updated = self.todo(&todo.id)?;
        self.detail(&updated)
    }

    pub fn set_status(&self, todo_id: &str, status: &str) -> Result<TodoDetail, AppError> {
        let todo = self.todo(todo_id)?;
        self.ensure_mutable(&todo)?;
        let current = TodoStatus::parse(&todo.status)
            .ok_or_else(|| invalid_todo("todo status is invalid"))?;
        let requested =
            TodoStatus::parse(status).ok_or_else(|| invalid_todo("todo status is invalid"))?;
        let timestamp = utc_timestamp()?;
        let transition =
            transition_status(current, requested, todo.completed_at.as_deref(), &timestamp);
        if !self.todos.update_status(
            &todo.id,
            transition.status.as_str(),
            transition.completed_at.as_deref(),
            &timestamp,
        )? {
            return Err(invalid_todo("todo could not be updated"));
        }
        if current != TodoStatus::Done && requested == TodoStatus::Done {
            if let Some(project_id) = todo.project_id.as_deref() {
                record_merlin_event_best_effort(
                    self.database,
                    project_id,
                    ActivityEventType::TodoCompleted,
                    &format!("Completed todo: {}", todo.title),
                    &timestamp,
                    json!({ "todoId": todo.id }),
                );
            }
        }
        let updated = self.todo(&todo.id)?;
        self.detail(&updated)
    }

    pub fn link_doc(
        &self,
        todo_id: &str,
        project_id: &str,
        relative_path: &str,
    ) -> Result<TodoDetail, AppError> {
        let todo = self.todo(todo_id)?;
        self.ensure_mutable(&todo)?;
        let project = self.project(project_id)?;
        if !link_target_allowed(todo.project_id.as_deref(), &project.id) {
            return Err(invalid_todo(
                "a project todo can link only Docs from its own project",
            ));
        }
        let relative_path = normalize_relative_path(relative_path)?;
        self.ensure_link_target(&project.id, &relative_path)?;
        let link = TodoDocumentRecord {
            id: Uuid::new_v4().to_string(),
            todo_id: todo.id.clone(),
            project_id: project.id,
            relative_path,
            created_at: utc_timestamp()?,
        };
        self.todos.insert_link(&link)?;
        self.detail(&todo)
    }

    pub fn unlink_doc(&self, todo_id: &str, link_id: &str) -> Result<TodoDetail, AppError> {
        let todo = self.todo(todo_id)?;
        self.ensure_mutable(&todo)?;
        if !self.todos.delete_link(&todo.id, link_id)? {
            return Err(invalid_todo("linked Doc does not exist for this todo"));
        }
        self.detail(&todo)
    }

    fn todo(&self, todo_id: &str) -> Result<TodoRecord, AppError> {
        self.todos
            .get(todo_id)?
            .ok_or_else(|| invalid_todo("todo does not exist"))
    }

    fn project(&self, project_id: &str) -> Result<ProjectRecord, AppError> {
        validate_project_id(project_id)?;
        self.projects
            .get(project_id)?
            .ok_or_else(|| invalid_todo("project does not exist"))
    }

    fn ensure_mutable(&self, todo: &TodoRecord) -> Result<(), AppError> {
        let Some(project_id) = todo.project_id.as_deref() else {
            return Ok(());
        };
        let project = self.project(project_id)?;
        self.ensure_project_mutable(&project)
    }

    fn ensure_project_mutable(&self, project: &ProjectRecord) -> Result<(), AppError> {
        match ProjectStatus::parse(&project.status) {
            Some(ProjectStatus::Archived) => Err(invalid_todo(
                "todos for an archived project are read-only until the project is restored",
            )),
            Some(_) => Ok(()),
            None => Err(AppError::database()),
        }
    }

    fn ensure_link_target(&self, project_id: &str, relative_path: &str) -> Result<(), AppError> {
        let record = self.manifest_record(project_id, relative_path)?;
        match record {
            Some(record) if link_target_present(&record) => Ok(()),
            _ => Err(invalid_todo(
                "linked Doc must be a present Markdown document in the project manifest",
            )),
        }
    }

    fn manifest_record(
        &self,
        project_id: &str,
        relative_path: &str,
    ) -> Result<Option<DocsFileRecord>, AppError> {
        let Some(root) = self.projects.get_docs_root(project_id)? else {
            return Ok(None);
        };
        if root.status != "active" {
            return Ok(None);
        }
        self.files.find_by_path(project_id, &root.id, relative_path)
    }

    fn detail(&self, todo: &TodoRecord) -> Result<TodoDetail, AppError> {
        let links = self
            .todos
            .links(&todo.id)?
            .iter()
            .map(|link| self.link_summary(link))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(TodoDetail {
            id: todo.id.clone(),
            project_id: todo.project_id.clone(),
            title: todo.title.clone(),
            description: todo.description.clone(),
            status: TodoStatus::parse(&todo.status).ok_or_else(AppError::database)?,
            due_at: todo.due_at.clone(),
            created_at: todo.created_at.clone(),
            updated_at: todo.updated_at.clone(),
            completed_at: todo.completed_at.clone(),
            links,
        })
    }

    fn link_summary(&self, link: &TodoDocumentRecord) -> Result<TodoLinkSummary, AppError> {
        let project_name = self
            .projects
            .get(&link.project_id)?
            .map(|project| project.name)
            .unwrap_or_else(|| "Unknown project".to_owned());
        let record = self.manifest_record(&link.project_id, &link.relative_path)?;
        Ok(TodoLinkSummary {
            id: link.id.clone(),
            project_id: link.project_id.clone(),
            project_name,
            relative_path: link.relative_path.clone(),
            available: link_is_available(record.as_ref()),
        })
    }
}

impl TodoSummary {
    fn from_record(todo: &TodoRecord) -> Result<Self, AppError> {
        Ok(Self {
            id: todo.id.clone(),
            project_id: todo.project_id.clone(),
            title: todo.title.clone(),
            status: TodoStatus::parse(&todo.status).ok_or_else(AppError::database)?,
            due_at: todo.due_at.clone(),
            created_at: todo.created_at.clone(),
            updated_at: todo.updated_at.clone(),
            completed_at: todo.completed_at.clone(),
        })
    }
}

/// Entering done records the completion once; staying done keeps it; leaving done clears it.
pub(crate) fn transition_status(
    current: TodoStatus,
    requested: TodoStatus,
    existing_completed_at: Option<&str>,
    now: &str,
) -> TodoStatusTransition {
    if requested != TodoStatus::Done {
        return TodoStatusTransition {
            status: requested,
            completed_at: None,
        };
    }
    let completed_at = if current == TodoStatus::Done {
        existing_completed_at.map(str::to_owned)
    } else {
        None
    }
    .or_else(|| Some(now.to_owned()));
    TodoStatusTransition {
        status: TodoStatus::Done,
        completed_at,
    }
}

pub(crate) fn link_target_allowed(todo_project_id: Option<&str>, target_project_id: &str) -> bool {
    todo_project_id.is_none_or(|project_id| project_id == target_project_id)
}

pub(crate) fn link_is_available(record: Option<&DocsFileRecord>) -> bool {
    record.is_some_and(|record| record.status == "present")
}

fn link_target_present(record: &DocsFileRecord) -> bool {
    record.status == "present" && matches!(record.kind.as_str(), "markdown" | "mdx")
}

pub(crate) fn normalize_due_date(value: Option<&str>) -> Result<Option<String>, AppError> {
    normalize_date_only(value).map_err(|_| invalid_due_date())
}

pub(crate) fn normalize_relative_path(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > MAX_RELATIVE_PATH_LENGTH
        || value.chars().any(char::is_control)
    {
        return Err(invalid_todo("linked Doc path is invalid"));
    }
    let path = Path::new(value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(invalid_todo(
            "linked Doc path must stay inside the project Docs root",
        ));
    }
    let components: Vec<String> = path
        .components()
        .filter_map(|component| match component {
            Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if components.is_empty() {
        return Err(invalid_todo("linked Doc path is invalid"));
    }
    Ok(components.join("/"))
}

fn validate_title(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > MAX_TODO_TITLE_LENGTH
        || value.chars().any(char::is_control)
    {
        return Err(invalid_todo("todo title is invalid"));
    }
    Ok(value.to_owned())
}

fn validate_scratchpad(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > MAX_SCRATCHPAD_LENGTH
        || value
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return Err(invalid_todo("todo scratchpad is invalid"));
    }
    Ok(value.to_owned())
}

fn validate_project_id(project_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(project_id).map_err(|_| invalid_todo("invalid project ID"))?;
    if parsed.to_string() != project_id {
        return Err(invalid_todo("invalid project ID"));
    }
    Ok(())
}

fn invalid_todo(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidTodo, message)
}

fn invalid_due_date() -> AppError {
    invalid_todo("due date must be a real calendar date in YYYY-MM-DD format")
}

#[cfg(test)]
mod tests {
    use super::{
        link_is_available, link_target_allowed, normalize_due_date, normalize_relative_path,
        transition_status, TodoService, TodoStatus, TodoStatusTransition,
    };
    use crate::db::docs::{DocsFileRecord, DocsFilesRepository, DocsFolderRecord};
    use crate::db::projects::ProjectsRepository;
    use crate::db::{utc_timestamp, AppDatabase};
    use crate::error::AppErrorCode;
    use crate::services::projects::ProjectService;

    const NOW: &str = "2026-11-30T10:00:00Z";

    fn transition(
        current: TodoStatus,
        requested: TodoStatus,
        completed: Option<&str>,
    ) -> TodoStatusTransition {
        transition_status(current, requested, completed, NOW)
    }

    #[test]
    fn every_status_transition_sets_or_clears_completion_honestly() {
        for (current, completed) in [
            (TodoStatus::Todo, None),
            (TodoStatus::InProgress, None),
            (TodoStatus::Done, Some("2026-11-01T00:00:00Z")),
        ] {
            let to_todo = transition(current, TodoStatus::Todo, completed);
            assert_eq!(to_todo.status, TodoStatus::Todo);
            assert_eq!(to_todo.completed_at, None);

            let to_progress = transition(current, TodoStatus::InProgress, completed);
            assert_eq!(to_progress.status, TodoStatus::InProgress);
            assert_eq!(to_progress.completed_at, None);

            let to_done = transition(current, TodoStatus::Done, completed);
            assert_eq!(to_done.status, TodoStatus::Done);
            if current == TodoStatus::Done {
                assert_eq!(to_done.completed_at.as_deref(), completed);
            } else {
                assert_eq!(to_done.completed_at.as_deref(), Some(NOW));
            }
        }
    }

    #[test]
    fn reopening_clears_completion_and_completing_again_records_a_new_time() {
        let completed = transition(
            TodoStatus::Done,
            TodoStatus::InProgress,
            Some("2026-11-01T00:00:00Z"),
        );
        assert_eq!(completed.status, TodoStatus::InProgress);
        assert_eq!(completed.completed_at, None);

        let reopened = transition(
            TodoStatus::InProgress,
            TodoStatus::Done,
            completed.completed_at.as_deref(),
        );
        assert_eq!(reopened.status, TodoStatus::Done);
        assert_eq!(reopened.completed_at.as_deref(), Some(NOW));
    }

    #[test]
    fn due_dates_must_be_real_calendar_dates_in_canonical_form() {
        assert_eq!(
            normalize_due_date(Some(" 2024-02-29 ")).expect("leap day"),
            Some("2024-02-29".to_owned())
        );
        assert_eq!(normalize_due_date(Some("")).expect("blank clears"), None);
        assert_eq!(normalize_due_date(None).expect("missing clears"), None);
        assert_eq!(normalize_due_date(Some("   ")).expect("spaces clear"), None);
        for invalid in [
            "2023-02-29",
            "2023-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-1-1",
            "2026-11-31",
            "not-a-date",
            "2026-11-30T00:00:00Z",
        ] {
            let error = normalize_due_date(Some(invalid)).expect_err("invalid due date accepted");
            assert_eq!(error.code, AppErrorCode::InvalidTodo);
            assert!(!error.message.contains(invalid));
        }
    }

    #[test]
    fn link_paths_are_normalized_and_must_stay_inside_the_docs_root() {
        assert_eq!(
            normalize_relative_path(" docs/notes/guide.md ").expect("normalized path"),
            "docs/notes/guide.md"
        );
        assert_eq!(
            normalize_relative_path("docs\\notes\\guide.md").expect("separator normalized"),
            "docs/notes/guide.md"
        );
        for invalid in [
            "",
            "   ",
            "../escape.md",
            "/absolute.md",
            "docs/../escape.md",
            "bad\u{7f}.md",
        ] {
            assert_eq!(
                normalize_relative_path(invalid)
                    .expect_err("invalid path accepted")
                    .code,
                AppErrorCode::InvalidTodo
            );
        }
    }

    #[test]
    fn link_rules_allow_standalone_any_project_and_project_todos_only_their_own() {
        assert!(link_target_allowed(
            None,
            "11111111-1111-4111-8111-111111111111"
        ));
        assert!(link_target_allowed(
            Some("11111111-1111-4111-8111-111111111111"),
            "11111111-1111-4111-8111-111111111111"
        ));
        assert!(!link_target_allowed(
            Some("11111111-1111-4111-8111-111111111111"),
            "22222222-2222-4222-8222-222222222222"
        ));
    }

    #[test]
    fn missing_manifest_records_are_unavailable_and_present_ones_are_available() {
        let timestamp = NOW.to_owned();
        let present = DocsFileRecord::new_scan_entry(
            "project",
            "root",
            "guide.md".to_owned(),
            "markdown",
            10,
            None,
            None,
            None,
            "utf-8",
            "[]".to_owned(),
            "present",
            &timestamp,
        );
        let missing = DocsFileRecord {
            status: "missing".to_owned(),
            ..present.clone()
        };
        assert!(link_is_available(Some(&present)));
        assert!(!link_is_available(Some(&missing)));
        assert!(!link_is_available(None));
    }

    fn linked_fixture() -> (tempfile::TempDir, AppDatabase, String, String) {
        let directory = tempfile::tempdir().expect("temporary data directory");
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
        let project = ProjectService::new(&database)
            .create_project("Linked docs project", "")
            .expect("create project");
        let root = ProjectsRepository::new(&database)
            .get_docs_root(&project.id)
            .expect("docs root query")
            .expect("docs root");
        let timestamp = utc_timestamp().expect("timestamp");
        let file = DocsFileRecord::new_scan_entry(
            &project.id,
            &root.id,
            "guide.md".to_owned(),
            "markdown",
            10,
            None,
            None,
            None,
            "utf-8",
            "[]".to_owned(),
            "present",
            &timestamp,
        );
        DocsFilesRepository::new(&database)
            .replace_manifest(
                &project.id,
                &root.id,
                &[file],
                &[] as &[DocsFolderRecord],
                &timestamp,
            )
            .expect("replace manifest");
        (directory, database, project.id, root.id)
    }

    #[test]
    fn duplicate_links_are_idempotent_and_missing_docs_remain_removable() {
        let (_directory, database, project_id, root_id) = linked_fixture();
        let service = TodoService::new(&database);
        let detail = service
            .create(Some(&project_id), "Write the guide", "", None)
            .expect("create todo");
        service
            .link_doc(&detail.id, &project_id, "guide.md")
            .expect("link doc");
        let linked = service
            .link_doc(&detail.id, &project_id, "guide.md")
            .expect("duplicate link");
        assert_eq!(linked.links.len(), 1);

        let timestamp = utc_timestamp().expect("timestamp");
        DocsFilesRepository::new(&database)
            .replace_manifest(
                &project_id,
                &root_id,
                &[],
                &[] as &[DocsFolderRecord],
                &timestamp,
            )
            .expect("rescan without the document");
        let missing = service.get(&detail.id).expect("read missing link");
        assert_eq!(missing.links.len(), 1);
        assert!(!missing.links[0].available);

        let removed = service
            .unlink_doc(&detail.id, &missing.links[0].id)
            .expect("remove missing link");
        assert!(removed.links.is_empty());
    }

    #[test]
    fn project_todos_cannot_link_another_projects_docs() {
        let (_directory, database, project_id, _root_id) = linked_fixture();
        let other = ProjectService::new(&database)
            .create_project("Other project", "")
            .expect("create other project");
        let service = TodoService::new(&database);
        let detail = service
            .create(Some(&project_id), "Private note", "", None)
            .expect("create todo");
        let error = service
            .link_doc(&detail.id, &other.id, "guide.md")
            .expect_err("cross-project link accepted");
        assert_eq!(error.code, AppErrorCode::InvalidTodo);

        let standalone = service
            .create(None, "Standalone note", "", None)
            .expect("create standalone todo");
        service
            .link_doc(&standalone.id, &project_id, "guide.md")
            .expect("standalone cross-project link");
    }
}
