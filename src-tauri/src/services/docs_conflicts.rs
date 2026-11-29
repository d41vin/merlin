use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use uuid::Uuid;

use crate::db::conflicts::{SyncConflictRecord, SyncConflictRepository};
use crate::db::edits::DocsEditRepository;
use crate::db::projects::{DocsRootRecord, ProjectsRepository};
use crate::db::propagation::{SyncFinalization, SyncFinalizationRepository};
use crate::db::sync::{SyncOperation, SyncSide, SyncState};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::hash::{normalize_expected_hash, sha256_bytes, sha256_file};
use crate::filesystem::path::RegisteredRoot;
use crate::filesystem::sync::{SyncDocsContext, SyncOutcome, SyncRequest, SyncService, ZERO_HASH};
use crate::filesystem::{atomic, confined};
use crate::services::docs::{DocsEncoding, MAX_DOCUMENT_BYTES};
use crate::services::docs_propagation::{context_key, resolve_docs_sync_context, DocsSyncContext};
use crate::services::docs_reconciliation::{
    DocsContextStatus, DocsReconciliationService, DocsReconciliationStatus,
};
use crate::services::docs_versions::DocsVersionService;
use crate::services::projects::ProjectService;

const CONFLICT_STAGING_PREFIX: &str = ".merlin-resolution-";
const CONFLICT_STAGING_SUFFIX: &str = ".staged";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocsConflictAction {
    KeepRepository,
    KeepBackup,
    SaveBoth,
    ResolvedContent,
}

impl DocsConflictAction {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "keep_repository" => Some(Self::KeepRepository),
            "keep_backup" => Some(Self::KeepBackup),
            "save_both" => Some(Self::SaveBoth),
            "resolved_content" => Some(Self::ResolvedContent),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::KeepRepository => "keep_repository",
            Self::KeepBackup => "keep_backup",
            Self::SaveBoth => "save_both",
            Self::ResolvedContent => "resolved_content",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsConflictVersion {
    pub side: String,
    pub present: bool,
    pub matches_conflict: bool,
    pub content_hash: Option<String>,
    pub size_bytes: Option<u64>,
    pub encoding: Option<DocsEncoding>,
    pub source: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsConflictDetail {
    pub id: String,
    pub relative_path: String,
    pub status: String,
    pub repository_hash: Option<String>,
    pub backup_hash: Option<String>,
    pub base_hash: Option<String>,
    pub repository_head: Option<String>,
    pub repository_branch: Option<String>,
    pub created_at: String,
    pub current_head: Option<String>,
    pub current_branch: Option<String>,
    pub current_context_status: DocsContextStatus,
    pub docs_root_available: bool,
    pub context_matches: bool,
    pub recovery_required: bool,
    pub context_reason: Option<String>,
    pub repository: DocsConflictVersion,
    pub backup: DocsConflictVersion,
    pub base: DocsConflictVersion,
    pub available_actions: Vec<DocsConflictAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsConflictResolution {
    pub conflict_id: String,
    pub relative_path: String,
    pub action: DocsConflictAction,
    pub resolved_hash: String,
    pub saved_path: Option<String>,
    pub baseline_advanced: bool,
    pub resolved_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsRecoveryOperation {
    pub operation_id: String,
    pub relative_path: Option<String>,
    pub state: String,
    pub operation_kind: String,
    pub source_side: String,
    pub destination_side: String,
    pub recovery_detail: Option<String>,
    pub explanation: String,
    pub snapshot_available: bool,
    pub staging_available: bool,
    pub can_retry: bool,
    pub can_discard: bool,
    pub updated_at: String,
}

pub struct DocsConflictService<'a> {
    database: &'a AppDatabase,
    projects: ProjectService<'a>,
    project_records: ProjectsRepository<'a>,
    conflicts: SyncConflictRepository<'a>,
    edits: DocsEditRepository<'a>,
    versions: DocsVersionService<'a>,
    finalization: SyncFinalizationRepository<'a>,
}

impl<'a> DocsConflictService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            projects: ProjectService::new(database),
            project_records: ProjectsRepository::new(database),
            conflicts: SyncConflictRepository::new(database),
            edits: DocsEditRepository::new(database),
            versions: DocsVersionService::new(database),
            finalization: SyncFinalizationRepository::new(database),
        }
    }

