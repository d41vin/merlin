use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SyncConflictRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) repository_hash: Option<String>,
    pub(crate) backup_hash: Option<String>,
    pub(crate) base_hash: Option<String>,
    pub(crate) repository_head: Option<String>,
    pub(crate) repository_branch: Option<String>,
    pub(crate) status: String,
    pub(crate) resolution_action: Option<String>,
    pub(crate) resolved_at: Option<String>,
    pub(crate) resolved_hash: Option<String>,
    pub(crate) saved_path: Option<String>,
    pub(crate) resolved_by: Option<String>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

impl SyncConflictRecord {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        project_id: &str,
        docs_root_id: &str,
        relative_path: String,
        repository_hash: Option<String>,
        backup_hash: Option<String>,
        base_hash: Option<String>,
        repository_head: Option<String>,
        repository_branch: Option<String>,
        timestamp: &str,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
            docs_root_id: docs_root_id.to_owned(),
            relative_path,
            repository_hash,
            backup_hash,
            base_hash,
            repository_head,
            repository_branch,
            status: "open".to_owned(),
            resolution_action: None,
            resolved_at: None,
            resolved_hash: None,
            saved_path: None,
            resolved_by: None,
            created_at: timestamp.to_owned(),
            updated_at: timestamp.to_owned(),
        }
    }
}

pub(crate) struct SyncConflictRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> SyncConflictRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn list_open(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Vec<SyncConflictRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {CONFLICT_COLUMNS} FROM sync_conflicts \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND status = 'open' \
             ORDER BY relative_path COLLATE NOCASE, relative_path"
        ))?;
        let rows = statement.query_map(params![project_id, docs_root_id], conflict_from_row)?;
        let mut conflicts = Vec::new();
        for conflict in rows {
            conflicts.push(conflict?);
        }
        Ok(conflicts)
    }

    /// Exact open-conflict counts grouped by project. Resolved conflicts are
    /// never counted and archived-project filtering is applied by the caller
    /// against the canonical project list.
    pub(crate) fn count_open_by_project(&self) -> Result<Vec<(String, usize)>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT project_id, count(*) FROM sync_conflicts \
             WHERE status = 'open' GROUP BY project_id ORDER BY project_id",
        )?;
        let rows = statement.query_map([], |row| {
            let count: i64 = row.get(1)?;
            let count = usize::try_from(count).map_err(|_| rusqlite::Error::InvalidQuery)?;
            Ok((row.get(0)?, count))
        })?;
        let mut counts = Vec::new();
        for count in rows {
            counts.push(count?);
        }
        Ok(counts)
    }

    pub(crate) fn get_open(
        &self,
        project_id: &str,
        docs_root_id: &str,
        conflict_id: &str,
    ) -> Result<Option<SyncConflictRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {CONFLICT_COLUMNS} FROM sync_conflicts \
                     WHERE id = ?1 AND project_id = ?2 AND docs_root_id = ?3 AND status = 'open'"
                ),
                params![conflict_id, project_id, docs_root_id],
                conflict_from_row,
            )
            .optional()?)
    }

    /// Creates or updates the single open conflict for a file. Existing conflict bytes remain on
    /// disk; this only refreshes metadata.
    pub(crate) fn upsert_open(&self, conflict: &SyncConflictRecord) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let existing: Option<String> = transaction
            .query_row(
                "SELECT id FROM sync_conflicts \
                 WHERE docs_root_id = ?1 AND relative_path = ?2 AND status = 'open'",
                params![conflict.docs_root_id, conflict.relative_path],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            transaction.execute(
                "UPDATE sync_conflicts SET \
                    project_id = ?2, repository_hash = ?3, backup_hash = ?4, base_hash = ?5, \
                    repository_head = ?6, repository_branch = ?7, updated_at = ?8 \
                 WHERE id = ?1",
                params![
                    id,
                    conflict.project_id,
                    conflict.repository_hash,
                    conflict.backup_hash,
                    conflict.base_hash,
                    conflict.repository_head,
                    conflict.repository_branch,
                    conflict.updated_at,
                ],
            )?;
        } else {
            transaction.execute(
                "INSERT INTO sync_conflicts (\
                    id, project_id, docs_root_id, relative_path, repository_hash, backup_hash, \
                    base_hash, repository_head, repository_branch, status, created_at, updated_at\
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    conflict.id,
                    conflict.project_id,
                    conflict.docs_root_id,
                    conflict.relative_path,
                    conflict.repository_hash,
                    conflict.backup_hash,
                    conflict.base_hash,
                    conflict.repository_head,
                    conflict.repository_branch,
                    conflict.status,
                    conflict.created_at,
                    conflict.updated_at,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Records resolution metadata without removing either preserved copy.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mark_resolved(
        &self,
        conflict_id: &str,
        action: &str,
        resolved_hash: Option<&str>,
        saved_path: Option<&str>,
        resolved_by: &str,
        timestamp: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "UPDATE sync_conflicts SET \
                status = 'resolved', resolution_action = ?2, resolved_at = ?3, resolved_hash = ?4, \
                saved_path = ?5, resolved_by = ?6, updated_at = ?3 \
             WHERE id = ?1",
            params![
                conflict_id,
                action,
                timestamp,
                resolved_hash,
                saved_path,
                resolved_by
            ],
        )?;
        Ok(())
    }
}

const CONFLICT_COLUMNS: &str = "id, project_id, docs_root_id, relative_path, repository_hash, \
    backup_hash, base_hash, repository_head, repository_branch, status, created_at, updated_at, \
    resolution_action, resolved_at, resolved_hash, saved_path, resolved_by";

fn conflict_from_row(row: &Row<'_>) -> rusqlite::Result<SyncConflictRecord> {
    Ok(SyncConflictRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        docs_root_id: row.get(2)?,
        relative_path: row.get(3)?,
        repository_hash: row.get(4)?,
        backup_hash: row.get(5)?,
        base_hash: row.get(6)?,
        repository_head: row.get(7)?,
        repository_branch: row.get(8)?,
        status: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        resolution_action: row.get(12)?,
        resolved_at: row.get(13)?,
        resolved_hash: row.get(14)?,
        saved_path: row.get(15)?,
        resolved_by: row.get(16)?,
    })
}
