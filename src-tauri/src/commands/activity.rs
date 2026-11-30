use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::activity::{ActivityEventSummary, ActivityRefreshResult, ActivityService};

pub fn list_activity(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<ActivityEventSummary>, AppError> {
    ActivityService::new(database).list(project_id)
}

pub fn refresh_activity(
    database: &AppDatabase,
    project_id: &str,
) -> Result<ActivityRefreshResult, AppError> {
    ActivityService::new(database).refresh(project_id)
}

#[tauri::command]
pub fn activity_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ActivityEventSummary>, AppError> {
    list_activity(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn activity_refresh(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ActivityRefreshResult, AppError> {
    refresh_activity(database.inner(), &project_id.0)
}
