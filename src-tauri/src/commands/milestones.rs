use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::milestones::{MilestoneService, MilestoneSummary};

pub fn list_milestones(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<MilestoneSummary>, AppError> {
    MilestoneService::new(database).list(project_id)
}

pub fn create_milestone(
    database: &AppDatabase,
    project_id: &str,
    title: &str,
    description: &str,
    target_date: Option<&str>,
) -> Result<MilestoneSummary, AppError> {
    MilestoneService::new(database).create(project_id, title, description, target_date)
}

pub fn update_milestone(
    database: &AppDatabase,
    milestone_id: &str,
    title: &str,
    description: &str,
    target_date: Option<&str>,
) -> Result<MilestoneSummary, AppError> {
    MilestoneService::new(database).update(milestone_id, title, description, target_date)
}

pub fn set_milestone_status(
    database: &AppDatabase,
    milestone_id: &str,
    status: &str,
) -> Result<MilestoneSummary, AppError> {
    MilestoneService::new(database).set_status(milestone_id, status)
}

#[tauri::command]
pub fn milestones_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<MilestoneSummary>, AppError> {
    list_milestones(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn milestone_create(
    project_id: ContentFreeString,
    title: ContentFreeString,
    description: ContentFreeString,
    target_date: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<MilestoneSummary, AppError> {
    create_milestone(
        database.inner(),
        &project_id.0,
        &title.0,
        &description.0,
        target_date.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn milestone_update(
    milestone_id: ContentFreeString,
    title: ContentFreeString,
    description: ContentFreeString,
    target_date: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<MilestoneSummary, AppError> {
    update_milestone(
        database.inner(),
        &milestone_id.0,
        &title.0,
        &description.0,
        target_date.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn milestone_set_status(
    milestone_id: ContentFreeString,
    status: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<MilestoneSummary, AppError> {
    set_milestone_status(database.inner(), &milestone_id.0, &status.0)
}
