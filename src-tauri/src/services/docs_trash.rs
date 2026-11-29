use std::path::{Path, PathBuf};

use serde::Serialize;
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};
use uuid::Uuid;

use crate::db::projects::{DocsRootRecord, ProjectsRepository};
use crate::db::propagation::{SyncFinalization, SyncFinalizationRepository};
use crate::db::trash::{DeletionTombstoneRecord, DocsTrashRepository, TrashEntryRecord};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::hash::{normalize_expected_hash, sha256_file};
use crate::filesystem::path::RegisteredRoot;
use crate::filesystem::{atomic, confined};
use crate::services::docs::{file_kind, DocsFileKind, MAX_DOCUMENT_BYTES};
use crate::services::docs_edit::DocsActiveSide;
use crate::services::docs_propagation::resolve_docs_sync_context;
use crate::services::docs_reconciliation::DocsReconciliationService;
use crate::services::docs_versions::DocsVersionService;
use crate::services::projects::{DocsRootKind, DocsRootStatus, ProjectService};

const TRASH_DIRECTORY: &str = "trash";
const EXPORTS_DIRECTORY: &str = "exports";
const RETENTION_DAYS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsTrashEntrySummary {
    pub id: String,
    pub relative_path: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub source_side: DocsActiveSide,
    pub deleted_at: String,
    pub purge_after: String,
    pub expired: bool,
    pub payload_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsDeleteResult {
    pub relative_path: String,
    pub trash: DocsTrashEntrySummary,
    pub removed_repository: bool,
    pub removed_backup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsRestoreResult {
    pub relative_path: String,
    pub content_hash: String,
    pub restored_sides: Vec<String>,
    pub baseline_advanced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsTrashExportResult {
    pub relative_path: String,
    pub export_path: String,
    pub content_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsPurgeResult {
    pub trash_id: String,
    pub relative_path: String,
    pub purged: bool,
}

pub struct DocsTrashService<'a> {
    database: &'a AppDatabase,
    projects: ProjectService<'a>,
    project_records: ProjectsRepository<'a>,
    trash: DocsTrashRepository<'a>,
    versions: DocsVersionService<'a>,
    finalization: SyncFinalizationRepository<'a>,
}

impl<'a> DocsTrashService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            projects: ProjectService::new(database),
            project_records: ProjectsRepository::new(database),
            trash: DocsTrashRepository::new(database),
            versions: DocsVersionService::new(database),
            finalization: SyncFinalizationRepository::new(database),
        }
    }

    pub fn list(&self, project_id: &str) -> Result<Vec<DocsTrashEntrySummary>, AppError> {
        let base = self.base_context(project_id)?;
        let entries = self.trash.list_available(project_id, &base.docs_root_id)?;
        entries
            .iter()
            .map(|entry| self.summary(&base.project_store_path, entry))
            .collect()
    }

    pub fn delete(
        &self,
        project_id: &str,
        relative_path: &str,
        expected_hash: Option<&str>,
    ) -> Result<DocsDeleteResult, AppError> {
        let relative_path = normalize_document_path(relative_path)?;
        let context = self.full_context(project_id)?;
        if self
            .trash
            .active_tombstone(project_id, &context.docs_root_id, &relative_path)?
            .is_some()
        {
            return Err(trash_error(
                "this document already has an active deletion record",
            ));
        }
        let repository = self.side(
            context.repository_root.as_ref(),
            &relative_path,
            DocsActiveSide::Repository,
        )?;
        let backup = self.side(
            context.backup_root.as_ref(),
            &relative_path,
            DocsActiveSide::Backup,
        )?;
        let store = self.side(
            context.store_root.as_ref(),
            &relative_path,
            DocsActiveSide::ProjectStore,
        )?;
        let live: Vec<&SideState> = [repository.as_ref(), backup.as_ref(), store.as_ref()]
            .into_iter()
            .flatten()
            .collect();
        if live.is_empty() {
            return Err(trash_error(
                "the document is not present in any active Docs copy",
            ));
        }
        if let Some(expected) = expected_hash {
            let expected = normalize_expected_hash(expected)?;
            if live.iter().any(|side| side.hash != expected) {
                return Err(trash_error(
                    "the document changed after it was opened; check changes before deleting",
                ));
            }
        }
        if let (Some(repository), Some(backup)) = (repository.as_ref(), backup.as_ref()) {
            if repository.hash != backup.hash {
                return Err(trash_error(
                    "the repository and backup copies diverge; resolve the conflict before deleting",
                ));
            }
        }
        let source = repository
            .as_ref()
            .or(backup.as_ref())
            .or(store.as_ref())
            .ok_or_else(|| trash_error("the document is not present in an active Docs copy"))?;

        let timestamp = utc_timestamp()?;
        let purge_after = retention_end(&timestamp)?;
        let trash_id = Uuid::new_v4().to_string();
        let tombstone_id = Uuid::new_v4().to_string();
        let trash_root = confined::ensure_directory_chain(
            &context.project_store_path,
            &[TRASH_DIRECTORY, &context.docs_root_id],
        )?;
        let payload_path = trash_root.join(&trash_id);
        let payload_reference = format!("{TRASH_DIRECTORY}/{}/{}", context.docs_root_id, trash_id);
        self.write_payload(source, &payload_path)?;

        self.checkpoint_side(&context, &relative_path, source)?;
        if let (Some(repository), Some(backup)) = (repository.as_ref(), backup.as_ref()) {
            if repository.hash == backup.hash {
                let other = if source.side == DocsActiveSide::Repository {
                    backup
                } else {
                    repository
                };
                self.checkpoint_side(&context, &relative_path, other)?;
            }
        }

        let tombstone = DeletionTombstoneRecord {
            id: tombstone_id,
            project_id: project_id.to_owned(),
            docs_root_id: context.docs_root_id.clone(),
            relative_path: relative_path.clone(),
            status: "active".to_owned(),
            reason: "explicit_delete".to_owned(),
            repository_head: context.repository_head.clone(),
            repository_branch: context.repository_branch.clone(),
            deleted_at: timestamp.clone(),
        };
        let entry = TrashEntryRecord {
            id: trash_id,
            project_id: project_id.to_owned(),
            docs_root_id: context.docs_root_id.clone(),
            relative_path: relative_path.clone(),
            payload_reference,
            content_hash: source.hash.clone(),
            size_bytes: i64::try_from(source.size).unwrap_or(i64::MAX),
            status: "available".to_owned(),
            source_side: source.side.as_str().to_owned(),
            deleted_at: timestamp,
            purge_after,
            restored_at: None,
            purged_at: None,
        };
        if let Err(error) = self.trash.insert(&tombstone, &entry) {
            let _ = std::fs::remove_file(&payload_path);
            return Err(error);
        }

        let mut removed_repository = false;
        let mut removed_backup = false;
        if let Some(repository) = repository.as_ref() {
            removed_repository = self.remove_side(repository)?;
        }
        if let Some(backup) = backup.as_ref() {
            removed_backup = self.remove_side(backup)?;
        }
        if let Some(store) = store.as_ref() {
            self.remove_side(store)?;
        }
        let _ = DocsReconciliationService::new(self.database).reconcile(project_id);
        Ok(DocsDeleteResult {
            relative_path,
            trash: self.summary(
                &context.project_store_path,
                &self.trash_required(project_id, &context.docs_root_id, &entry.id)?,
            )?,
            removed_repository,
            removed_backup,
        })
    }

    pub fn restore(&self, project_id: &str, trash_id: &str) -> Result<DocsRestoreResult, AppError> {
        let context = self.full_context(project_id)?;
        let entry = self
            .trash
            .get_available(project_id, &context.docs_root_id, trash_id)?
            .ok_or_else(|| trash_error("the trash entry is not available"))?;
        let tombstone = self
            .trash
            .active_tombstone(project_id, &context.docs_root_id, &entry.relative_path)?
            .ok_or_else(|| trash_error("the trash entry has no active tombstone"))?;
        let relative_path = normalize_document_path(&entry.relative_path)?;
        let payload = self.payload_path(&context.project_store_path, &entry)?;

        let mut targets: Vec<(&RegisteredRoot, DocsActiveSide)> = Vec::new();
        if let Some(root) = context.repository_root.as_ref() {
            targets.push((root, DocsActiveSide::Repository));
        }
        if let Some(root) = context.backup_root.as_ref() {
            targets.push((root, DocsActiveSide::Backup));
        }
        if let Some(root) = context.store_root.as_ref() {
            targets.push((root, DocsActiveSide::ProjectStore));
        }
        if targets.is_empty() {
            return Err(trash_error(
                "no active Docs copy is available to restore into",
            ));
        }

        let mut restored_sides = Vec::new();
        for (root, side) in &targets {
            let destination = confined::destination_in_root(root.path(), &relative_path)?;
            match std::fs::symlink_metadata(&destination) {
                Ok(metadata) if confined::is_link_like(&metadata) || !metadata.is_file() => {
                    return Err(trash_error(
                        "a restore destination is not a plain file; nothing was overwritten",
                    ));
                }
                Ok(_) => {
                    if sha256_file(&destination)? != entry.content_hash {
                        return Err(trash_error(
                            "a restore destination already exists with different content; nothing was overwritten",
                        ));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    return Err(trash_error(
                        "a restore destination could not be inspected; nothing was overwritten",
                    ));
                }
            }
            if !destination.exists() {
                let staging = stage_copy(&payload, &destination)?;
                match atomic::publish_new_file(&staging, &destination) {
                    Ok(()) => {}
                    Err(error) => {
                        let _ = std::fs::remove_file(&staging);
                        if sha256_file(&destination).ok().as_deref()
                            != Some(entry.content_hash.as_str())
                        {
                            return Err(error);
                        }
                    }
                }
                if sha256_file(&destination)? != entry.content_hash {
                    return Err(AppError::new(
                        AppErrorCode::RecoveryRequired,
                        "the restored copy did not verify; the trash entry was retained",
                    ));
                }
            }
            restored_sides.push(side.as_str().to_owned());
        }

        let repository_restored = restored_sides.iter().any(|side| side == "repository");
        let backup_restored = restored_sides.iter().any(|side| side == "backup");
        let mut baseline_advanced = false;
        if repository_restored && backup_restored {
            let repository = context
                .repository_root
                .as_ref()
                .ok_or_else(|| trash_error("the repository copy is unavailable"))?;
            let backup = context
                .backup_root
                .as_ref()
                .ok_or_else(|| trash_error("the backup copy is unavailable"))?;
            let repository_path = repository.resolve_existing_file(Path::new(&relative_path))?;
            let backup_path = backup.resolve_existing_file(Path::new(&relative_path))?;
            let repository_metadata = std::fs::metadata(&repository_path).ok();
            let backup_metadata = std::fs::metadata(&backup_path).ok();
            let timestamp = utc_timestamp()?;
            self.finalization.finalize(&SyncFinalization {
                operation_id: None,
                project_id: project_id.to_owned(),
                docs_root_id: context.docs_root_id.clone(),
                relative_path: relative_path.clone(),
                result_hash: entry.content_hash.clone(),
                repository_size: repository_metadata.as_ref().map(std::fs::Metadata::len),
                repository_modified_at: repository_metadata.as_ref().and_then(modified_at),
                backup_size: backup_metadata
                    .as_ref()
                    .map(std::fs::Metadata::len)
                    .unwrap_or(0),
                repository_head: context.repository_head.clone(),
                repository_branch: context.repository_branch.clone(),
                timestamp: timestamp.clone(),
            })?;
            baseline_advanced = true;
        }
        let timestamp = utc_timestamp()?;
        self.trash
            .mark_restored(&tombstone.id, &entry.id, &timestamp)?;
        let _ = std::fs::remove_file(&payload);
        let _ = DocsReconciliationService::new(self.database).reconcile(project_id);
        Ok(DocsRestoreResult {
            relative_path,
            content_hash: entry.content_hash,
            restored_sides,
            baseline_advanced,
        })
    }

    pub fn export(
        &self,
        project_id: &str,
        trash_id: &str,
    ) -> Result<DocsTrashExportResult, AppError> {
        let base = self.base_context(project_id)?;
        let entry = self
            .trash
            .get_available(project_id, &base.docs_root_id, trash_id)?
            .ok_or_else(|| trash_error("the trash entry is not available"))?;
        let payload = self.payload_path(&base.project_store_path, &entry)?;
        let export_root = confined::ensure_directory_chain(
            &base.project_store_path,
            &[EXPORTS_DIRECTORY, TRASH_DIRECTORY, &base.docs_root_id],
        )?;
        let export_path = unique_export_path(&export_root, &entry.relative_path, &entry.id)?;
        let staging = stage_copy(&payload, &export_path)?;
        if let Err(error) = atomic::publish_new_file(&staging, &export_path) {
            let _ = std::fs::remove_file(&staging);
            return Err(error);
        }
        if sha256_file(&export_path)? != entry.content_hash {
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the exported copy did not verify; the trash entry was retained",
            ));
        }
        Ok(DocsTrashExportResult {
            relative_path: entry.relative_path,
            export_path: export_path.to_string_lossy().into_owned(),
            content_hash: entry.content_hash,
        })
    }

    pub fn purge(&self, project_id: &str, trash_id: &str) -> Result<DocsPurgeResult, AppError> {
        let base = self.base_context(project_id)?;
        let entry = self
            .trash
            .get_available(project_id, &base.docs_root_id, trash_id)?
            .ok_or_else(|| trash_error("the trash entry is not available"))?;
        if self
            .trash
            .active_tombstone(project_id, &base.docs_root_id, &entry.relative_path)?
            .is_none()
        {
            return Err(trash_error("the trash entry has no active tombstone"));
        }
        let payload = self.payload_path(&base.project_store_path, &entry)?;
        std::fs::remove_file(&payload)
            .map_err(|error| AppError::io("remove a purged trash payload", &error))?;
        let timestamp = utc_timestamp()?;
        let tombstone = self
            .trash
            .active_tombstone(project_id, &base.docs_root_id, &entry.relative_path)?
            .ok_or_else(|| trash_error("the trash entry has no active tombstone"))?;
        self.trash
            .mark_purged(&tombstone.id, &entry.id, &timestamp)?;
        Ok(DocsPurgeResult {
            trash_id: entry.id,
            relative_path: entry.relative_path,
            purged: true,
        })
    }

    fn base_context(&self, project_id: &str) -> Result<BaseContext, AppError> {
        self.projects.get_project(project_id)?;
        let docs_root = self.docs_root(project_id)?;
        let kind = DocsRootKind::parse(&docs_root.root_kind).ok_or_else(AppError::database)?;
        let project_store_path =
            PathBuf::from(&self.projects.get_project(project_id)?.project_store_path);
        Ok(BaseContext {
            docs_root_id: docs_root.id,
            kind,
            project_store_path,
        })
    }

    fn full_context(&self, project_id: &str) -> Result<TrashContext, AppError> {
        let base = self.base_context(project_id)?;
        let project = self.projects.get_project(project_id)?;
        if base.kind == DocsRootKind::ProjectStore {
            let summary = project
                .docs_root
                .as_ref()
                .ok_or_else(|| trash_error("Docs root is not configured"))?;
            if !summary.available {
                return Err(trash_error("the Project Store Docs root is unavailable"));
            }
            let store_root = RegisteredRoot::register(Path::new(&summary.path))
                .map_err(|_| trash_error("the Project Store Docs root is unavailable"))?;
            return Ok(TrashContext {
                project_id: project_id.to_owned(),
                docs_root_id: base.docs_root_id,
                project_store_path: base.project_store_path,
                repository_root: None,
                backup_root: None,
                store_root: Some(store_root),
                repository_head: None,
                repository_branch: None,
            });
        }
        let sync = resolve_docs_sync_context(self.database, project_id)?.ok_or_else(|| {
            trash_error(
                "a repository Docs root and enrolled Project Store backup are required for deletion",
            )
        })?;
        let status = DocsReconciliationService::new(self.database)
            .reconcile(project_id)?
            .status;
        Ok(TrashContext {
            project_id: project_id.to_owned(),
            docs_root_id: sync.docs_root_id,
            project_store_path: sync.project_store_path,
            repository_root: Some(sync.repository_root),
            backup_root: Some(sync.backup_root),
            store_root: None,
            repository_head: status.current_head,
            repository_branch: status.current_branch,
        })
    }

    fn docs_root(&self, project_id: &str) -> Result<DocsRootRecord, AppError> {
        let docs_root = self
            .project_records
            .get_docs_root(project_id)?
            .ok_or_else(|| trash_error("Docs root is not configured"))?;
        let status = DocsRootStatus::parse(&docs_root.status).ok_or_else(AppError::database)?;
        if status != DocsRootStatus::Active {
            return Err(trash_error("Docs root is not configured"));
        }
        Ok(docs_root)
    }

    fn side(
        &self,
        root: Option<&RegisteredRoot>,
        relative_path: &str,
        side: DocsActiveSide,
    ) -> Result<Option<SideState>, AppError> {
        let Some(root) = root else {
            return Ok(None);
        };
        let path = match root.resolve_existing_file(Path::new(relative_path)) {
            Ok(path) => path,
            Err(error) if error.code == AppErrorCode::PathUnavailable => return Ok(None),
            Err(_) => {
                return Err(trash_error(
                    "a Docs copy could not be inspected for deletion",
                ))
            }
        };
        let metadata = std::fs::metadata(&path)
            .map_err(|_| trash_error("a Docs copy could not be inspected for deletion"))?;
        if !metadata.is_file() {
            return Err(trash_error("a Docs copy is not a plain file"));
        }
        Ok(Some(SideState {
            side,
            hash: sha256_file(&path)?,
            path,
            size: metadata.len(),
        }))
    }

    fn checkpoint_side(
        &self,
        context: &TrashContext,
        relative_path: &str,
        side: &SideState,
    ) -> Result<(), AppError> {
        if side.size > MAX_DOCUMENT_BYTES {
            return Ok(());
        }
        let bytes = std::fs::read(&side.path)
            .map_err(|error| AppError::io("read a deletion checkpoint", &error))?;
        self.versions.checkpoint(
            &context.project_id,
            &context.docs_root_id,
            &context.project_store_path,
            relative_path,
            side.side.as_str(),
            &side.hash,
            &bytes,
            "checkpoint",
            &utc_timestamp()?,
        )?;
        Ok(())
    }

    fn write_payload(&self, source: &SideState, payload_path: &Path) -> Result<(), AppError> {
        let staging = stage_copy(&source.path, payload_path)?;
        if sha256_file(&staging)? != source.hash || sha256_file(&source.path)? != source.hash {
            let _ = std::fs::remove_file(&staging);
            return Err(trash_error(
                "the document changed while preparing the trash copy; nothing was deleted",
            ));
        }
        if let Err(error) = atomic::publish_new_file(&staging, payload_path) {
            let _ = std::fs::remove_file(&staging);
            if sha256_file(payload_path).ok().as_deref() != Some(source.hash.as_str()) {
                return Err(error);
            }
        }
        if sha256_file(payload_path)? != source.hash {
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the trash copy did not verify; nothing was deleted",
            ));
        }
        Ok(())
    }

    fn remove_side(&self, side: &SideState) -> Result<bool, AppError> {
        match sha256_file(&side.path) {
            Ok(hash) if hash == side.hash => {}
            Ok(_) => {
                return Err(AppError::new(
                    AppErrorCode::RecoveryRequired,
                    "a Docs copy changed after the trash copy was written; it was preserved",
                ))
            }
            Err(error) if error.code == AppErrorCode::PathUnavailable => return Ok(false),
            Err(error) => return Err(error),
        }
        match std::fs::remove_file(&side.path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(AppError::io(
                "remove an explicitly deleted document",
                &error,
            )),
        }
    }

    fn payload_path(
        &self,
        project_store_path: &Path,
        entry: &TrashEntryRecord,
    ) -> Result<PathBuf, AppError> {
        let relative = confined::normalize_relative_path(&entry.payload_reference)?;
        let store = std::fs::canonicalize(project_store_path)
            .map_err(|error| AppError::io("resolve the Project Store", &error))?;
        let path = std::fs::canonicalize(store.join(&relative))
            .map_err(|_| trash_error("the trash payload is unavailable"))?;
        if !path.starts_with(&store) {
            return Err(trash_error(
                "the trash payload is outside the Project Store",
            ));
        }
        let metadata = std::fs::metadata(&path)
            .map_err(|_| trash_error("the trash payload is unavailable"))?;
        if !metadata.is_file() {
            return Err(trash_error("the trash payload is not a plain file"));
        }
        if sha256_file(&path)? != entry.content_hash {
            return Err(trash_error(
                "the trash payload changed; no restore, export, or purge was performed",
            ));
        }
        Ok(path)
    }

    fn payload_available(&self, project_store_path: &Path, reference: &str) -> bool {
        let Ok(relative) = confined::normalize_relative_path(reference) else {
            return false;
        };
        let Ok(store) = std::fs::canonicalize(project_store_path) else {
            return false;
        };
        std::fs::canonicalize(store.join(relative))
            .map(|path| path.starts_with(&store) && path.is_file())
            .unwrap_or(false)
    }

    fn summary(
        &self,
        project_store_path: &Path,
        entry: &TrashEntryRecord,
    ) -> Result<DocsTrashEntrySummary, AppError> {
        let source_side =
            DocsActiveSide::parse(&entry.source_side).ok_or_else(AppError::database)?;
        Ok(DocsTrashEntrySummary {
            id: entry.id.clone(),
            relative_path: entry.relative_path.clone(),
            content_hash: entry.content_hash.clone(),
            size_bytes: u64::try_from(entry.size_bytes).unwrap_or(0),
            source_side,
            deleted_at: entry.deleted_at.clone(),
            purge_after: entry.purge_after.clone(),
            expired: is_expired(&entry.purge_after),
            payload_available: self.payload_available(project_store_path, &entry.payload_reference),
        })
    }

    fn trash_required(
        &self,
        project_id: &str,
        docs_root_id: &str,
        trash_id: &str,
    ) -> Result<TrashEntryRecord, AppError> {
        self.trash
            .get_available(project_id, docs_root_id, trash_id)?
            .ok_or_else(|| trash_error("the trash entry is not available"))
    }
}