    pub fn detail(
        &self,
        project_id: &str,
        conflict_id: &str,
    ) -> Result<DocsConflictDetail, AppError> {
        self.projects.get_project(project_id)?;
        let docs_root = self.docs_root(project_id)?;
        let conflict = self
            .conflicts
            .get_open(project_id, &docs_root.id, conflict_id)?
            .ok_or_else(|| conflict_error("the conflict is no longer open"))?;
        let status = self.status(project_id)?;
        let context = resolve_docs_sync_context(self.database, project_id)?;

        let (repository, backup) = match context.as_ref() {
            Some(context) => (
                read_side(
                    &context.repository_root,
                    &conflict.relative_path,
                    conflict.repository_hash.as_deref(),
                    "repository",
                ),
                read_side(
                    &context.backup_root,
                    &conflict.relative_path,
                    conflict.backup_hash.as_deref(),
                    "backup",
                ),
            ),
            None => (
                unavailable_version(
                    "repository",
                    conflict.repository_hash.as_deref(),
                    "the repository Docs root or enrolled backup is unavailable",
                ),
                unavailable_version(
                    "backup",
                    conflict.backup_hash.as_deref(),
                    "the repository Docs root or enrolled backup is unavailable",
                ),
            ),
        };

        let context_matches = conflict_context_matches(&conflict, &status);
        let recovery_required =
            self.recovery_required_for_path(project_id, &docs_root.id, &conflict.relative_path)?;
        let context_reason = if !status.docs_root_available {
            Some(
                "The Docs root is unavailable. Review is read-only until it is reachable again."
                    .to_owned(),
            )
        } else if recovery_required {
            Some(
                "This file has a recovery-required operation. Review the recovery state and check \
                 changes before resolving the conflict."
                    .to_owned(),
            )
        } else if context.is_none() {
            Some(
                "A repository Docs root and enrolled Project Store backup are required to resolve a \
                 conflict."
                    .to_owned(),
            )
        } else if !context_matches {
            Some(
                "Repository HEAD or branch context changed after this conflict was recorded. \
                 Review the conflict again before choosing a resolution."
                    .to_owned(),
            )
        } else {
            None
        };

        let base = self.base_version(
            project_id,
            &docs_root,
            &conflict,
            context.as_ref(),
            &repository,
            &backup,
        )?;

        let both_sides_match = repository.matches_conflict && backup.matches_conflict;
        let mut available_actions = Vec::new();
        if context_matches && context.is_some() && !recovery_required {
            if repository.matches_conflict && conflict.repository_hash.is_some() {
                available_actions.push(DocsConflictAction::KeepRepository);
            }
            if backup.matches_conflict && conflict.backup_hash.is_some() {
                available_actions.push(DocsConflictAction::KeepBackup);
            }
            if both_sides_match
                && conflict.repository_hash.is_some()
                && conflict.backup_hash.is_some()
            {
                available_actions.push(DocsConflictAction::SaveBoth);
                if repository.source.is_some() && backup.source.is_some() {
                    available_actions.push(DocsConflictAction::ResolvedContent);
                }
            }
        }

        Ok(DocsConflictDetail {
            id: conflict.id,
            relative_path: conflict.relative_path,
            status: conflict.status,
            repository_hash: conflict.repository_hash,
            backup_hash: conflict.backup_hash,
            base_hash: conflict.base_hash.clone(),
            repository_head: conflict.repository_head,
            repository_branch: conflict.repository_branch,
            created_at: conflict.created_at,
            current_head: status.current_head,
            current_branch: status.current_branch,
            current_context_status: status.context_status,
            docs_root_available: status.docs_root_available,
            context_matches,
            recovery_required,
            context_reason,
            repository,
            backup,
            base,
            available_actions,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &self,
        project_id: &str,
        conflict_id: &str,
        action: DocsConflictAction,
        expected_repository_hash: Option<&str>,
        expected_backup_hash: Option<&str>,
        resolved_source: Option<&str>,
    ) -> Result<DocsConflictResolution, AppError> {
        let docs_root = self.docs_root(project_id)?;
        let conflict = self
            .conflicts
            .get_open(project_id, &docs_root.id, conflict_id)?
            .ok_or_else(|| conflict_error("the conflict is no longer open"))?;
        validate_expected_hashes(&conflict, expected_repository_hash, expected_backup_hash)?;

        let status = self.status(project_id)?;
        if !status.docs_root_available {
            return Err(conflict_error(
                "the Docs root is unavailable; no copy was changed",
            ));
        }
        if status.context_paused || !conflict_context_matches(&conflict, &status) {
            return Err(conflict_error(
                "repository HEAD or branch context changed; review the conflict again before resolving",
            ));
        }
        let context = resolve_docs_sync_context(self.database, project_id)?.ok_or_else(|| {
            conflict_error(
                "a repository Docs root and enrolled Project Store backup are required to resolve a conflict",
            )
        })?;
        if self.recovery_required_for_path(
            project_id,
            &context.docs_root_id,
            &conflict.relative_path,
        )? {
            return Err(conflict_error(
                "this file has a recovery-required operation; review the recovery state before resolving",
            ));
        }
        let current_context = context_key(&status)?;
        self.recover_operations(&context, &current_context)?;
        if self
            .conflicts
            .get_open(project_id, &context.docs_root_id, conflict_id)?
            .is_none()
        {
            return Err(conflict_error(
                "recovery resolved this conflict; review the current Docs state",
            ));
        }

        let repository = live_side(
            &context.repository_root,
            &conflict.relative_path,
            conflict.repository_hash.as_deref(),
            "repository",
        )?;
        let backup = live_side(
            &context.backup_root,
            &conflict.relative_path,
            conflict.backup_hash.as_deref(),
            "backup",
        )?;

        self.checkpoint_side(&context, &conflict.relative_path, &repository, "repository")?;
        self.checkpoint_side(&context, &conflict.relative_path, &backup, "backup")?;

        let timestamp = utc_timestamp()?;
        let mut saved_path = None;
        let (resolved_hash, operation_id) = match action {
            DocsConflictAction::KeepRepository => {
                let source_hash = conflict
                    .repository_hash
                    .as_deref()
                    .ok_or_else(|| conflict_error("the repository version is not available"))?;
                let operation = self.propagate_side(
                    &context,
                    &conflict,
                    Direction::ToBackup,
                    source_hash,
                    &current_context,
                )?;
                (
                    operation.intended_result_hash.clone(),
                    Some(operation.operation_id),
                )
            }
            DocsConflictAction::KeepBackup => {
                let source_hash = conflict
                    .backup_hash
                    .as_deref()
                    .ok_or_else(|| conflict_error("the backup version is not available"))?;
                let operation = self.propagate_side(
                    &context,
                    &conflict,
                    Direction::ToRepository,
                    source_hash,
                    &current_context,
                )?;
                (
                    operation.intended_result_hash.clone(),
                    Some(operation.operation_id),
                )
            }
            DocsConflictAction::SaveBoth => {
                let backup_hash = conflict
                    .backup_hash
                    .as_deref()
                    .ok_or_else(|| conflict_error("the backup version is not available"))?;
                let repository_hash = conflict
                    .repository_hash
                    .as_deref()
                    .ok_or_else(|| conflict_error("the repository version is not available"))?;
                saved_path = Some(self.preserve_backup_copy(
                    &context,
                    &conflict.relative_path,
                    backup_hash,
                )?);
                let operation = self.propagate_side(
                    &context,
                    &conflict,
                    Direction::ToBackup,
                    repository_hash,
                    &current_context,
                )?;
                (
                    operation.intended_result_hash.clone(),
                    Some(operation.operation_id),
                )
            }
            DocsConflictAction::ResolvedContent => {
                let resolved_source = resolved_source.ok_or_else(|| {
                    conflict_error("resolved content is required for this action")
                })?;
                let bytes = resolved_source.as_bytes();
                if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
                    return Err(conflict_error(
                        "resolved content exceeds the supported document size",
                    ));
                }
                let resolved_hash = sha256_bytes(bytes);
                if conflict.repository_hash.as_deref() == Some(resolved_hash.as_str()) {
                    let operation = self.propagate_side(
                        &context,
                        &conflict,
                        Direction::ToBackup,
                        &resolved_hash,
                        &current_context,
                    )?;
                    (
                        operation.intended_result_hash.clone(),
                        Some(operation.operation_id),
                    )
                } else if conflict.backup_hash.as_deref() == Some(resolved_hash.as_str()) {
                    let operation = self.propagate_side(
                        &context,
                        &conflict,
                        Direction::ToRepository,
                        &resolved_hash,
                        &current_context,
                    )?;
                    (
                        operation.intended_result_hash.clone(),
                        Some(operation.operation_id),
                    )
                } else {
                    self.write_resolved_backup(
                        &context,
                        &conflict.relative_path,
                        &resolved_hash,
                        bytes,
                    )?;
                    let operation = self.propagate_side(
                        &context,
                        &conflict,
                        Direction::ToRepository,
                        &resolved_hash,
                        &current_context,
                    )?;
                    (
                        operation.intended_result_hash.clone(),
                        Some(operation.operation_id),
                    )
                }
            }
        };

        self.finalize(
            &context,
            &status,
            &conflict.relative_path,
            &resolved_hash,
            operation_id.as_deref(),
            &timestamp,
        )?;
        self.conflicts.mark_resolved(
            &conflict.id,
            action.as_str(),
            Some(&resolved_hash),
            saved_path.as_deref(),
            "user",
            &timestamp,
        )?;
        let _ = DocsReconciliationService::new(self.database).reconcile(project_id);
        Ok(DocsConflictResolution {
            conflict_id: conflict.id,
            relative_path: conflict.relative_path,
            action,
            resolved_hash,
            saved_path,
            baseline_advanced: true,
            resolved_at: timestamp,
        })
    }

    pub fn recovery_operations(
        &self,
        project_id: &str,
    ) -> Result<Vec<DocsRecoveryOperation>, AppError> {
        let Some(docs_root) = self.project_records.get_docs_root(project_id)? else {
            return Ok(Vec::new());
        };
        let operations = self
            .database
            .list_incomplete_docs_operations(project_id, &docs_root.id)?;
        Ok(operations.iter().map(recovery_operation).collect())
    }

    /// Discards an unused prepared record after revalidating both copies. No file is changed.
    pub fn discard_prepared(&self, project_id: &str, operation_id: &str) -> Result<(), AppError> {
        let docs_root = self.docs_root(project_id)?;
        let operation = self
            .database
            .get_sync_operation(operation_id)?
            .ok_or_else(|| conflict_error("the recovery operation is unavailable"))?;
        if operation.project_id.as_deref() != Some(project_id)
            || operation.docs_root_id.as_deref() != Some(docs_root.id.as_str())
        {
            return Err(conflict_error("the recovery operation is unavailable"));
        }
        if operation.state != SyncState::Prepared {
            return Err(conflict_error(
                "only an unused prepared operation can be discarded",
            ));
        }
        if path_exists(&operation.staging_path) || path_exists(&operation.snapshot_path) {
            return Err(conflict_error(
                "the prepared operation has an unexpected staging or recovery file",
            ));
        }
        let context = resolve_docs_sync_context(self.database, project_id)?.ok_or_else(|| {
            conflict_error("the repository Docs root or enrolled backup is unavailable")
        })?;
        let (source_root, destination_root) = match operation.source_side {
            SyncSide::Repository => (&context.repository_root, &context.backup_root),
            SyncSide::Backup => (&context.backup_root, &context.repository_root),
        };
        let source = source_root
            .resolve_existing_file(&operation.source_path)
            .map_err(|_| conflict_error("the sync source changed; recheck the operation"))?;
        if sha256_file(&source)? != operation.expected_source_hash {
            return Err(conflict_error(
                "the sync source changed; the prepared operation was not discarded",
            ));
        }
        let destination = destination_root.resolve_existing_file(&operation.destination_path);
        match (operation.destination_preexisted, destination.as_ref().ok()) {
            (true, Some(destination)) => {
                if sha256_file(destination)? != operation.expected_destination_hash {
                    return Err(conflict_error(
                        "the destination changed; the prepared operation was not discarded",
                    ));
                }
            }
            (false, None) => {}
            _ => {
                return Err(conflict_error(
                    "the destination changed; the prepared operation was not discarded",
                ));
            }
        }
        if !self.database.delete_prepared_sync_operation(operation_id)? {
            return Err(conflict_error(
                "the prepared operation is no longer discardable",
            ));
        }
        Ok(())
    }

    fn docs_root(&self, project_id: &str) -> Result<DocsRootRecord, AppError> {
        self.project_records
            .get_docs_root(project_id)?
            .ok_or_else(|| conflict_error("Docs root is not configured"))
    }

    fn recovery_required_for_path(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
    ) -> Result<bool, AppError> {
        Ok(self
            .database
            .list_incomplete_docs_operations(project_id, docs_root_id)?
            .iter()
            .any(|operation| {
                operation.state == SyncState::RecoveryRequired
                    && operation.relative_path.as_deref() == Some(relative_path)
            }))
    }

    fn status(&self, project_id: &str) -> Result<DocsReconciliationStatus, AppError> {
        Ok(DocsReconciliationService::new(self.database)
            .reconcile(project_id)?
            .status)
    }

    fn checkpoint_side(
        &self,
        context: &DocsSyncContext,
        relative_path: &str,
        side: &LiveSide,
        side_name: &str,
    ) -> Result<(), AppError> {
        let (Some(hash), Some(bytes)) = (side.hash.as_deref(), side.bytes.as_deref()) else {
            return Ok(());
        };
        let root = if side_name == "repository" {
            &context.repository_root
        } else {
            &context.backup_root
        };
        let _ = root.resolve_existing_file(Path::new(relative_path))?;
        self.versions.checkpoint(
            &context.project.id,
            &context.docs_root_id,
            &context.project_store_path,
            relative_path,
            side_name,
            hash,
            bytes,
            "checkpoint",
            &utc_timestamp()?,
        )?;
        Ok(())
    }

    fn propagate_side(
        &self,
        context: &DocsSyncContext,
        conflict: &SyncConflictRecord,
        direction: Direction,
        source_hash: &str,
        repository_context: &str,
    ) -> Result<SyncOperation, AppError> {
        let (source_root, destination_root, expected_destination) = match direction {
            Direction::ToBackup => (
                &context.repository_root,
                &context.backup_root,
                conflict.backup_hash.clone(),
            ),
            Direction::ToRepository => (
                &context.backup_root,
                &context.repository_root,
                conflict.repository_hash.clone(),
            ),
        };
        let destination_preexisted = expected_destination.is_some();
        let expected_destination = expected_destination.unwrap_or_else(|| ZERO_HASH.to_owned());
        let source_path = source_root
            .resolve_existing_file(Path::new(&conflict.relative_path))
            .map_err(|_| conflict_error("the source copy is unavailable; no file was changed"))?;
        let destination_path = if destination_preexisted {
            destination_root
                .resolve_existing_file(Path::new(&conflict.relative_path))
                .map_err(|_| {
                    conflict_error("the destination copy is unavailable; no file was changed")
                })?
        } else {
            let parent_parts: Vec<&str> = conflict.relative_path.split('/').collect();
            confined::ensure_directory_chain(
                destination_root.path(),
                &parent_parts[..parent_parts.len() - 1],
            )?;
            destination_root.resolve_new(Path::new(&conflict.relative_path))?
        };
        let operation_kind = if destination_preexisted {
            "propagate"
        } else {
            "create"
        };
        let request = SyncRequest {
            source_side: direction.source_side(),
            destination_side: direction.destination_side(),
            source_path,
            destination_path,
            baseline_hash: expected_destination.clone(),
            expected_source_hash: source_hash.to_owned(),
            expected_destination_hash: expected_destination,
            repository_context: repository_context.to_owned(),
            destination_preexisted,
            docs_context: Some(SyncDocsContext {
                project_id: context.project.id.clone(),
                docs_root_id: context.docs_root_id.clone(),
                relative_path: conflict.relative_path.clone(),
                operation_kind: operation_kind.to_owned(),
            }),
        };
        let sync = SyncService::new(self.database, source_root.clone(), destination_root.clone());
        let report = sync.execute(&request, None)?;
        match report.outcome {
            SyncOutcome::Committed => Ok(report.operation),
            SyncOutcome::RecoveryRequired => Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "resolution paused because a copy changed; both copies are preserved",
            )),
            SyncOutcome::Interrupted(_) => Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "resolution was interrupted; both copies are preserved",
            )),
        }
    }

    fn write_resolved_backup(
        &self,
        context: &DocsSyncContext,
        relative_path: &str,
        resolved_hash: &str,
        bytes: &[u8],
    ) -> Result<(), AppError> {
        let destination = context
            .backup_root
            .resolve_existing_file(Path::new(relative_path))
            .map_err(|_| conflict_error("the backup copy is unavailable; no file was changed"))?;
        let staging = confined::stage_bytes(&destination, bytes)?;
        if let Err(error) = crate::filesystem::atomic::replace_file(&staging, &destination) {
            let _ = std::fs::remove_file(&staging);
            return Err(error);
        }
        if sha256_file(&destination)? != resolved_hash {
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the resolved backup copy did not verify; both copies are preserved",
            ));
        }
        Ok(())
    }

    fn preserve_backup_copy(
        &self,
        context: &DocsSyncContext,
        relative_path: &str,
        backup_hash: &str,
    ) -> Result<String, AppError> {
        let source = context
            .backup_root
            .resolve_existing_file(Path::new(relative_path))
            .map_err(|_| conflict_error("the backup copy is unavailable; no file was changed"))?;
        let mut attempt = 0;
        loop {
            let candidate = saved_copy_path(relative_path, backup_hash, attempt)?;
            let destination = match context.repository_root.resolve_new(Path::new(&candidate)) {
                Ok(destination) => destination,
                Err(error) if error.code == AppErrorCode::Conflict => {
                    attempt += 1;
                    if attempt > 20 {
                        return Err(conflict_error(
                            "a unique preserved copy path could not be found; no file was changed",
                        ));
                    }
                    continue;
                }
                Err(_) => {
                    return Err(conflict_error(
                        "a preserved copy path could not be resolved; no file was changed",
                    ));
                }
            };
            let staging = stage_copy(&source, &destination)?;
            match atomic::publish_new_file(&staging, &destination) {
                Ok(()) => {
                    if sha256_file(&destination)? != backup_hash {
                        return Err(AppError::new(
                            AppErrorCode::RecoveryRequired,
                            "the preserved backup copy did not verify; both copies are preserved",
                        ));
                    }
                    return Ok(candidate);
                }
                Err(error) => {
                    let _ = std::fs::remove_file(&staging);
                    if path_exists(&destination) {
                        attempt += 1;
                        if attempt > 20 {
                            return Err(conflict_error(
                                "a unique preserved copy path could not be found; no file was changed",
                            ));
                        }
                        continue;
                    }
                    return Err(error);
                }
            }
        }
    }

    fn finalize(
        &self,
        context: &DocsSyncContext,
        status: &DocsReconciliationStatus,
        relative_path: &str,
        result_hash: &str,
        operation_id: Option<&str>,
        timestamp: &str,
    ) -> Result<(), AppError> {
        let repository_path = context
            .repository_root
            .resolve_existing_file(Path::new(relative_path))?;
        let backup_path = context
            .backup_root
            .resolve_existing_file(Path::new(relative_path))?;
        let repository_metadata = std::fs::metadata(&repository_path).ok();
        let backup_metadata = std::fs::metadata(&backup_path).ok();
        self.finalization.finalize(&SyncFinalization {
            operation_id: operation_id.map(str::to_owned),
            project_id: context.project.id.clone(),
            docs_root_id: context.docs_root_id.clone(),
            relative_path: relative_path.to_owned(),
            result_hash: result_hash.to_owned(),
            repository_size: repository_metadata.as_ref().map(std::fs::Metadata::len),
            repository_modified_at: repository_metadata.as_ref().and_then(modified_at),
            backup_size: backup_metadata
                .as_ref()
                .map(std::fs::Metadata::len)
                .unwrap_or(0),
            repository_head: status.current_head.clone(),
            repository_branch: status.current_branch.clone(),
            timestamp: timestamp.to_owned(),
        })
    }

    fn recover_operations(
        &self,
        context: &DocsSyncContext,
        repository_context: &str,
    ) -> Result<(), AppError> {
        let operations = self
            .database
            .list_incomplete_docs_operations(&context.project.id, &context.docs_root_id)?;
        for operation in operations {
            if operation.state == SyncState::RecoveryRequired {
                continue;
            }
            let sync = if operation.source_side == SyncSide::Repository {
                SyncService::new(
                    self.database,
                    context.repository_root.clone(),
                    context.backup_root.clone(),
                )
            } else {
                SyncService::new(
                    self.database,
                    context.backup_root.clone(),
                    context.repository_root.clone(),
                )
            };
            let report = sync.recover(&operation.operation_id, repository_context)?;
            if report.outcome == SyncOutcome::Committed {
                let relative_path = operation
                    .relative_path
                    .clone()
                    .ok_or_else(|| conflict_error("a sync operation lacks its file identity"))?;
                let status = self.status(&context.project.id)?;
                self.finalize(
                    context,
                    &status,
                    &relative_path,
                    &report.operation.intended_result_hash,
                    Some(&report.operation.operation_id),
                    &utc_timestamp()?,
                )?;
            }
        }
        Ok(())
    }

    fn base_version(
        &self,
        project_id: &str,
        docs_root: &DocsRootRecord,
        conflict: &SyncConflictRecord,
        context: Option<&DocsSyncContext>,
        repository: &DocsConflictVersion,
        backup: &DocsConflictVersion,
    ) -> Result<DocsConflictVersion, AppError> {
        let Some(base_hash) = conflict.base_hash.as_deref() else {
            return Ok(unavailable_version(
                "base",
                None,
                "No last-synced base version exists for this file.",
            ));
        };
        if repository.content_hash.as_deref() == Some(base_hash) {
            return Ok(version_from("base", repository));
        }
        if backup.content_hash.as_deref() == Some(base_hash) {
            return Ok(version_from("base", backup));
        }
        let Some(context) = context else {
            return Ok(unavailable_version(
                "base",
                Some(base_hash),
                "The base version is not available while the Docs root or backup is unavailable.",
            ));
        };
        for side in ["repository", "backup"] {
            let versions = self.edits.list_versions(
                project_id,
                &docs_root.id,
                &conflict.relative_path,
                side,
            )?;
            if let Some(version) = versions
                .iter()
                .find(|version| version.content_hash == base_hash)
            {
                if let Some(source) = read_version_source(
                    &context.project_store_path,
                    &version.storage_reference,
                    base_hash,
                )? {
                    return Ok(DocsConflictVersion {
                        side: "base".to_owned(),
                        present: true,
                        matches_conflict: true,
                        content_hash: Some(base_hash.to_owned()),
                        size_bytes: Some(u64::try_from(version.size_bytes).unwrap_or(0)),
                        encoding: Some(DocsEncoding::Utf8),
                        source: Some(source),
                        reason: None,
                    });
                }
            }
        }
        Ok(unavailable_version(
            "base",
            Some(base_hash),
            "The base version content is not retained; its hash is recorded.",
        ))
    }
}

