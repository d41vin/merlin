use rusqlite::{params, OptionalExtension, Row};

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeletionTombstoneRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) status: String,
    pub(crate) reason: String,
    pub(crate) repository_head: Option<String>,
    pub(crate) repository_branch: Option<String>,
    pub(crate) deleted_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrashEntryRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) payload_reference: String,
    pub(crate) content_hash: String,
    pub(crate) size_bytes: i64,
    pub(crate) status: String,
    pub(crate) source_side: String,
    pub(crate) deleted_at: String,
    pub(crate) purge_after: String,
    pub(crate) restored_at: Option<String>,
    pub(crate) purged_at: Option<String>,
}

pub(crate) struct DocsTrashRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> DocsTrashRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn insert(
        &self,
        tombstone: &DeletionTombstoneRecord,
        entry: &TrashEntryRecord,
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO deletion_tombstones (\
                id, project_id, docs_root_id, relative_path, status, reason, repository_head, \
                repository_branch, deleted_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                tombstone.id,
                tombstone.project_id,
                tombstone.docs_root_id,
                tombstone.relative_path,
                tombstone.status,
                tombstone.reason,
                tombstone.repository_head,
                tombstone.repository_branch,
                tombstone.deleted_at,
            ],
        )?;
        transaction.execute(
            "INSERT INTO trash_entries (\
                id, project_id, docs_root_id, relative_path, payload_reference, content_hash, \
                size_bytes, status, source_side, deleted_at, purge_after\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                entry.id,
                entry.project_id,
                entry.docs_root_id,
                entry.relative_path,
                entry.payload_reference,
                entry.content_hash,
                entry.size_bytes,
                entry.status,
                entry.source_side,
                entry.deleted_at,
                entry.purge_after,
            ],
        )?;
        transaction.execute(
            "DELETE FROM docs_files \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![entry.project_id, entry.docs_root_id, entry.relative_path],
        )?;
        transaction.execute(
            "DELETE FROM docs_backup_files \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![entry.project_id, entry.docs_root_id, entry.relative_path],
        )?;
        transaction.execute(
            "DELETE FROM docs_baselines \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![entry.project_id, entry.docs_root_id, entry.relative_path],
        )?;
        transaction.execute(
            "DELETE FROM docs_edit_state \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![entry.project_id, entry.docs_root_id, entry.relative_path],
        )?;
        transaction.execute(
            "DELETE FROM docs_reconciliation_items \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3",
            params![entry.project_id, entry.docs_root_id, entry.relative_path],
        )?;
        transaction.execute(
            "DELETE FROM sync_conflicts \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3 AND status = 'open'",
            params![
                entry.project_id,
                entry.docs_root_id,
                entry.relative_path
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn list_available(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Vec<TrashEntryRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {TRASH_COLUMNS} FROM trash_entries \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND status = 'available' \
             ORDER BY deleted_at DESC, relative_path COLLATE NOCASE"
        ))?;
        let rows = statement.query_map(params![project_id, docs_root_id], trash_from_row)?;
        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    pub(crate) fn get_available(
        &self,
        project_id: &str,
        docs_root_id: &str,
        trash_id: &str,
    ) -> Result<Option<TrashEntryRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {TRASH_COLUMNS} FROM trash_entries \
                     WHERE id = ?1 AND project_id = ?2 AND docs_root_id = ?3 AND status = 'available'"
                ),
                params![trash_id, project_id, docs_root_id],
                trash_from_row,
            )
            .optional()?)
    }

    pub(crate) fn active_tombstone(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
    ) -> Result<Option<DeletionTombstoneRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {TOMBSTONE_COLUMNS} FROM deletion_tombstones \
                     WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3 \
                       AND status = 'active'"
                ),
                params![project_id, docs_root_id, relative_path],
                tombstone_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_active_paths(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Vec<String>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT relative_path FROM deletion_tombstones \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND status = 'active'",
        )?;
        let rows = statement.query_map(params![project_id, docs_root_id], |row| row.get(0))?;
        let mut paths = Vec::new();
        for path in rows {
            paths.push(path?);
        }
        Ok(paths)
    }

    pub(crate) fn mark_restored(
        &self,
        tombstone_id: &str,
        trash_id: &str,
        timestamp: &str,
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "UPDATE deletion_tombstones SET status = 'restored', restored_at = ?2 \
             WHERE id = ?1 AND status = 'active'",
            params![tombstone_id, timestamp],
        )?;
        transaction.execute(
            "UPDATE trash_entries SET status = 'restored', restored_at = ?2 \
             WHERE id = ?1 AND status = 'available'",
            params![trash_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn mark_purged(
        &self,
        tombstone_id: &str,
        trash_id: &str,
        timestamp: &str,
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "UPDATE deletion_tombstones SET status = 'purged', purged_at = ?2 \
             WHERE id = ?1 AND status = 'active'",
            params![tombstone_id, timestamp],
        )?;
        transaction.execute(
            "UPDATE trash_entries SET status = 'purged', purged_at = ?2 \
             WHERE id = ?1 AND status = 'available'",
            params![trash_id, timestamp],
        )?;
        transaction.commit()?;
        Ok(())
    }
}

const TOMBSTONE_COLUMNS: &str = "id, project_id, docs_root_id, relative_path, status, reason, \
    repository_head, repository_branch, deleted_at";

const TRASH_COLUMNS: &str = "id, project_id, docs_root_id, relative_path, payload_reference, \
    content_hash, size_bytes, status, source_side, deleted_at, purge_after, restored_at, purged_at";

fn tombstone_from_row(row: &Row<'_>) -> rusqlite::Result<DeletionTombstoneRecord> {
    Ok(DeletionTombstoneRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        docs_root_id: row.get(2)?,
        relative_path: row.get(3)?,
        status: row.get(4)?,
        reason: row.get(5)?,
        repository_head: row.get(6)?,
        repository_branch: row.get(7)?,
        deleted_at: row.get(8)?,
    })
}

fn trash_from_row(row: &Row<'_>) -> rusqlite::Result<TrashEntryRecord> {
    Ok(TrashEntryRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        docs_root_id: row.get(2)?,
        relative_path: row.get(3)?,
        payload_reference: row.get(4)?,
        content_hash: row.get(5)?,
        size_bytes: row.get(6)?,
        status: row.get(7)?,
        source_side: row.get(8)?,
        deleted_at: row.get(9)?,
        purge_after: row.get(10)?,
        restored_at: row.get(11)?,
        purged_at: row.get(12)?,
    })
}