struct BaseContext {
    docs_root_id: String,
    kind: DocsRootKind,
    project_store_path: PathBuf,
}

struct TrashContext {
    project_id: String,
    docs_root_id: String,
    project_store_path: PathBuf,
    repository_root: Option<RegisteredRoot>,
    backup_root: Option<RegisteredRoot>,
    store_root: Option<RegisteredRoot>,
    repository_head: Option<String>,
    repository_branch: Option<String>,
}

struct SideState {
    side: DocsActiveSide,
    path: PathBuf,
    hash: String,
    size: u64,
}

fn normalize_document_path(value: &str) -> Result<String, AppError> {
    let normalized = confined::normalize_relative_path(value)?;
    if crate::filesystem::confined::is_internal_auxiliary_name(
        Path::new(&normalized)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default(),
    ) {
        return Err(trash_error(
            "internal Merlin recovery files cannot be deleted from Docs",
        ));
    }
    if !matches!(
        file_kind(&normalized),
        DocsFileKind::Markdown | DocsFileKind::Mdx
    ) {
        return Err(trash_error("only Markdown documents can be moved to Trash"));
    }
    Ok(normalized)
}

fn retention_end(timestamp: &str) -> Result<String, AppError> {
    let parsed = OffsetDateTime::parse(timestamp, &Rfc3339).map_err(|_| AppError::database())?;
    (parsed + Duration::days(RETENTION_DAYS))
        .format(&Rfc3339)
        .map_err(|_| AppError::database())
}

