use std::sync::Mutex;

use tauri::{AppHandle, Emitter, State};

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::error::AppErrorCode;
use crate::services::docs::{DocsDocument, DocsManifest, DocsService};
use crate::services::docs_attachments::{
    AttachmentExportResult, AttachmentImportOutcome, AttachmentPurgeResult,
    AttachmentQuarantineResult, AttachmentReferenceResult, AttachmentRemovalResult,
    AttachmentSummary, DocsAttachmentsService,
};
use crate::services::docs_backup::{DocsBackupReport, DocsBackupService, DocsBackupSummary};
use crate::services::docs_conflicts::{
    DocsConflictAction, DocsConflictDetail, DocsConflictResolution, DocsConflictService,
    DocsRecoveryOperation,
};
use crate::services::docs_edit::{
    DocsActiveSide, DocsEditService, DocsEditorDocument, DocsFolderResult, DocsSaveResult,
};
use crate::services::docs_propagation::{
    DocsConflictSummary, DocsPropagationReport, DocsPropagationService,
};
use crate::services::docs_reconciliation::{DocsReconciliationResult, DocsReconciliationService};
use crate::services::docs_trash::{
    DocsDeleteResult, DocsPurgeResult, DocsRestoreResult, DocsTrashEntrySummary,
    DocsTrashExportResult, DocsTrashService,
};
use crate::services::docs_watch::DocsWatcherService;

#[derive(Default)]
pub struct DocsWatcherState {
    service: Mutex<DocsWatcherService>,
}

impl DocsWatcherState {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, DocsWatcherService>, AppError> {
        self.service.lock().map_err(|_| {
            AppError::new(
                AppErrorCode::Watcher,
                "the Docs watcher state is unavailable",
            )
        })
    }
}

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

pub fn open_document(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
) -> Result<DocsEditorDocument, AppError> {
    DocsEditService::new(database).open(project_id, relative_path)
}

pub fn save_document(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
    side: &str,
    expected_hash: &str,
    source: &str,
) -> Result<DocsSaveResult, AppError> {
    let side = DocsActiveSide::parse(side)
        .ok_or_else(|| AppError::new(AppErrorCode::DocsEdit, "the active copy side is invalid"))?;
    DocsEditService::new(database).save(project_id, relative_path, side, expected_hash, source)
}

pub fn create_document(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
    source: &str,
) -> Result<DocsSaveResult, AppError> {
    DocsEditService::new(database).create_file(project_id, relative_path, source)
}

pub fn create_folder(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
) -> Result<DocsFolderResult, AppError> {
    DocsEditService::new(database).create_folder(project_id, relative_path)
}

