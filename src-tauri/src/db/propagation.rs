use rusqlite::params;
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone)]
pub(crate) struct SyncFinalization {
    pub operation_id: Option<String>,
    pub project_id: String,
    pub docs_root_id: String,
    pub relative_path: String,
    pub result_hash: String,
    pub repository_size: Option<u64>,
    pub repository_modified_at: Option<String>,
    pub backup_size: u64,
    pub repository_head: Option<String>,
    pub repository_branch: Option<String>,
    pub timestamp: String,
}

pub(crate) struct SyncFinalizationRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> SyncFinalizationRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn finalize(&self, data: &SyncFinalization) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let baseline_id = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO docs_baselines (\
                id, project_id, docs_root_id, relative_path, repository_hash, backup_hash, \
                repository_head, repository_branch, state, recorded_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, 'current', ?8, ?8) \
             ON CONFLICT(docs_root_id, relative_path) DO UPDATE SET \
                repository_hash = excluded.repository_hash, \
                backup_hash = excluded.backup_hash, \
                repository_head = excluded.repository_head, \
                repository_branch = excluded.repository_branch, \
                state = 'current', \
                recorded_at = excluded.recorded_at, \
                updated_at = excluded.updated_at",
            params![
                baseline_id,
                data.project_id,
                data.docs_root_id,
                data.relative_path,
                data.result_hash,
                data.repository_head,
                data.repository_branch,
                data.timestamp,
            ],
        )?;

        let file_id = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO docs_backup_files (\
                id, project_id, docs_root_id, relative_path, source_hash, backup_hash, \
                size_bytes, status, backed_up_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, 'backed_up', ?7, ?7) \
             ON CONFLICT(docs_root_id, relative_path) DO UPDATE SET \
                source_hash = excluded.source_hash, \
                backup_hash = excluded.backup_hash, \
                size_bytes = excluded.size_bytes, \
                status = 'backed_up', \
                backed_up_at = excluded.backed_up_at, \
                updated_at = excluded.updated_at",
            params![
                file_id,
                data.project_id,
                data.docs_root_id,
                data.relative_path,
                data.result_hash,
                i64::try_from(data.backup_size).unwrap_or(i64::MAX),
                data.timestamp,
            ],
        )?;

        transaction.execute(
            "UPDATE docs_edit_state SET \
                active_hash = ?4, baseline_hash = ?4, pending = 0, updated_at = ?5 \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![
                data.project_id,
                data.docs_root_id,
                data.relative_path,
                data.result_hash,
                data.timestamp,
            ],
        )?;
        transaction.execute(
            "DELETE FROM docs_reconciliation_items \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![data.project_id, data.docs_root_id, data.relative_path],
        )?;
        transaction.execute(
            "UPDATE sync_conflicts SET \
                status = 'resolved', resolution_action = 'propagated', resolved_at = ?4, \
                resolved_hash = ?5, resolved_by = 'merlin', updated_at = ?4 \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3 AND status = 'open'",
            params![
                data.project_id,
                data.docs_root_id,
                data.relative_path,
                data.timestamp,
                data.result_hash,
            ],
        )?;
        if let Some(size) = data.repository_size {
            transaction.execute(
                "UPDATE docs_files SET \
                    size_bytes = ?5, modified_at = COALESCE(?6, modified_at), \
                    content_hash = ?4, status = 'present', last_seen_at = ?7, updated_at = ?7 \
                 WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
                params![
                    data.project_id,
                    data.docs_root_id,
                    data.relative_path,
                    data.result_hash,
                    i64::try_from(size).unwrap_or(i64::MAX),
                    data.repository_modified_at,
                    data.timestamp,
                ],
            )?;
        }
        if let Some(operation_id) = data.operation_id.as_deref() {
            transaction.execute(
                "UPDATE sync_operations SET docs_finalized = 1, updated_at = ?2 \
                 WHERE operation_id = ?1",
                params![operation_id, data.timestamp],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}