fn is_expired(purge_after: &str) -> bool {
    OffsetDateTime::parse(purge_after, &Rfc3339)
        .map(|value| value <= OffsetDateTime::now_utc())
        .unwrap_or(true)
}

fn stage_copy(source: &Path, destination: &Path) -> Result<PathBuf, AppError> {
    let parent = destination
        .parent()
        .ok_or_else(|| trash_error("a trash path has no parent directory"))?;
    let staging = parent.join(format!(".merlin-trash-{}.staged", Uuid::new_v4()));
    if let Err(error) = std::fs::copy(source, &staging) {
        let _ = std::fs::remove_file(&staging);
        return Err(AppError::io("stage a trash copy", &error));
    }
    Ok(staging)
}

fn unique_export_path(
    export_root: &Path,
    relative_path: &str,
    trash_id: &str,
) -> Result<PathBuf, AppError> {
    let path = Path::new(relative_path);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| trash_error("the trash file name is not valid Unicode"))?;
    let extension = path.extension().and_then(|value| value.to_str());
    let short = trash_id.get(..8).unwrap_or(trash_id);
    for attempt in 0..20 {
        let suffix = if attempt == 0 {
            format!(" (trash export {short})")
        } else {
            format!(" (trash export {short} {attempt})")
        };
        let name = match extension {
            Some(extension) => format!("{stem}{suffix}.{extension}"),
            None => format!("{stem}{suffix}"),
        };
        let candidate = export_root.join(name);
        if std::fs::symlink_metadata(&candidate).is_err() {
            return Ok(candidate);
        }
    }
    Err(trash_error("a unique trash export path could not be found"))
}

fn modified_at(metadata: &std::fs::Metadata) -> Option<String> {
    metadata
        .modified()
        .ok()
        .map(OffsetDateTime::from)
        .and_then(|value| value.format(&Rfc3339).ok())
}

fn trash_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::DocsEdit, message)
}