struct LiveSide {
    hash: Option<String>,
    bytes: Option<Vec<u8>>,
}

fn live_side(
    root: &RegisteredRoot,
    relative_path: &str,
    expected_hash: Option<&str>,
    side: &str,
) -> Result<LiveSide, AppError> {
    let path = match root.resolve_existing_file(Path::new(relative_path)) {
        Ok(path) => path,
        Err(error) if error.code == AppErrorCode::PathUnavailable => {
            if expected_hash.is_some() {
                return Err(conflict_error(
                    "a conflict copy is no longer present; review the conflict again",
                ));
            }
            return Ok(LiveSide {
                hash: None,
                bytes: None,
            });
        }
        Err(error) => return Err(error),
    };
    let metadata = std::fs::metadata(&path)
        .map_err(|_| conflict_error("a conflict copy could not be inspected"))?;
    if !metadata.is_file() {
        return Err(conflict_error("a conflict copy is not a regular file"));
    }
    let hash = sha256_file(&path)?;
    if Some(hash.as_str()) != expected_hash {
        return Err(conflict_error(if side == "repository" {
            "the repository copy changed; review the conflict again"
        } else {
            "the backup copy changed; review the conflict again"
        }));
    }
    let bytes = if metadata.len() <= MAX_DOCUMENT_BYTES {
        read_limited(&path).ok()
    } else {
        None
    };
    Ok(LiveSide {
        hash: Some(hash),
        bytes,
    })
}

