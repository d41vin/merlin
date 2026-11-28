use rusqlite::{params, OptionalExtension, Row};

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileVersionRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) side: String,
    pub(crate) content_hash: String,
    pub(crate) storage_reference: String,
    pub(crate) size_bytes: i64,
    pub(crate) reason: String,
    pub(crate) pinned: bool,
    pub(crate) sequence: i64,
    pub(crate) created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocsEditStateRecord {
    pub(crate) docs_root_id: String,
    pub(crate) project_id: String,
    pub(crate) relative_path: String,
    pub(crate) active_side: String,
    pub(crate) active_hash: String,
    pub(crate) baseline_hash: Option<String>,
    pub(crate) pending: bool,
    pub(crate) last_saved_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BlockedSaveRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) side: String,
    pub(crate) expected_hash: String,
    pub(crate) observed_hash: Option<String>,
    pub(crate) buffer_hash: String,
    pub(crate) buffer_reference: String,
    pub(crate) state: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

pub(crate) struct DocsEditRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> DocsEditRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn upsert_version(&self, version: &FileVersionRecord) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let sequence: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(sequence), 0) + 1 FROM file_versions",
            [],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT INTO file_versions (\
                id, project_id, docs_root_id, relative_path, side, content_hash, \
                storage_reference, size_bytes, reason, pinned, sequence, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) \
             ON CONFLICT(docs_root_id, relative_path, side, content_hash) DO UPDATE SET \
                storage_reference = excluded.storage_reference, \
                size_bytes = excluded.size_bytes, \
                reason = excluded.reason, \
                sequence = excluded.sequence, \
                created_at = excluded.created_at",
            params![
                version.id,
                version.project_id,
                version.docs_root_id,
                version.relative_path,
                version.side,
                version.content_hash,
                version.storage_reference,
                version.size_bytes,
                version.reason,
                i64::from(version.pinned),
                sequence,
                version.created_at,
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn list_versions(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
        side: &str,
    ) -> Result<Vec<FileVersionRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {VERSION_COLUMNS} FROM file_versions \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3 AND side = ?4 \
             ORDER BY sequence DESC"
        ))?;
        let rows = statement.query_map(
            params![project_id, docs_root_id, relative_path, side],
            version_from_row,
        )?;
        let mut versions = Vec::new();
        for version in rows {
            versions.push(version?);
        }
        Ok(versions)
    }

    /// Removes the oldest unpinned versions beyond `keep` and returns their storage references.
    pub(crate) fn prune_versions(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
        side: &str,
        keep: usize,
    ) -> Result<Vec<String>, AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let mut statement = transaction.prepare(
            "SELECT id, storage_reference FROM file_versions \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3 AND side = ?4 \
                AND pinned = 0 \
             ORDER BY sequence DESC",
        )?;
        let rows = statement.query_map(
            params![project_id, docs_root_id, relative_path, side],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )?;
        let mut all = Vec::new();
        for row in rows {
            all.push(row?);
        }
        drop(statement);
        let mut removed = Vec::new();
        for (_, storage_reference) in all.iter().skip(keep) {
            removed.push(storage_reference.clone());
        }
        for (id, _) in all.iter().skip(keep) {
            transaction.execute("DELETE FROM file_versions WHERE id = ?1", params![id])?;
        }
        transaction.commit()?;
        Ok(removed)
    }

    pub(crate) fn count_storage_references(
        &self,
        storage_reference: &str,
    ) -> Result<usize, AppError> {
        let connection = self.database.lock()?;
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM file_versions WHERE storage_reference = ?1",
            params![storage_reference],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }

    pub(crate) fn set_version_pinned(
        &self,
        version_id: &str,
        pinned: bool,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE file_versions SET pinned = ?2 WHERE id = ?1",
            params![version_id, i64::from(pinned)],
        )?;
        if affected != 1 {
            return Err(AppError::database());
        }
        Ok(())
    }

    pub(crate) fn upsert_edit_state(&self, state: &DocsEditStateRecord) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO docs_edit_state (\
                docs_root_id, project_id, relative_path, active_side, active_hash, baseline_hash, \
                pending, last_saved_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
             ON CONFLICT(docs_root_id, relative_path) DO UPDATE SET \
                project_id = excluded.project_id, \
                active_side = excluded.active_side, \
                active_hash = excluded.active_hash, \
                baseline_hash = excluded.baseline_hash, \
                pending = excluded.pending, \
                last_saved_at = excluded.last_saved_at, \
                updated_at = excluded.updated_at",
            params![
                state.docs_root_id,
                state.project_id,
                state.relative_path,
                state.active_side,
                state.active_hash,
                state.baseline_hash,
                i64::from(state.pending),
                state.last_saved_at,
                state.updated_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn get_edit_state(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
    ) -> Result<Option<DocsEditStateRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {EDIT_COLUMNS} FROM docs_edit_state \
                     WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3"
                ),
                params![project_id, docs_root_id, relative_path],
                edit_state_from_row,
            )
            .optional()?)
    }

    pub(crate) fn count_pending_edits(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<usize, AppError> {
        let connection = self.database.lock()?;
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM docs_edit_state \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND pending = 1",
            params![project_id, docs_root_id],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }

    pub(crate) fn insert_blocked_save(&self, save: &BlockedSaveRecord) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO blocked_saves (\
                id, project_id, docs_root_id, relative_path, side, expected_hash, observed_hash, \
                buffer_hash, buffer_reference, state, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                save.id,
                save.project_id,
                save.docs_root_id,
                save.relative_path,
                save.side,
                save.expected_hash,
                save.observed_hash,
                save.buffer_hash,
                save.buffer_reference,
                save.state,
                save.created_at,
                save.updated_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn count_blocked_saves(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
    ) -> Result<usize, AppError> {
        let connection = self.database.lock()?;
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM blocked_saves \
             WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3 AND state = 'blocked'",
            params![project_id, docs_root_id, relative_path],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }
}

const VERSION_COLUMNS: &str = "id, project_id, docs_root_id, relative_path, side, content_hash, \
    storage_reference, size_bytes, reason, pinned, sequence, created_at";

const EDIT_COLUMNS: &str = "docs_root_id, project_id, relative_path, active_side, active_hash, \
    baseline_hash, pending, last_saved_at, updated_at";

fn version_from_row(row: &Row<'_>) -> rusqlite::Result<FileVersionRecord> {
    Ok(FileVersionRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        docs_root_id: row.get(2)?,
        relative_path: row.get(3)?,
        side: row.get(4)?,
        content_hash: row.get(5)?,
        storage_reference: row.get(6)?,
        size_bytes: row.get(7)?,
        reason: row.get(8)?,
        pinned: row.get::<_, i64>(9)? != 0,
        sequence: row.get(10)?,
        created_at: row.get(11)?,
    })
}

fn edit_state_from_row(row: &Row<'_>) -> rusqlite::Result<DocsEditStateRecord> {
    Ok(DocsEditStateRecord {
        docs_root_id: row.get(0)?,
        project_id: row.get(1)?,
        relative_path: row.get(2)?,
        active_side: row.get(3)?,
        active_hash: row.get(4)?,
        baseline_hash: row.get(5)?,
        pending: row.get::<_, i64>(6)? != 0,
        last_saved_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}