pub fn reconcile(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsReconciliationResult, AppError> {
    DocsReconciliationService::new(database).reconcile(project_id)
}

pub fn propagate(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsPropagationReport, AppError> {
    DocsPropagationService::new(database).propagate(project_id)
}

pub fn list_conflicts(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<DocsConflictSummary>, AppError> {
    DocsPropagationService::new(database).list_conflicts(project_id)
}

pub fn recover_sync(database: &AppDatabase, project_id: &str) -> Result<(), AppError> {
    DocsPropagationService::new(database).recover(project_id)
}

pub fn conflict_detail(
    database: &AppDatabase,
    project_id: &str,
    conflict_id: &str,
) -> Result<DocsConflictDetail, AppError> {
    DocsConflictService::new(database).detail(project_id, conflict_id)
}

#[allow(clippy::too_many_arguments)]
pub fn resolve_conflict(
    database: &AppDatabase,
    project_id: &str,
    conflict_id: &str,
    action: &str,
    expected_repository_hash: Option<&str>,
    expected_backup_hash: Option<&str>,
    resolved_source: Option<&str>,
) -> Result<DocsConflictResolution, AppError> {
    let action = DocsConflictAction::parse(action)
        .ok_or_else(|| AppError::new(AppErrorCode::Conflict, "the conflict action is invalid"))?;
    DocsConflictService::new(database).resolve(
        project_id,
        conflict_id,
        action,
        expected_repository_hash,
        expected_backup_hash,
        resolved_source,
    )
}

pub fn list_recovery(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<DocsRecoveryOperation>, AppError> {
    DocsConflictService::new(database).recovery_operations(project_id)
}

pub fn discard_recovery(
    database: &AppDatabase,
    project_id: &str,
    operation_id: &str,
) -> Result<(), AppError> {
    DocsConflictService::new(database).discard_prepared(project_id, operation_id)
}

pub fn list_trash(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<DocsTrashEntrySummary>, AppError> {
    DocsTrashService::new(database).list(project_id)
}

pub fn delete_document(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
    expected_hash: Option<&str>,
) -> Result<DocsDeleteResult, AppError> {
    DocsTrashService::new(database).delete(project_id, relative_path, expected_hash)
}

pub fn restore_trash(
    database: &AppDatabase,
    project_id: &str,
    trash_id: &str,
) -> Result<DocsRestoreResult, AppError> {
    DocsTrashService::new(database).restore(project_id, trash_id)
}

pub fn export_trash(
    database: &AppDatabase,
    project_id: &str,
    trash_id: &str,
) -> Result<DocsTrashExportResult, AppError> {
    DocsTrashService::new(database).export(project_id, trash_id)
}

pub fn purge_trash(
    database: &AppDatabase,
    project_id: &str,
    trash_id: &str,
) -> Result<DocsPurgeResult, AppError> {
    DocsTrashService::new(database).purge(project_id, trash_id)
}

pub fn acknowledge_context(
    database: &AppDatabase,
    project_id: &str,
) -> Result<DocsReconciliationResult, AppError> {
    DocsReconciliationService::new(database).acknowledge_context(project_id)
}

pub fn list_attachments(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<AttachmentSummary>, AppError> {
    DocsAttachmentsService::new(database).list(project_id)
}

pub fn import_attachment(
    database: &AppDatabase,
    project_id: &str,
    source_path: &str,
    display_name: Option<&str>,
    redaction_confirmed: bool,
) -> Result<AttachmentImportOutcome, AppError> {
    DocsAttachmentsService::new(database).import_private(
        project_id,
        source_path,
        display_name,
        redaction_confirmed,
    )
}

pub fn register_shared_attachment(
    database: &AppDatabase,
    project_id: &str,
    relative_path: &str,
) -> Result<AttachmentSummary, AppError> {
    DocsAttachmentsService::new(database).register_shared(project_id, relative_path)
}

pub fn add_attachment_reference(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
    document_path: &str,
) -> Result<AttachmentReferenceResult, AppError> {
    DocsAttachmentsService::new(database).add_reference(project_id, attachment_id, document_path)
}

pub fn remove_attachment_reference(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
    document_path: &str,
) -> Result<AttachmentReferenceResult, AppError> {
    DocsAttachmentsService::new(database).remove_reference(project_id, attachment_id, document_path)
}

pub fn remove_attachment(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
) -> Result<AttachmentRemovalResult, AppError> {
    DocsAttachmentsService::new(database).remove_attachment(project_id, attachment_id)
}

pub fn quarantine_attachment(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
) -> Result<AttachmentQuarantineResult, AppError> {
    DocsAttachmentsService::new(database).quarantine(project_id, attachment_id)
}

pub fn purge_attachment(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
) -> Result<AttachmentPurgeResult, AppError> {
    DocsAttachmentsService::new(database).purge(project_id, attachment_id)
}

pub fn export_attachment(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
    destination_directory: &str,
) -> Result<AttachmentExportResult, AppError> {
    DocsAttachmentsService::new(database).export(project_id, attachment_id, destination_directory)
}

pub fn read_attachment(
    database: &AppDatabase,
    project_id: &str,
    attachment_id: &str,
) -> Result<crate::services::docs_attachments::AttachmentContent, AppError> {
    DocsAttachmentsService::new(database).read(project_id, attachment_id)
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

#[tauri::command]
pub fn docs_editor_open(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsEditorDocument, AppError> {
    open_document(database.inner(), &project_id.0, &relative_path.0)
}

#[tauri::command]
pub fn docs_editor_save(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    side: ContentFreeString,
    expected_hash: ContentFreeString,
    source: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsSaveResult, AppError> {
    save_document(
        database.inner(),
        &project_id.0,
        &relative_path.0,
        &side.0,
        &expected_hash.0,
        &source.0,
    )
}

#[tauri::command]
pub fn docs_file_create(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    source: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsSaveResult, AppError> {
    create_document(database.inner(), &project_id.0, &relative_path.0, &source.0)
}

#[tauri::command]
pub fn docs_folder_create(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsFolderResult, AppError> {
    create_folder(database.inner(), &project_id.0, &relative_path.0)
}

#[tauri::command]
pub fn docs_reconcile(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsReconciliationResult, AppError> {
    reconcile(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_watch_start(
    project_id: ContentFreeString,
    app: AppHandle,
    database: State<'_, AppDatabase>,
    watcher: State<'_, DocsWatcherState>,
) -> Result<(), AppError> {
    let target = DocsReconciliationService::new(database.inner()).watch_target(&project_id.0)?;
    let mut service = watcher.lock()?;
    let app = app.clone();
    let watched_project = project_id.0.clone();
    service.start(&watched_project, &target, move |event| {
        let _ = app.emit("docs-changed", event);
    })
}

#[tauri::command]
pub fn docs_watch_stop(watcher: State<'_, DocsWatcherState>) -> Result<(), AppError> {
    watcher.lock()?.stop();
    Ok(())
}

#[tauri::command]
pub fn docs_propagate(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsPropagationReport, AppError> {
    propagate(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_conflicts_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<DocsConflictSummary>, AppError> {
    list_conflicts(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_sync_recover(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    recover_sync(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_conflict_detail(
    project_id: ContentFreeString,
    conflict_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsConflictDetail, AppError> {
    conflict_detail(database.inner(), &project_id.0, &conflict_id.0)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn docs_conflict_resolve(
    project_id: ContentFreeString,
    conflict_id: ContentFreeString,
    action: ContentFreeString,
    expected_repository_hash: Option<String>,
    expected_backup_hash: Option<String>,
    resolved_source: Option<String>,
    database: State<'_, AppDatabase>,
) -> Result<DocsConflictResolution, AppError> {
    resolve_conflict(
        database.inner(),
        &project_id.0,
        &conflict_id.0,
        &action.0,
        expected_repository_hash.as_deref(),
        expected_backup_hash.as_deref(),
        resolved_source.as_deref(),
    )
}

#[tauri::command]
pub fn docs_recovery_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<DocsRecoveryOperation>, AppError> {
    list_recovery(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_recovery_discard(
    project_id: ContentFreeString,
    operation_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    discard_recovery(database.inner(), &project_id.0, &operation_id.0)
}

#[tauri::command]
pub fn docs_trash_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<DocsTrashEntrySummary>, AppError> {
    list_trash(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_file_delete(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    expected_hash: Option<String>,
    database: State<'_, AppDatabase>,
) -> Result<DocsDeleteResult, AppError> {
    delete_document(
        database.inner(),
        &project_id.0,
        &relative_path.0,
        expected_hash.as_deref(),
    )
}

#[tauri::command]
pub fn docs_trash_restore(
    project_id: ContentFreeString,
    trash_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsRestoreResult, AppError> {
    restore_trash(database.inner(), &project_id.0, &trash_id.0)
}

#[tauri::command]
pub fn docs_trash_export(
    project_id: ContentFreeString,
    trash_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsTrashExportResult, AppError> {
    export_trash(database.inner(), &project_id.0, &trash_id.0)
}

#[tauri::command]
pub fn docs_trash_purge(
    project_id: ContentFreeString,
    trash_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsPurgeResult, AppError> {
    purge_trash(database.inner(), &project_id.0, &trash_id.0)
}

#[tauri::command]
pub fn docs_context_acknowledge(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<DocsReconciliationResult, AppError> {
    acknowledge_context(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_attachments_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<AttachmentSummary>, AppError> {
    list_attachments(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn docs_attachment_import(
    project_id: ContentFreeString,
    source_path: ContentFreeString,
    display_name: Option<String>,
    redaction_confirmed: bool,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentImportOutcome, AppError> {
    import_attachment(
        database.inner(),
        &project_id.0,
        &source_path.0,
        display_name.as_deref(),
        redaction_confirmed,
    )
}

#[tauri::command]
pub fn docs_attachment_shared_register(
    project_id: ContentFreeString,
    relative_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentSummary, AppError> {
    register_shared_attachment(database.inner(), &project_id.0, &relative_path.0)
}

#[tauri::command]
pub fn docs_attachment_reference_add(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    document_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentReferenceResult, AppError> {
    add_attachment_reference(
        database.inner(),
        &project_id.0,
        &attachment_id.0,
        &document_path.0,
    )
}

#[tauri::command]
pub fn docs_attachment_reference_remove(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    document_path: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentReferenceResult, AppError> {
    remove_attachment_reference(
        database.inner(),
        &project_id.0,
        &attachment_id.0,
        &document_path.0,
    )
}

#[tauri::command]
pub fn docs_attachment_remove(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentRemovalResult, AppError> {
    remove_attachment(database.inner(), &project_id.0, &attachment_id.0)
}

#[tauri::command]
pub fn docs_attachment_quarantine(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentQuarantineResult, AppError> {
    quarantine_attachment(database.inner(), &project_id.0, &attachment_id.0)
}

#[tauri::command]
pub fn docs_attachment_purge(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentPurgeResult, AppError> {
    purge_attachment(database.inner(), &project_id.0, &attachment_id.0)
}

#[tauri::command]
pub fn docs_attachment_export(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    destination_directory: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AttachmentExportResult, AppError> {
    export_attachment(
        database.inner(),
        &project_id.0,
        &attachment_id.0,
        &destination_directory.0,
    )
}

#[tauri::command]
pub fn docs_attachment_read(
    project_id: ContentFreeString,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<tauri::ipc::Response, AppError> {
    let content = read_attachment(database.inner(), &project_id.0, &attachment_id.0)?;
    Ok(tauri::ipc::Response::new(content.bytes))
}