fn read_side(
    root: &RegisteredRoot,
    relative_path: &str,
    expected_hash: Option<&str>,
    side: &str,
) -> DocsConflictVersion {
    let path = match confined::confined_regular_file(root, relative_path) {
        Ok(path) => path,
        Err(_) => {
            return DocsConflictVersion {
                side: side.to_owned(),
                present: false,
                matches_conflict: expected_hash.is_none(),
                content_hash: None,
                size_bytes: None,
                encoding: None,
                source: None,
                reason: Some(if expected_hash.is_some() {
                    "This copy is missing or is not a plain file.".to_owned()
                } else {
                    "This copy was absent when the conflict was recorded.".to_owned()
                }),
            };
        }
    };
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => metadata,
        _ => {
            return DocsConflictVersion {
                side: side.to_owned(),
                present: false,
                matches_conflict: expected_hash.is_none(),
                content_hash: None,
                size_bytes: None,
                encoding: None,
                source: None,
                reason: Some("This copy is not an available regular file.".to_owned()),
            };
        }
    };
    let size_bytes = Some(metadata.len());
    if metadata.len() > MAX_DOCUMENT_BYTES {
        return DocsConflictVersion {
            side: side.to_owned(),
            present: true,
            matches_conflict: false,
            content_hash: None,
            size_bytes,
            encoding: None,
            source: None,
            reason: Some(
                "This copy is larger than the 2 MiB conflict review limit. Merlin does not read or \
                 truncate it."
                    .to_owned(),
            ),
        };
    }
    let bytes = match read_limited(&path) {
        Ok(bytes) => bytes,
        Err(_) => {
            return DocsConflictVersion {
                side: side.to_owned(),
                present: true,
                matches_conflict: false,
                content_hash: None,
                size_bytes,
                encoding: Some(DocsEncoding::Unreadable),
                source: None,
                reason: Some("This copy could not be read.".to_owned()),
            };
        }
    };
    let content_hash = sha256_bytes(&bytes);
    let matches_conflict = match expected_hash {
        Some(expected) => content_hash == expected,
        None => false,
    };
    let encoding = if is_utf8_bom(&bytes) {
        DocsEncoding::Utf8Bom
    } else {
        DocsEncoding::Utf8
    };
    match String::from_utf8(bytes) {
        Ok(source) => DocsConflictVersion {
            side: side.to_owned(),
            present: true,
            matches_conflict,
            content_hash: Some(content_hash),
            size_bytes,
            encoding: Some(encoding),
            source: Some(source),
            reason: if matches_conflict {
                None
            } else {
                Some("This copy changed after the conflict was recorded.".to_owned())
            },
        },
        Err(_) => DocsConflictVersion {
            side: side.to_owned(),
            present: true,
            matches_conflict,
            content_hash: Some(content_hash),
            size_bytes,
            encoding: Some(DocsEncoding::Unsupported),
            source: None,
            reason: Some(
                "This copy is not valid UTF-8. Merlin does not guess an encoding or rewrite it."
                    .to_owned(),
            ),
        },
    }
}

