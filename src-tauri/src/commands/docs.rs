use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::docs::{DocsDocument, DocsManifest, DocsService};
use crate::services::docs_backup::{DocsBackupReport, DocsBackupService, DocsBackupSummary};

pub fn get_manifest(database: &AppDatabase, project_id: &str) -> Result<DocsManifest, AppError> {
    DocsService::new(database).get_manifest(project_id)
}

pub fn scan_manifest(database: &AppDatabase, project_id: &str) -> Result<DocsManifest, AppError> {
    DocsService::new(database).scan_manifest(project_id)
}

pub fn read_document(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
) -> Result<DocsDocument, AppError> {
    DocsService::new(database).read_document(project_id, relative_path)
}

pub fn backup_status(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsBackupSummary, AppError> {
    DocsBackupService::new(database).status(project_id)
}

pub fn enroll_backup(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsBackupReport, AppError> {
    DocsBackupService::new(database).enroll(project_id)
}

pub fn defer_backup(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsBackupSummary, AppError> {
    DocsBackupService::new(database).defer(project_id)
}

pub fn refresh_backup(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsBackupReport, AppError> {
    DocsBackupService::new(database).refresh(project_id)
}

#[tauri::command]
pub fn docs_manifest_get(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsManifest, AppError> {
    get_manifest(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_manifest_scan(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsManifest, AppError> {
    scan_manifest(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_document_read(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsDocument, AppError> {
    read_document(database.inner(), &project_id.0, &relative_path.0)
}

#[tauri::command]
pub fn docs_backup_status(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsBackupSummary, AppError> {
    backup_status(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_backup_enroll(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsBackupReport, AppError> {
    enroll_backup(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_backup_defer(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsBackupSummary, AppError> {
    defer_backup(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_backup_refresh(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsBackupReport, AppError> {
    refresh_backup(database.inner(), &project_id.0)
}
