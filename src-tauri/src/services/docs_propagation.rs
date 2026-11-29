use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::db::backups::{DocsBackupRepository, DocsBaselineRecord};
use crate::db::conflicts::{SyncConflictRecord, SyncConflictRepository};
use crate::db::projects::ProjectsRepository;
use crate::db::propagation::{SyncFinalization, SyncFinalizationRepository};
use crate::db::trash::DocsTrashRepository;
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::confined;
use crate::filesystem::hash::sha256_file;
use crate::filesystem::path::RegisteredRoot;
use crate::filesystem::sync::{
    InterruptionPoint, SyncDocsContext, SyncOutcome, SyncRequest, SyncService, ZERO_HASH,
};
use crate::services::docs::{
    file_kind, DocsFileKind, MAX_DOCUMENT_BYTES, MAX_MANIFEST_ENTRIES, MAX_SCAN_DEPTH,
};
use crate::services::docs_reconciliation::{
    DocsReconciliationResult, DocsReconciliationService, DocsReconciliationStatus,
};
use crate::services::docs_versions::DocsVersionService;
use crate::services::projects::{DocsRootKind, DocsRootStatus, ProjectService, ProjectSummary};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsConflictSummary {
    pub id: String,
    pub relative_path: String,
    pub repository_hash: Option<String>,
    pub backup_hash: Option<String>,
    pub base_hash: Option<String>,
    pub repository_head: Option<String>,
    pub repository_branch: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsPropagationReport {
    pub status: DocsReconciliationStatus,
    pub conflicts: Vec<DocsConflictSummary>,
    pub propagated_to_backup: usize,
    pub propagated_to_repository: usize,
    pub synchronized: usize,
    pub conflicts_created: usize,
    pub skipped_ambiguous: usize,
    pub failed: usize,
    pub paused: bool,
    pub paused_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocsPropagationOutcome {
    Completed(Box<DocsPropagationReport>),
    Interrupted(InterruptionPoint),
}

pub struct DocsPropagationService<'a> {
    database: &'a AppDatabase,
    backups: DocsBackupRepository<'a>,
    conflicts: SyncConflictRepository<'a>,
    trash: DocsTrashRepository<'a>,
    versions: DocsVersionService<'a>,
    finalization: SyncFinalizationRepository<'a>,
}

impl<'a> DocsPropagationService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            backups: DocsBackupRepository::new(database),
            conflicts: SyncConflictRepository::new(database),
            trash: DocsTrashRepository::new(database),
            versions: DocsVersionService::new(database),
            finalization: SyncFinalizationRepository::new(database),
        }
    }

    pub fn propagate(&self, project_id: &str) -> Result<DocsPropagationReport, AppError> {
        match self.propagate_with_interruption(project_id, None)? {
            DocsPropagationOutcome::Completed(report) => Ok(*report),
            DocsPropagationOutcome::Interrupted(_) => Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "propagation was interrupted before its baseline was finalized",
            )),
        }
    }

    pub fn propagate_with_interruption(
        &self,
        project_id: &str,
        interruption: Option<InterruptionPoint>,
    ) -> Result<DocsPropagationOutcome, AppError> {
        let reconciliation = DocsReconciliationService::new(self.database).reconcile(project_id)?;
        if !reconciliation.status.docs_root_available {
            return self.paused(project_id, reconciliation, "the Docs root is unavailable");
        }
        if reconciliation.status.context_paused {
            return self.paused(
                project_id,
                reconciliation,
                "repository HEAD/branch context is changed or unavailable",
            );
        }
        let Some(context) = self.try_resolve_context(project_id)? else {
            return self.paused(
                project_id,
                reconciliation,
                "a repository Docs root and enrolled Project Store backup are required for propagation",
            );
        };
        let sync_context = context_key(&reconciliation.status)?;
        self.recover_operations(&context, &sync_context)?;

        // Recovery and finalization may have changed files or baselines.
        let reconciliation = DocsReconciliationService::new(self.database).reconcile(project_id)?;
        if !reconciliation.status.docs_root_available || reconciliation.status.context_paused {
            return self.paused(
                project_id,
                reconciliation,
                "recovery left propagation paused for the current repository context",
            );
        }
        let sync_context = context_key(&reconciliation.status)?;
        let repo_files = scan_side(&context.repository_root)?;
        let backup_files = scan_side(&context.backup_root)?;
        let baselines = self
            .backups
            .list_baselines(project_id, &context.docs_root_id)?;
        let baseline_by_path: BTreeMap<&str, &DocsBaselineRecord> = baselines
            .iter()
            .map(|baseline| (baseline.relative_path.as_str(), baseline))
            .collect();
        let mut paths: BTreeSet<String> = repo_files.keys().cloned().collect();
        paths.extend(backup_files.keys().cloned());
        paths.extend(baseline_by_path.keys().map(|path| (*path).to_owned()));
        let tombstones: BTreeSet<String> = self
            .trash
            .list_active_paths(project_id, &context.docs_root_id)?
            .into_iter()
            .collect();

        let mut propagated_to_backup = 0;
        let mut propagated_to_repository = 0;
        let mut synchronized = 0;
        let mut conflicts_created = 0;
        let mut skipped_ambiguous = 0;
        let mut failed = 0;

        for relative_path in paths {
            if tombstones.contains(&relative_path) {
                continue;
            }
            let repo = repo_files.get(&relative_path);
            let backup = backup_files.get(&relative_path);
            let baseline = baseline_by_path.get(relative_path.as_str()).copied();
            let action = plan_action(repo, backup, baseline);
            match action {
                PlanAction::NoChange => {}
                PlanAction::Ambiguous => skipped_ambiguous += 1,
                PlanAction::Conflict => {
                    self.create_conflict(
                        &context,
                        &reconciliation.status,
                        &relative_path,
                        repo,
                        backup,
                        baseline,
                    )?;
                    conflicts_created += 1;
                }
                PlanAction::Synchronize { hash } => {
                    self.finalize_synchronized(
                        &context,
                        &reconciliation.status,
                        &relative_path,
                        &hash,
                        repo,
                        backup,
                        baseline,
                    )?;
                    synchronized += 1;
                }
                PlanAction::ToBackup => {
                    let Some(repo) = repo else {
                        skipped_ambiguous += 1;
                        continue;
                    };
                    match self.execute_sync(
                        &context,
                        &reconciliation.status,
                        &relative_path,
                        Direction::ToBackup,
                        repo,
                        backup,
                        baseline,
                        &sync_context,
                        interruption,
                    )? {
                        SyncExecution::Committed => propagated_to_backup += 1,
                        SyncExecution::Conflict => {
                            conflicts_created += 1;
                            failed += 1;
                        }
                        SyncExecution::Interrupted(point) => {
                            return Ok(DocsPropagationOutcome::Interrupted(point));
                        }
                    }
                }
                PlanAction::ToRepository => {
                    let Some(backup) = backup else {
                        skipped_ambiguous += 1;
                        continue;
                    };
                    match self.execute_sync(
                        &context,
                        &reconciliation.status,
                        &relative_path,
                        Direction::ToRepository,
                        backup,
                        repo,
                        baseline,
                        &sync_context,
                        interruption,
                    )? {
                        SyncExecution::Committed => propagated_to_repository += 1,
                        SyncExecution::Conflict => {
                            conflicts_created += 1;
                            failed += 1;
                        }
                        SyncExecution::Interrupted(point) => {
                            return Ok(DocsPropagationOutcome::Interrupted(point));
                        }
                    }
                }
            }
        }

        let final_reconciliation =
            DocsReconciliationService::new(self.database).reconcile(project_id)?;
        let conflicts = self.list_conflicts(project_id)?;
        Ok(DocsPropagationOutcome::Completed(Box::new(
            DocsPropagationReport {
                status: final_reconciliation.status,
                conflicts,
                propagated_to_backup,
                propagated_to_repository,
                synchronized,
                conflicts_created,
                skipped_ambiguous,
                failed,
                paused: false,
                paused_reason: None,
            },
        )))
    }

    pub fn list_conflicts(&self, project_id: &str) -> Result<Vec<DocsConflictSummary>, AppError> {
        let Some(context) = self.try_resolve_context(project_id)? else {
            return Ok(Vec::new());
        };
        let conflicts = self
            .conflicts
            .list_open(project_id, &context.docs_root_id)?;
        Ok(conflicts.iter().map(conflict_summary).collect())
    }

    pub fn recover(&self, project_id: &str) -> Result<(), AppError> {
        let reconciliation = DocsReconciliationService::new(self.database).reconcile(project_id)?;
        if reconciliation.status.context_paused || !reconciliation.status.docs_root_available {
            return Ok(());
        }
        let Some(context) = self.try_resolve_context(project_id)? else {
            return Ok(());
        };
        let sync_context = context_key(&reconciliation.status)?;
        self.recover_operations(&context, &sync_context)?;
        Ok(())
    }

    fn paused(
        &self,
        project_id: &str,
        reconciliation: DocsReconciliationResult,
        reason: &str,
    ) -> Result<DocsPropagationOutcome, AppError> {
        let conflicts = self.list_conflicts(project_id)?;
        Ok(DocsPropagationOutcome::Completed(Box::new(
            DocsPropagationReport {
                status: reconciliation.status,
                conflicts,
                propagated_to_backup: 0,
                propagated_to_repository: 0,
                synchronized: 0,
                conflicts_created: 0,
                skipped_ambiguous: 0,
                failed: 0,
                paused: true,
                paused_reason: Some(reason.to_owned()),
            },
        )))
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_sync(
        &self,
        context: &DocsSyncContext,
        status: &DocsReconciliationStatus,
        relative_path: &str,
        direction: Direction,
        source: &SideEntry,
        destination: Option<&SideEntry>,
        baseline: Option<&DocsBaselineRecord>,
        context_key: &str,
        interruption: Option<InterruptionPoint>,
    ) -> Result<SyncExecution, AppError> {
        let Some(source_hash) = source.hash.as_deref() else {
            return Ok(SyncExecution::Conflict);
        };
        let base_hash = baseline.map(|baseline| baseline.repository_hash.as_str());
        let destination_preexisted = destination.is_some();
        let expected_destination = if destination_preexisted {
            let Some(base) = base_hash else {
                return Ok(SyncExecution::Conflict);
            };
            base.to_owned()
        } else {
            ZERO_HASH.to_owned()
        };
        let (source_root, destination_root) = match direction {
            Direction::ToBackup => (&context.repository_root, &context.backup_root),
            Direction::ToRepository => (&context.backup_root, &context.repository_root),
        };
        let source_path = source_root.resolve_existing_file(Path::new(relative_path))?;
        let destination_path = if destination_preexisted {
            destination_root.resolve_existing_file(Path::new(relative_path))?
        } else {
            let parent_parts: Vec<&str> = relative_path.split('/').collect::<Vec<_>>();
            confined::ensure_directory_chain(
                destination_root.path(),
                &parent_parts[..parent_parts.len() - 1],
            )?;
            destination_root.resolve_new(Path::new(relative_path))?
        };

        self.checkpoint(context, relative_path, source, direction)?;
        if let Some(destination) = destination {
            self.checkpoint(context, relative_path, destination, direction.opposite())?;
        }

        let request = SyncRequest {
            source_side: direction.source_side(),
            destination_side: direction.destination_side(),
            source_path,
            destination_path,
            baseline_hash: if destination_preexisted {
                expected_destination.clone()
            } else {
                ZERO_HASH.to_owned()
            },
            expected_source_hash: source_hash.to_owned(),
            expected_destination_hash: expected_destination,
            repository_context: context_key.to_owned(),
            destination_preexisted,
            docs_context: Some(SyncDocsContext {
                project_id: context.project.id.clone(),
                docs_root_id: context.docs_root_id.clone(),
                relative_path: relative_path.to_owned(),
                operation_kind: if destination_preexisted {
                    "propagate"
                } else {
                    "create"
                }
                .to_owned(),
            }),
        };
        let sync = SyncService::new(self.database, source_root.clone(), destination_root.clone());
        match sync.execute(&request, interruption) {
            Ok(report) => match report.outcome {
                SyncOutcome::Committed => {
                    self.finalize_operation(context, status, &report.operation, relative_path)?;
                    Ok(SyncExecution::Committed)
                }
                SyncOutcome::Interrupted(point) => Ok(SyncExecution::Interrupted(point)),
                SyncOutcome::RecoveryRequired => {
                    let _ = self.database.set_sync_recovery_detail(
                        &report.operation.operation_id,
                        "destination or repository context changed during propagation",
                    );
                    self.create_conflict(
                        context,
                        status,
                        relative_path,
                        Some(source),
                        destination,
                        baseline,
                    )?;
                    Ok(SyncExecution::Conflict)
                }
            },
            Err(error) if error.code == AppErrorCode::Conflict => {
                self.create_conflict(
                    context,
                    status,
                    relative_path,
                    Some(source),
                    destination,
                    baseline,
                )?;
                Ok(SyncExecution::Conflict)
            }
            Err(error) => Err(error),
        }
    }

    fn finalize_operation(
        &self,
        context: &DocsSyncContext,
        status: &DocsReconciliationStatus,
        operation: &crate::db::sync::SyncOperation,
        relative_path: &str,
    ) -> Result<(), AppError> {
        let destination_metadata = std::fs::metadata(&operation.destination_path).ok();
        let source_metadata = std::fs::metadata(&operation.source_path).ok();
        let (repository_metadata, backup_metadata) =
            if operation.destination_side == crate::db::sync::SyncSide::Repository {
                (destination_metadata, source_metadata)
            } else {
                (source_metadata, destination_metadata)
            };
        let timestamp = utc_timestamp()?;
        self.finalization.finalize(&SyncFinalization {
            operation_id: Some(operation.operation_id.clone()),
            project_id: context.project.id.clone(),
            docs_root_id: context.docs_root_id.clone(),
            relative_path: relative_path.to_owned(),
            result_hash: operation.intended_result_hash.clone(),
            repository_size: repository_metadata.as_ref().map(std::fs::Metadata::len),
            repository_modified_at: repository_metadata.as_ref().and_then(modified_at),
            backup_size: backup_metadata
                .as_ref()
                .map(std::fs::Metadata::len)
                .unwrap_or(0),
            repository_head: status.current_head.clone(),
            repository_branch: status.current_branch.clone(),
            timestamp,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_synchronized(
        &self,
        context: &DocsSyncContext,
        status: &DocsReconciliationStatus,
        relative_path: &str,
        hash: &str,
        repo: Option<&SideEntry>,
        backup: Option<&SideEntry>,
        _baseline: Option<&DocsBaselineRecord>,
    ) -> Result<(), AppError> {
        self.finalization.finalize(&SyncFinalization {
            operation_id: None,
            project_id: context.project.id.clone(),
            docs_root_id: context.docs_root_id.clone(),
            relative_path: relative_path.to_owned(),
            result_hash: hash.to_owned(),
            repository_size: repo.map(|entry| entry.size),
            repository_modified_at: repo.and_then(|entry| entry.modified_at.clone()),
            backup_size: backup.map(|entry| entry.size).unwrap_or(0),
            repository_head: status.current_head.clone(),
            repository_branch: status.current_branch.clone(),
            timestamp: utc_timestamp()?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn create_conflict(
        &self,
        context: &DocsSyncContext,
        status: &DocsReconciliationStatus,
        relative_path: &str,
        repo: Option<&SideEntry>,
        backup: Option<&SideEntry>,
        baseline: Option<&DocsBaselineRecord>,
    ) -> Result<(), AppError> {
        self.checkpoint_existing(context, relative_path, repo, "repository")?;
        self.checkpoint_existing(context, relative_path, backup, "backup")?;
        let timestamp = utc_timestamp()?;
        let conflict = SyncConflictRecord::new(
            &context.project.id,
            &context.docs_root_id,
            relative_path.to_owned(),
            repo.and_then(|entry| entry.hash.clone()),
            backup.and_then(|entry| entry.hash.clone()),
            baseline.map(|baseline| baseline.repository_hash.clone()),
            status.current_head.clone(),
            status.current_branch.clone(),
            &timestamp,
        );
        self.conflicts.upsert_open(&conflict)
    }

    fn checkpoint(
        &self,
        context: &DocsSyncContext,
        relative_path: &str,
        entry: &SideEntry,
        direction: Direction,
    ) -> Result<(), AppError> {
        let side = match direction {
            Direction::ToBackup => "repository",
            Direction::ToRepository => "backup",
        };
        self.checkpoint_entry(context, relative_path, entry, side)
    }

    fn checkpoint_existing(
        &self,
        context: &DocsSyncContext,
        relative_path: &str,
        entry: Option<&SideEntry>,
        side: &str,
    ) -> Result<(), AppError> {
        if let Some(entry) = entry {
            self.checkpoint_entry(context, relative_path, entry, side)?;
        }
        Ok(())
    }

    fn checkpoint_entry(
        &self,
        context: &DocsSyncContext,
        relative_path: &str,
        entry: &SideEntry,
        side: &str,
    ) -> Result<(), AppError> {
        let Some(hash) = entry.hash.as_deref() else {
            return Ok(());
        };
        if entry.kind == DocsFileKind::File || entry.size > MAX_DOCUMENT_BYTES {
            return Ok(());
        }
        let root = match side {
            "repository" => &context.repository_root,
            "backup" => &context.backup_root,
            _ => return Ok(()),
        };
        let path = root.resolve_existing_file(Path::new(relative_path))?;
        let bytes = read_limited(&path)?;
        self.versions.checkpoint(
            &context.project.id,
            &context.docs_root_id,
            &context.project_store_path,
            relative_path,
            side,
            hash,
            &bytes,
            "checkpoint",
            &utc_timestamp()?,
        )?;
        Ok(())
    }

    fn recover_operations(
        &self,
        context: &DocsSyncContext,
        context_key: &str,
    ) -> Result<(), AppError> {
        let operations = self
            .database
            .list_incomplete_docs_operations(&context.project.id, &context.docs_root_id)?;
        for operation in operations {
            let relative_path = operation
                .relative_path
                .clone()
                .ok_or_else(|| sync_error("a sync operation lacks its file identity"))?;
            let sync = if operation.source_side == crate::db::sync::SyncSide::Repository {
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
            let report = sync.recover(&operation.operation_id, context_key)?;
            if report.outcome == SyncOutcome::Committed {
                let status = DocsReconciliationService::new(self.database)
                    .reconcile(&context.project.id)?
                    .status;
                self.finalize_operation(context, &status, &report.operation, &relative_path)?;
            }
        }
        let unfinalized = self
            .database
            .list_unfinalized_docs_operations(&context.project.id, &context.docs_root_id)?;
        if unfinalized
            .iter()
            .any(|operation| operation.state == crate::db::sync::SyncState::Committed)
        {
            let status = DocsReconciliationService::new(self.database)
                .reconcile(&context.project.id)?
                .status;
            for operation in unfinalized {
                if operation.state == crate::db::sync::SyncState::Committed {
                    let relative_path = operation
                        .relative_path
                        .clone()
                        .ok_or_else(|| sync_error("a sync operation lacks its file identity"))?;
                    self.finalize_operation(context, &status, &operation, &relative_path)?;
                }
            }
        }
        Ok(())
    }

    fn try_resolve_context(&self, project_id: &str) -> Result<Option<DocsSyncContext>, AppError> {
        resolve_docs_sync_context(self.database, project_id)
    }
}

/// Resolved repository/backup pair used by propagation, conflict resolution, and recovery.
pub(crate) struct DocsSyncContext {
    pub(crate) project: ProjectSummary,
    pub(crate) docs_root_id: String,
    pub(crate) repository_root: RegisteredRoot,
    pub(crate) backup_root: RegisteredRoot,
    pub(crate) project_store_path: PathBuf,
}

pub(crate) fn resolve_docs_sync_context(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Option<DocsSyncContext>, AppError> {
    let projects = ProjectService::new(database);
    let project_records = ProjectsRepository::new(database);
    let backups = DocsBackupRepository::new(database);
    let project = projects.get_project(project_id)?;
    let docs_root = project_records
        .get_docs_root(project_id)?
        .ok_or_else(|| sync_error("Docs root is not configured"))?;
    let stored_status = DocsRootStatus::parse(&docs_root.status).ok_or_else(AppError::database)?;
    if stored_status != DocsRootStatus::Active {
        return Ok(None);
    }
    let kind = DocsRootKind::parse(&docs_root.root_kind).ok_or_else(AppError::database)?;
    if kind != DocsRootKind::Repository {
        return Ok(None);
    }
    let project_store_path = PathBuf::from(&project.project_store_path);
    let docs_root_summary = project
        .docs_root
        .as_ref()
        .ok_or_else(|| sync_error("Docs root is not configured"))?;
    if !docs_root_summary.available {
        return Ok(None);
    }
    let Some(backup_state) = backups.get_state(project_id, &docs_root.id)? else {
        return Ok(None);
    };
    if backup_state.state == "deferred" {
        return Ok(None);
    }
    if !matches!(
        backup_state.state.as_str(),
        "current" | "stale" | "recovery_required"
    ) {
        return Ok(None);
    }
    let backup_path = Path::new(&project.project_store_path).join("docs");
    confined::ensure_plain_directory(&backup_path)?;
    let repository_root = RegisteredRoot::register(Path::new(&docs_root_summary.path))
        .map_err(|_| sync_error("repository Docs root is unavailable"))?;
    let backup_root = RegisteredRoot::register(&backup_path)
        .map_err(|_| sync_error("Project Store backup is unavailable"))?;
    Ok(Some(DocsSyncContext {
        project,
        docs_root_id: docs_root.id,
        repository_root,
        backup_root,
        project_store_path,
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    ToBackup,
    ToRepository,
}

impl Direction {
    fn opposite(self) -> Self {
        match self {
            Self::ToBackup => Self::ToRepository,
            Self::ToRepository => Self::ToBackup,
        }
    }

    fn source_side(self) -> crate::db::sync::SyncSide {
        match self {
            Self::ToBackup => crate::db::sync::SyncSide::Repository,
            Self::ToRepository => crate::db::sync::SyncSide::Backup,
        }
    }

    fn destination_side(self) -> crate::db::sync::SyncSide {
        match self {
            Self::ToBackup => crate::db::sync::SyncSide::Backup,
            Self::ToRepository => crate::db::sync::SyncSide::Repository,
        }
    }
}

struct SideEntry {
    hash: Option<String>,
    size: u64,
    modified_at: Option<String>,
    kind: DocsFileKind,
}

enum PlanAction {
    ToBackup,
    ToRepository,
    Synchronize { hash: String },
    Conflict,
    Ambiguous,
    NoChange,
}

enum SyncExecution {
    Committed,
    Conflict,
    Interrupted(InterruptionPoint),
}

fn plan_action(
    repo: Option<&SideEntry>,
    backup: Option<&SideEntry>,
    baseline: Option<&DocsBaselineRecord>,
) -> PlanAction {
    if baseline.is_some_and(|baseline| baseline.repository_hash != baseline.backup_hash) {
        return PlanAction::Ambiguous;
    }
    let base = baseline.map(|baseline| baseline.repository_hash.as_str());
    match (repo, backup) {
        (Some(repo), Some(backup)) => {
            let (Some(repo_hash), Some(backup_hash)) =
                (repo.hash.as_deref(), backup.hash.as_deref())
            else {
                return PlanAction::Ambiguous;
            };
            match base {
                None if repo_hash == backup_hash => PlanAction::Synchronize {
                    hash: repo_hash.to_owned(),
                },
                None => PlanAction::Conflict,
                Some(base) if repo_hash == base && backup_hash == base => PlanAction::NoChange,
                Some(base) if repo_hash != base && backup_hash == base => PlanAction::ToBackup,
                Some(base) if repo_hash == base && backup_hash != base => PlanAction::ToRepository,
                Some(_) if repo_hash == backup_hash => PlanAction::Synchronize {
                    hash: repo_hash.to_owned(),
                },
                Some(_) => PlanAction::Conflict,
            }
        }
        (Some(repo), None) => {
            if repo.hash.is_some() {
                PlanAction::ToBackup
            } else {
                PlanAction::Ambiguous
            }
        }
        (None, Some(backup)) => {
            let Some(backup_hash) = backup.hash.as_deref() else {
                return PlanAction::Ambiguous;
            };
            if let Some(base) = base {
                if backup_hash == base {
                    PlanAction::Ambiguous
                } else {
                    PlanAction::Conflict
                }
            } else {
                PlanAction::ToRepository
            }
        }
        (None, None) => PlanAction::Ambiguous,
    }
}

pub(crate) fn context_key(status: &DocsReconciliationStatus) -> Result<String, AppError> {
    let head = status
        .current_head
        .as_deref()
        .ok_or_else(|| sync_error("repository HEAD is unavailable"))?;
    let branch = status.current_branch.as_deref().unwrap_or("");
    if head.is_empty() || head.chars().any(char::is_control) || branch.chars().any(char::is_control)
    {
        return Err(sync_error("repository context is invalid"));
    }
    Ok(format!("{head}|{branch}"))
}

fn scan_side(root: &RegisteredRoot) -> Result<BTreeMap<String, SideEntry>, AppError> {
    let mut files = BTreeMap::new();
    scan_directory(root.path(), "", 0, &mut files)?;
    Ok(files)
}

fn scan_directory(
    directory: &Path,
    prefix: &str,
    depth: usize,
    files: &mut BTreeMap<String, SideEntry>,
) -> Result<(), AppError> {
    let entries = std::fs::read_dir(directory)
        .map_err(|_| sync_error("a Docs root could not be read for propagation"))?;
    let mut children = Vec::new();
    for entry in entries {
        children.push(entry.map_err(|_| sync_error("a Docs root entry could not be read"))?);
    }
    children.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
    for child in children {
        let name = child
            .file_name()
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| sync_error("a Docs path is not valid Unicode"))?;
        if confined::is_internal_auxiliary_name(&name) {
            continue;
        }
        let relative_path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let metadata = std::fs::symlink_metadata(child.path())
            .map_err(|_| sync_error("a Docs entry could not be inspected"))?;
        if confined::is_link_like(&metadata) {
            continue;
        }
        let file_type = metadata.file_type();
        if file_type.is_dir() {
            if name.eq_ignore_ascii_case(".git") {
                continue;
            }
            if depth >= MAX_SCAN_DEPTH {
                return Err(sync_error("Docs tree is deeper than the propagation limit"));
            }
            scan_directory(&child.path(), &relative_path, depth + 1, files)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if files.len() >= MAX_MANIFEST_ENTRIES {
            return Err(sync_error("Docs tree exceeds the propagation entry limit"));
        }
        let hash = sha256_file(&child.path()).ok();
        files.insert(
            relative_path.clone(),
            SideEntry {
                hash,
                size: metadata.len(),
                modified_at: modified_at(&metadata),
                kind: file_kind(&relative_path),
            },
        );
    }
    Ok(())
}

fn read_limited(path: &Path) -> Result<Vec<u8>, AppError> {
    let file =
        std::fs::File::open(path).map_err(|error| AppError::io("read a version source", &error))?;
    let mut reader = file.take(MAX_DOCUMENT_BYTES.saturating_add(1));
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| AppError::io("read a version source", &error))?;
    if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(sync_error(
            "version source exceeds the supported checkpoint size",
        ));
    }
    Ok(bytes)
}

fn modified_at(metadata: &std::fs::Metadata) -> Option<String> {
    metadata
        .modified()
        .ok()
        .map(OffsetDateTime::from)
        .and_then(|value| value.format(&Rfc3339).ok())
}

fn conflict_summary(conflict: &SyncConflictRecord) -> DocsConflictSummary {
    DocsConflictSummary {
        id: conflict.id.clone(),
        relative_path: conflict.relative_path.clone(),
        repository_hash: conflict.repository_hash.clone(),
        backup_hash: conflict.backup_hash.clone(),
        base_hash: conflict.base_hash.clone(),
        repository_head: conflict.repository_head.clone(),
        repository_branch: conflict.repository_branch.clone(),
        status: conflict.status.clone(),
        created_at: conflict.created_at.clone(),
    }
}

fn sync_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::Sync, message)
}