fn unavailable_version(side: &str, hash: Option<&str>, reason: &str) -> DocsConflictVersion {
    DocsConflictVersion {
        side: side.to_owned(),
        present: false,
        matches_conflict: false,
        content_hash: hash.map(str::to_owned),
        size_bytes: None,
        encoding: None,
        source: None,
        reason: Some(reason.to_owned()),
    }
}

fn version_from(side: &str, version: &DocsConflictVersion) -> DocsConflictVersion {
    DocsConflictVersion {
        side: side.to_owned(),
        present: version.present,
        matches_conflict: true,
        content_hash: version.content_hash.clone(),
        size_bytes: version.size_bytes,
        encoding: version.encoding,
        source: version.source.clone(),
        reason: None,
    }
}

fn conflict_context_matches(
    conflict: &SyncConflictRecord,
    status: &DocsReconciliationStatus,
) -> bool {
    status.docs_root_available
        && !status.context_paused
        && conflict.repository_head == status.current_head
        && conflict.repository_branch == status.current_branch
        && status.current_head.is_some()
}

fn validate_expected_hashes(
    conflict: &SyncConflictRecord,
    expected_repository_hash: Option<&str>,
    expected_backup_hash: Option<&str>,
) -> Result<(), AppError> {
    let repository = normalize_optional_hash(expected_repository_hash)?;
    let backup = normalize_optional_hash(expected_backup_hash)?;
    if repository != conflict.repository_hash || backup != conflict.backup_hash {
        return Err(conflict_error(
            "the conflict changed; review it again before resolving",
        ));
    }
    Ok(())
}

