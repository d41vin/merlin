use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::todos::{TodoDetail, TodoService, TodoSummary};

pub fn list_todos(
    database: &AppDatabase,
    project_id: Option<&str>,
) -> Result<Vec<TodoSummary>, AppError> {
    TodoService::new(database).list(project_id)
}

pub fn get_todo(database: &AppDatabase, todo_id: &str) -> Result<TodoDetail, AppError> {
    TodoService::new(database).get(todo_id)
}

pub fn create_todo(
    database: &AppDatabase,
    project_id: Option<&str>,
    title: &str,
    description: &str,
    due_at: Option<&str>,
) -> Result<TodoDetail, AppError> {
    TodoService::new(database).create(project_id, title, description, due_at)
}

pub fn update_todo(
    database: &AppDatabase,
    todo_id: &str,
    title: &str,
    description: &str,
    due_at: Option<&str>,
) -> Result<TodoDetail, AppError> {
    TodoService::new(database).update(todo_id, title, description, due_at)
}

pub fn set_todo_status(
    database: &AppDatabase,
    todo_id: &str,
    status: &str,
) -> Result<TodoDetail, AppError> {
    TodoService::new(database).set_status(todo_id, status)
}

pub fn link_todo_doc(
    database: &AppDatabase,
    todo_id: &str,
    project_id: &str,
    relative_path: &str,
) -> Result<TodoDetail, AppError> {
    TodoService::new(database).link_doc(todo_id, project_id, relative_path)
}

pub fn unlink_todo_doc(
    database: &AppDatabase,
    todo_id: &str,
    link_id: &str,
) -> Result<TodoDetail, AppError> {
    TodoService::new(database).unlink_doc(todo_id, link_id)
}

#[tauri::command]
pub fn todos_list(
    project_id: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<Vec<TodoSummary>, AppError> {
    list_todos(
        database.inner(),
        project_id.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn todo_get(
    todo_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<TodoDetail, AppError> {
    get_todo(database.inner(), &todo_id.0)
}

#[tauri::command]
pub fn todo_create(
    project_id: Option<ContentFreeString>,
    title: ContentFreeString,
    description: ContentFreeString,
    due_at: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<TodoDetail, AppError> {
    create_todo(
        database.inner(),
        project_id.as_ref().map(|value| value.0.as_str()),
        &title.0,
        &description.0,
        due_at.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn todo_update(
    todo_id: ContentFreeString,
    title: ContentFreeString,
    description: ContentFreeString,
    due_at: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<TodoDetail, AppError> {
    update_todo(
        database.inner(),
        &todo_id.0,
        &title.0,
        &description.0,
        due_at.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn todo_set_status(
    todo_id: ContentFreeString,
    status: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<TodoDetail, AppError> {
    set_todo_status(database.inner(), &todo_id.0, &status.0)
}

#[tauri::command]
pub fn todo_link_doc(
    todo_id: ContentFreeString,
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<TodoDetail, AppError> {
    link_todo_doc(
        database.inner(),
        &todo_id.0,
        &project_id.0,
        &relative_path.0,
    )
}

#[tauri::command]
pub fn todo_unlink_doc(
    todo_id: ContentFreeString,
    link_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<TodoDetail, AppError> {
    unlink_todo_doc(database.inner(), &todo_id.0, &link_id.0)
}
