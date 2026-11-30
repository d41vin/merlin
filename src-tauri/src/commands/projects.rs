use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::projects::{
    DocsRootDetection, ProjectService, ProjectSummary, RepositoryConnectOutcome,
};

pub fn list_projects(database: &AppDatabase) -> Result<Vec<ProjectSummary>, AppError> {
    ProjectService::new(database).list_projects()
}

pub fn get_project(database: &AppDatabase, project_id: &str) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).get_project(project_id)
}

pub fn create_project(
    database: &AppDatabase,
    name: &str,
    description: &str,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).create_project(name, description)
}

pub fn update_project(
    database: &AppDatabase,
    project_id: &str,
    name: &str,
    description: &str,
    status: &str,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).update_project(project_id, name, description, status)
}

pub fn archive_project(
    database: &AppDatabase,
    project_id: &str,
    reason: Option<&str>,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).archive_project(project_id, reason)
}

pub fn restore_project(
    database: &AppDatabase,
    project_id: &str,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).restore_project(project_id)
}

pub fn set_chatgpt_project_url(
    database: &AppDatabase,
    project_id: &str,
    url: Option<&str>,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).set_chatgpt_project_url(project_id, url)
}

pub fn connect_repository(
    database: &AppDatabase,
    project_id: &str,
    local_path: &str,
    remote_identity: Option<&str>,
) -> Result<RepositoryConnectOutcome, AppError> {
    ProjectService::new(database).connect_repository(project_id, local_path, remote_identity)
}

pub fn detect_docs_root(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsRootDetection, AppError> {
    ProjectService::new(database).detect_docs_root(project_id)
}

pub fn confirm_docs_root(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).confirm_docs_root(project_id, relative_path)
}

pub fn create_docs_root(
    database: &AppDatabase,
    project_id: &str,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).create_docs_root(project_id)
}

pub fn skip_docs_root(
    database: &AppDatabase,
    project_id: &str,
) -> Result<ProjectSummary, AppError> {
    ProjectService::new(database).skip_docs_root(project_id)
}

#[tauri::command]
pub fn projects_list(database: State<'_, AppDatabase>) -> Result<Vec<ProjectSummary>, AppError> {
    list_projects(database.inner())
}

#[tauri::command]
pub fn project_get(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    get_project(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn project_create(
    name: ContentFreeString,
    description: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    create_project(database.inner(), &name.0, &description.0)
}

#[tauri::command]
pub fn project_update(
    project_id: ContentFreeString,
    name: ContentFreeString,
    description: ContentFreeString,
    status: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    update_project(
        database.inner(),
        &project_id.0,
        &name.0,
        &description.0,
        &status.0,
    )
}

#[tauri::command]
pub fn project_archive(
    project_id: ContentFreeString,
    reason: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    archive_project(
        database.inner(),
        &project_id.0,
        reason.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn project_restore(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    restore_project(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn project_set_chatgpt_url(
    project_id: ContentFreeString,
    url: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    set_chatgpt_project_url(
        database.inner(),
        &project_id.0,
        url.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn repository_connect(
    project_id: ContentFreeString,
    local_path: ContentFreeString,
    remote_identity: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<RepositoryConnectOutcome, AppError> {
    connect_repository(
        database.inner(),
        &project_id.0,
        &local_path.0,
        remote_identity.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn docs_root_detect(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsRootDetection, AppError> {
    detect_docs_root(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_root_confirm(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    confirm_docs_root(database.inner(), &project_id.0, &relative_path.0)
}

#[tauri::command]
pub fn docs_root_create(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    create_docs_root(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_root_skip(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectSummary, AppError> {
    skip_docs_root(database.inner(), &project_id.0)
}