fn normalize_optional_hash(value: Option<&str>) -> Result<Option<String>, AppError> {
    value.map(normalize_expected_hash).transpose()
}

fn saved_copy_path(
    relative_path: &str,
    backup_hash: &str,
    attempt: usize,
) -> Result<String, AppError> {
    let path = Path::new(relative_path);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| conflict_error("the file name is not valid Unicode"))?;
    let extension = path.extension().and_then(|value| value.to_str());
    let short = backup_hash.get(..8).unwrap_or(backup_hash);
    let suffix = if attempt == 0 {
        format!(" (backup conflict {short})")
    } else {
        format!(" (backup conflict {short} {attempt})")
    };
    let name = match extension {
        Some(extension) => format!("{stem}{suffix}.{extension}"),
        None => format!("{stem}{suffix}"),
    };
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let candidate = match parent {
        Some(parent) => format!("{}/{}", parent.to_string_lossy().replace('\\', "/"), name),
        None => name,
    };
    confined::normalize_relative_path(&candidate)
}

fn stage_copy(source: &Path, destination: &Path) -> Result<PathBuf, AppError> {
    let parent = destination
        .parent()
        .ok_or_else(|| conflict_error("the preserved copy has no parent directory"))?;
    let staging = parent.join(format!(
        "{CONFLICT_STAGING_PREFIX}{}{CONFLICT_STAGING_SUFFIX}",
        Uuid::new_v4()
    ));
    if let Err(error) = std::fs::copy(source, &staging) {
        let _ = std::fs::remove_file(&staging);
        return Err(AppError::io("stage a preserved conflict copy", &error));
    }
    Ok(staging)
}

