use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::overview::{OverviewService, OverviewSnapshot};

pub fn load_overview_snapshot(
    database: &AppDatabase,
    today: &str,
) -> Result<OverviewSnapshot, AppError> {
    OverviewService::new(database).snapshot(today)
}

#[tauri::command]
pub fn overview_snapshot(
    today: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<OverviewSnapshot, AppError> {
    load_overview_snapshot(database.inner(), &today.0)
}