fn read_limited(path: &Path) -> Result<Vec<u8>, AppError> {
    let file =
        std::fs::File::open(path).map_err(|error| AppError::io("read a conflict copy", &error))?;
    let mut reader = file.take(MAX_DOCUMENT_BYTES.saturating_add(1));
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| AppError::io("read a conflict copy", &error))?;
    if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(conflict_error("the conflict copy exceeds the review limit"));
    }
    Ok(bytes)
}

fn read_version_source(
    project_store: &Path,
    storage_reference: &str,
    expected_hash: &str,
) -> Result<Option<String>, AppError> {
    let relative = confined::normalize_relative_path(storage_reference)?;
    let store = std::fs::canonicalize(project_store)
        .map_err(|error| AppError::io("resolve the Project Store", &error))?;
    let path = std::fs::canonicalize(store.join(&relative)).ok();
    let Some(path) = path.filter(|path| path.starts_with(&store)) else {
        return Ok(None);
    };
    match std::fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() && metadata.len() <= MAX_DOCUMENT_BYTES => {}
        _ => return Ok(None),
    }
    if sha256_file(&path)? != expected_hash {
        return Ok(None);
    }
    let bytes = match read_limited(&path) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(None),
    };
    Ok(String::from_utf8(bytes).ok())
}

fn recovery_operation(operation: &SyncOperation) -> DocsRecoveryOperation {
    let explanation = match operation.state {
        SyncState::Prepared => {
            "No file write started. Merlin can discard this unused record and replan safely."
        }
        SyncState::Staged => {
            "A staged copy exists. Merlin revalidates both copies before using it."
        }
        SyncState::Replacing => {
            "Replacement intent is recorded. Merlin inspects the destination, staging file, and \
             recovery snapshot before continuing."
        }
        SyncState::Verified => {
            "The copy verified. Only the baseline commit is pending and can be retried."
        }
        SyncState::RecoveryRequired => {
            "Automatic propagation is paused for this file. Both copies and any recovery snapshot \
             are preserved; review conflicts and check changes before another write."
        }
        SyncState::Committed => "This operation is committed.",
    };
    DocsRecoveryOperation {
        operation_id: operation.operation_id.clone(),
        relative_path: operation.relative_path.clone(),
        state: operation.state.as_str().to_owned(),
        operation_kind: operation.operation_kind.clone(),
        source_side: operation.source_side.as_str().to_owned(),
        destination_side: operation.destination_side.as_str().to_owned(),
        recovery_detail: operation.recovery_detail.clone(),
        explanation: explanation.to_owned(),
        snapshot_available: path_exists(&operation.snapshot_path),
        staging_available: path_exists(&operation.staging_path),
        can_retry: matches!(
            operation.state,
            SyncState::Staged | SyncState::Replacing | SyncState::Verified
        ),
        can_discard: operation.state == SyncState::Prepared,
        updated_at: operation.updated_at.clone(),
    }
}

fn path_exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn is_utf8_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xEF, 0xBB, 0xBF])
}

fn modified_at(metadata: &std::fs::Metadata) -> Option<String> {
    use time::{format_description::well_known::Rfc3339, OffsetDateTime};
    metadata
        .modified()
        .ok()
        .map(OffsetDateTime::from)
        .and_then(|value| value.format(&Rfc3339).ok())
}

fn conflict_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::Conflict, message)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    ToBackup,
    ToRepository,
}

impl Direction {
    fn source_side(self) -> SyncSide {
        match self {
            Self::ToBackup => SyncSide::Repository,
            Self::ToRepository => SyncSide::Backup,
        }
    }

    fn destination_side(self) -> SyncSide {
        match self {
            Self::ToBackup => SyncSide::Backup,
            Self::ToRepository => SyncSide::Repository,
        }
    }
}
