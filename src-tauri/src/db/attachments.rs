use rusqlite::{params, OptionalExtension, Row};

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentRecord {
    pub(crate) id: String,
    pub(crate) owner_type: String,
    pub(crate) owner_id: String,
    pub(crate) classification: String,
    pub(crate) display_name: String,
    pub(crate) storage_reference: String,
    pub(crate) content_hash: String,
    pub(crate) size_bytes: i64,
    pub(crate) media_type: String,
    pub(crate) encryption_format: Option<String>,
    pub(crate) encryption_context: Option<String>,
    pub(crate) status: String,
    pub(crate) quarantine_state: String,
    pub(crate) quarantined_at: Option<String>,
    pub(crate) purged_at: Option<String>,
    pub(crate) created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentDerivativeRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) attachment_id: String,
    pub(crate) derivative_kind: String,
    pub(crate) storage_reference: String,
    pub(crate) content_hash: String,
    pub(crate) size_bytes: i64,
    pub(crate) media_type: String,
    pub(crate) encryption_context: String,
    pub(crate) created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentReferenceRecord {
    pub(crate) attachment_id: String,
    pub(crate) document_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentOwnerReferenceRecord {
    pub(crate) attachment_id: String,
    pub(crate) owner_type: String,
    pub(crate) owner_id: String,
    pub(crate) created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentRevisionRecord {
    pub(crate) id: String,
    pub(crate) attachment_id: String,
    pub(crate) storage_reference: String,
    pub(crate) content_hash: String,
    pub(crate) size_bytes: i64,
    pub(crate) media_type: String,
    pub(crate) encryption_context: String,
    pub(crate) created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentTrashRecord {
    pub(crate) id: String,
    pub(crate) attachment_id: String,
    pub(crate) resource_id: String,
    pub(crate) owner_type: String,
    pub(crate) owner_id: String,
    pub(crate) display_name: String,
    pub(crate) storage_reference: String,
    pub(crate) content_hash: String,
    pub(crate) size_bytes: i64,
    pub(crate) media_type: String,
    pub(crate) encryption_context: String,
    pub(crate) trashed_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttachmentExportRecord {
    pub(crate) id: String,
    pub(crate) attachment_id: String,
    pub(crate) status: String,
    pub(crate) staging_path: Option<String>,
    pub(crate) export_path: String,
    pub(crate) content_hash: String,
    pub(crate) created_at: String,
    pub(crate) completed_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct AttachmentScopePurgeCounts {
    pub(crate) attachments: i64,
    pub(crate) revisions: i64,
    pub(crate) trash_entries: i64,
    pub(crate) pending_exports: i64,
    pub(crate) completed_exports: i64,
}

pub(crate) struct DocsAttachmentsRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> DocsAttachmentsRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert(
        &self,
        id: &str,
        owner_type: &str,
        owner_id: &str,
        classification: &str,
        display_name: &str,
        storage_reference: &str,
        content_hash: &str,
        size_bytes: i64,
        media_type: &str,
        encryption_format: Option<&str>,
        encryption_context: Option<&str>,
        created_at: &str,
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO attachments (\
                id, owner_type, owner_id, classification, display_name, storage_reference, \
                content_hash, size_bytes, media_type, encryption_format, encryption_context, \
                status, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'available', ?12)",
            params![
                id,
                owner_type,
                owner_id,
                classification,
                display_name,
                storage_reference,
                content_hash,
                size_bytes,
                media_type,
                encryption_format,
                encryption_context,
                created_at,
            ],
        )?;
        transaction.execute(
            "INSERT INTO attachment_owner_references (\
                id, attachment_id, owner_type, owner_id, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                id,
                owner_type,
                owner_id,
                created_at,
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn get(
        &self,
        owner_type: &str,
        owner_id: &str,
        id: &str,
    ) -> Result<Option<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {ATTACHMENT_COLUMNS} FROM attachments \
                     WHERE owner_type = ?1 AND owner_id = ?2 AND id = ?3"
                ),
                params![owner_type, owner_id, id],
                attachment_from_row,
            )
            .optional()?)
    }

    pub(crate) fn get_by_id(&self, id: &str) -> Result<Option<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {ATTACHMENT_COLUMNS} FROM attachments WHERE id = ?1"),
                params![id],
                attachment_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list(
        &self,
        owner_type: &str,
        owner_id: &str,
    ) -> Result<Vec<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ATTACHMENT_COLUMNS_QUALIFIED} FROM attachments a \
             JOIN attachment_owner_references r ON r.attachment_id = a.id \
             WHERE r.owner_type = ?1 AND r.owner_id = ?2 \
             ORDER BY a.created_at DESC, a.display_name COLLATE NOCASE"
        ))?;
        let rows = statement.query_map(params![owner_type, owner_id], attachment_from_row)?;
        let mut attachments = Vec::new();
        for attachment in rows {
            attachments.push(attachment?);
        }
        Ok(attachments)
    }

    pub(crate) fn list_share_candidates(
        &self,
        owner_type: &str,
        owner_id: &str,
    ) -> Result<Vec<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ATTACHMENT_COLUMNS_QUALIFIED} FROM attachments a \
             WHERE a.owner_type IN ('resource', 'account') AND a.status = 'available' \
               AND a.quarantine_state = 'none' \
               AND NOT EXISTS (\
                   SELECT 1 FROM attachment_owner_references r \
                   WHERE r.attachment_id = a.id AND r.owner_type = ?1 AND r.owner_id = ?2\
               ) \
             ORDER BY a.created_at DESC, a.display_name COLLATE NOCASE"
        ))?;
        let rows = statement.query_map(params![owner_type, owner_id], attachment_from_row)?;
        let mut attachments = Vec::new();
        for attachment in rows {
            attachments.push(attachment?);
        }
        Ok(attachments)
    }

    pub(crate) fn list_references(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<Vec<AttachmentReferenceRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT attachment_id, document_path FROM attachment_references \
             WHERE project_id = ?1 AND attachment_id = ?2 ORDER BY document_path COLLATE NOCASE",
        )?;
        let rows = statement.query_map(params![project_id, attachment_id], |row| {
            Ok(AttachmentReferenceRecord {
                attachment_id: row.get(0)?,
                document_path: row.get(1)?,
            })
        })?;
        let mut references = Vec::new();
        for reference in rows {
            references.push(reference?);
        }
        Ok(references)
    }

    pub(crate) fn insert_reference(
        &self,
        id: &str,
        project_id: &str,
        attachment_id: &str,
        document_path: &str,
        created_at: &str,
    ) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "INSERT OR IGNORE INTO attachment_references (\
                id, project_id, attachment_id, document_path, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, project_id, attachment_id, document_path, created_at],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn delete_reference(
        &self,
        project_id: &str,
        attachment_id: &str,
        document_path: &str,
    ) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "DELETE FROM attachment_references \
             WHERE project_id = ?1 AND attachment_id = ?2 AND document_path = ?3",
            params![project_id, attachment_id, document_path],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn find_shared(
        &self,
        project_id: &str,
        storage_reference: &str,
    ) -> Result<Option<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {ATTACHMENT_COLUMNS} FROM attachments \
                     WHERE owner_type = 'project' AND owner_id = ?1 \
                       AND classification = 'shared' \
                       AND storage_reference = ?2 AND status = 'available'"
                ),
                params![project_id, storage_reference],
                attachment_from_row,
            )
            .optional()?)
    }

    pub(crate) fn find_available_private_by_hash(
        &self,
        owner_type: &str,
        owner_id: &str,
        content_hash: &str,
    ) -> Result<Option<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {ATTACHMENT_COLUMNS} FROM attachments \
                     WHERE owner_type = ?1 AND owner_id = ?2 AND classification = 'private' \
                       AND status = 'available' AND quarantine_state = 'none' \
                       AND content_hash = ?3 \
                     ORDER BY created_at LIMIT 1"
                ),
                params![owner_type, owner_id, content_hash],
                attachment_from_row,
            )
            .optional()?)
    }

    pub(crate) fn update_shared_metadata(
        &self,
        id: &str,
        content_hash: &str,
        size_bytes: i64,
        media_type: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "UPDATE attachments SET content_hash = ?2, size_bytes = ?3, media_type = ?4 \
             WHERE id = ?1 AND status = 'available'",
            params![id, content_hash, size_bytes, media_type],
        )?;
        Ok(())
    }

    pub(crate) fn mark_removed(&self, id: &str, removed_at: &str) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "UPDATE attachments SET status = 'removed', removed_at = ?2 \
             WHERE id = ?1 AND status = 'available'",
            params![id, removed_at],
        )?;
        Ok(())
    }

    pub(crate) fn set_quarantined(&self, id: &str, quarantined_at: &str) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "UPDATE attachments SET quarantine_state = 'quarantined', quarantined_at = ?2 \
             WHERE id = ?1 AND status = 'available'",
            params![id, quarantined_at],
        )?;
        Ok(())
    }

    pub(crate) fn list_derivatives_for_payload(
        &self,
        owner_type: &str,
        owner_id: &str,
        storage_reference: &str,
    ) -> Result<Vec<AttachmentDerivativeRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT d.id, d.project_id, d.attachment_id, d.derivative_kind, \
                    d.storage_reference, d.content_hash, d.size_bytes, d.media_type, \
                    d.encryption_context, d.created_at \
             FROM attachment_derivatives d \
             JOIN attachments a ON a.id = d.attachment_id \
             WHERE a.owner_type = ?1 AND a.owner_id = ?2 AND a.storage_reference = ?3 \
             ORDER BY d.created_at",
        )?;
        let rows = statement.query_map(
            params![owner_type, owner_id, storage_reference],
            derivative_from_row,
        )?;
        let mut derivatives = Vec::new();
        for derivative in rows {
            derivatives.push(derivative?);
        }
        Ok(derivatives)
    }

    /// Atomically finalizes a purge after every managed file has been removed. Returns the number
    /// of attachment records marked purged; zero means a concurrent change already removed them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_purge(
        &self,
        owner_type: &str,
        owner_id: &str,
        storage_reference: &str,
        attachment_id: &str,
        event_id: &str,
        categories: Option<&str>,
        detail: Option<&str>,
        purged_at: &str,
    ) -> Result<usize, AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE attachments SET status = 'removed', quarantine_state = 'quarantined', \
                quarantined_at = COALESCE(quarantined_at, ?4), purged_at = ?4 \
             WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3 \
               AND status = 'available'",
            params![owner_type, owner_id, storage_reference, purged_at],
        )?;
        if affected > 0 {
            transaction.execute(
                "DELETE FROM attachment_derivatives \
                 WHERE attachment_id IN (\
                     SELECT id FROM attachments \
                     WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3\
                 )",
                params![owner_type, owner_id, storage_reference],
            )?;
            transaction.execute(
                "DELETE FROM attachment_revisions \
                 WHERE attachment_id IN (\
                     SELECT id FROM attachments \
                     WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3\
                 )",
                params![owner_type, owner_id, storage_reference],
            )?;
            transaction.execute(
                "DELETE FROM attachment_exports \
                 WHERE attachment_id IN (\
                     SELECT id FROM attachments \
                     WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3\
                 )",
                params![owner_type, owner_id, storage_reference],
            )?;
            transaction.execute(
                "DELETE FROM attachment_trash \
                 WHERE attachment_id IN (\
                     SELECT id FROM attachments \
                     WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3\
                 )",
                params![owner_type, owner_id, storage_reference],
            )?;
            transaction.execute(
                "INSERT INTO attachment_security_events (\
                    id, owner_type, owner_id, attachment_id, event_kind, categories, detail, \
                    created_at\
                 ) VALUES (?1, ?2, ?3, ?4, 'purged', ?5, ?6, ?7)",
                params![
                    event_id,
                    owner_type,
                    owner_id,
                    attachment_id,
                    categories,
                    detail,
                    purged_at,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(affected)
    }

    /// Replaces the active encrypted payload metadata after the new payload was written.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn replace_payload(
        &self,
        attachment_id: &str,
        storage_reference: &str,
        content_hash: &str,
        size_bytes: i64,
        media_type: &str,
        encryption_context: &str,
    ) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE attachments SET storage_reference = ?2, content_hash = ?3, \
                size_bytes = ?4, media_type = ?5, encryption_format = 'mlattch1', \
                encryption_context = ?6 \
             WHERE id = ?1 AND status = 'available'",
            params![
                attachment_id,
                storage_reference,
                content_hash,
                size_bytes,
                media_type,
                encryption_context,
            ],
        )?;
        Ok(affected == 1)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_security_event(
        &self,
        id: &str,
        owner_type: &str,
        owner_id: &str,
        attachment_id: Option<&str>,
        event_kind: &str,
        categories: Option<&str>,
        detail: Option<&str>,
        created_at: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO attachment_security_events (\
                id, owner_type, owner_id, attachment_id, event_kind, categories, detail, \
                created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                owner_type,
                owner_id,
                attachment_id,
                event_kind,
                categories,
                detail,
                created_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn count_available_by_storage_reference(
        &self,
        owner_type: &str,
        owner_id: &str,
        storage_reference: &str,
    ) -> Result<i64, AppError> {
        let connection = self.database.lock()?;
        Ok(connection.query_row(
            "SELECT count(*) FROM attachments \
             WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3 \
               AND status = 'available'",
            params![owner_type, owner_id, storage_reference],
            |row| row.get(0),
        )?)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_derivative(
        &self,
        id: &str,
        project_id: &str,
        attachment_id: &str,
        derivative_kind: &str,
        storage_reference: &str,
        content_hash: &str,
        size_bytes: i64,
        media_type: &str,
        encryption_context: &str,
        created_at: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO attachment_derivatives (\
                id, project_id, attachment_id, derivative_kind, storage_reference, content_hash, \
                size_bytes, media_type, encryption_format, encryption_context, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'mlattch1', ?9, ?10)",
            params![
                id,
                project_id,
                attachment_id,
                derivative_kind,
                storage_reference,
                content_hash,
                size_bytes,
                media_type,
                encryption_context,
                created_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn list_derivatives(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<Vec<AttachmentDerivativeRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, project_id, attachment_id, derivative_kind, storage_reference, \
                    content_hash, size_bytes, media_type, encryption_context, created_at \
             FROM attachment_derivatives \
             WHERE project_id = ?1 AND attachment_id = ?2 \
             ORDER BY derivative_kind, created_at",
        )?;
        let rows = statement.query_map(params![project_id, attachment_id], derivative_from_row)?;
        let mut derivatives = Vec::new();
        for derivative in rows {
            derivatives.push(derivative?);
        }
        Ok(derivatives)
    }

    pub(crate) fn delete_derivatives_for_payload(
        &self,
        project_id: &str,
        storage_reference: &str,
    ) -> Result<Vec<String>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "DELETE FROM attachment_derivatives \
             WHERE project_id = ?1 AND attachment_id IN (\
                 SELECT id FROM attachments \
                 WHERE owner_type = 'project' AND owner_id = ?1 \
                   AND storage_reference = ?2 AND status = 'removed'\
             ) RETURNING storage_reference",
        )?;
        let rows = statement.query_map(params![project_id, storage_reference], |row| row.get(0))?;
        let mut removed = Vec::new();
        for path in rows {
            removed.push(path?);
        }
        Ok(removed)
    }

    pub(crate) fn insert_owner_reference(
        &self,
        id: &str,
        attachment_id: &str,
        owner_type: &str,
        owner_id: &str,
        created_at: &str,
    ) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "INSERT OR IGNORE INTO attachment_owner_references (\
                id, attachment_id, owner_type, owner_id, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, attachment_id, owner_type, owner_id, created_at],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn delete_owner_reference(
        &self,
        attachment_id: &str,
        owner_type: &str,
        owner_id: &str,
    ) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "DELETE FROM attachment_owner_references \
             WHERE attachment_id = ?1 AND owner_type = ?2 AND owner_id = ?3",
            params![attachment_id, owner_type, owner_id],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn has_owner_reference(
        &self,
        attachment_id: &str,
        owner_type: &str,
        owner_id: &str,
    ) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM attachment_owner_references \
             WHERE attachment_id = ?1 AND owner_type = ?2 AND owner_id = ?3",
            params![attachment_id, owner_type, owner_id],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub(crate) fn count_owner_references(&self, attachment_id: &str) -> Result<i64, AppError> {
        let connection = self.database.lock()?;
        Ok(connection.query_row(
            "SELECT count(*) FROM attachment_owner_references WHERE attachment_id = ?1",
            params![attachment_id],
            |row| row.get(0),
        )?)
    }

    /// Lists attachments owned directly by a resource or one of its accounts.
    pub(crate) fn list_owned_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ATTACHMENT_COLUMNS} FROM attachments \
             WHERE (owner_type = 'resource' AND owner_id = ?1) \
                OR (owner_type = 'account' AND owner_id IN (\
                    SELECT id FROM resource_accounts WHERE resource_id = ?1\
                )) \
             ORDER BY created_at, id"
        ))?;
        let rows = statement.query_map(params![resource_id], attachment_from_row)?;
        let mut attachments = Vec::new();
        for attachment in rows {
            attachments.push(attachment?);
        }
        Ok(attachments)
    }

    pub(crate) fn list_owned_for_owner(
        &self,
        owner_type: &str,
        owner_id: &str,
    ) -> Result<Vec<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ATTACHMENT_COLUMNS} FROM attachments \
             WHERE owner_type = ?1 AND owner_id = ?2 ORDER BY created_at, id"
        ))?;
        let rows = statement.query_map(params![owner_type, owner_id], attachment_from_row)?;
        let mut attachments = Vec::new();
        for attachment in rows {
            attachments.push(attachment?);
        }
        Ok(attachments)
    }

    pub(crate) fn list_available_for_payload(
        &self,
        owner_type: &str,
        owner_id: &str,
        storage_reference: &str,
    ) -> Result<Vec<AttachmentRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ATTACHMENT_COLUMNS} FROM attachments \
             WHERE owner_type = ?1 AND owner_id = ?2 AND storage_reference = ?3 \
               AND status = 'available' ORDER BY created_at, id"
        ))?;
        let rows = statement.query_map(
            params![owner_type, owner_id, storage_reference],
            attachment_from_row,
        )?;
        let mut attachments = Vec::new();
        for attachment in rows {
            attachments.push(attachment?);
        }
        Ok(attachments)
    }

    pub(crate) fn find_revision_by_hash(
        &self,
        attachment_id: &str,
        content_hash: &str,
    ) -> Result<Option<AttachmentRevisionRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM attachment_revisions \
                     WHERE attachment_id = ?1 AND content_hash = ?2"
                ),
                params![attachment_id, content_hash],
                revision_from_row,
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_revision(
        &self,
        id: &str,
        attachment_id: &str,
        storage_reference: &str,
        content_hash: &str,
        size_bytes: i64,
        media_type: &str,
        encryption_context: &str,
        created_at: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO attachment_revisions (\
                id, attachment_id, storage_reference, content_hash, size_bytes, media_type, \
                encryption_format, encryption_context, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'mlattch1', ?7, ?8) \
             ON CONFLICT(attachment_id, content_hash) DO UPDATE SET \
                created_at = excluded.created_at",
            params![
                id,
                attachment_id,
                storage_reference,
                content_hash,
                size_bytes,
                media_type,
                encryption_context,
                created_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn list_revisions(
        &self,
        attachment_id: &str,
    ) -> Result<Vec<AttachmentRevisionRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {REVISION_COLUMNS} FROM attachment_revisions WHERE attachment_id = ?1 \
             ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![attachment_id], revision_from_row)?;
        let mut revisions = Vec::new();
        for revision in rows {
            revisions.push(revision?);
        }
        Ok(revisions)
    }

    pub(crate) fn get_revision(
        &self,
        attachment_id: &str,
        revision_id: &str,
    ) -> Result<Option<AttachmentRevisionRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM attachment_revisions \
                     WHERE attachment_id = ?1 AND id = ?2"
                ),
                params![attachment_id, revision_id],
                revision_from_row,
            )
            .optional()?)
    }

    pub(crate) fn delete_revision(&self, revision_id: &str) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "DELETE FROM attachment_revisions WHERE id = ?1",
            params![revision_id],
        )?;
        Ok(affected == 1)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_trash_and_remove_reference(
        &self,
        trash: &AttachmentTrashRecord,
        removed_at: &str,
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO attachment_trash (\
                id, attachment_id, resource_id, owner_type, owner_id, display_name, \
                storage_reference, content_hash, size_bytes, media_type, encryption_context, \
                trashed_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                trash.id,
                trash.attachment_id,
                trash.resource_id,
                trash.owner_type,
                trash.owner_id,
                trash.display_name,
                trash.storage_reference,
                trash.content_hash,
                trash.size_bytes,
                trash.media_type,
                trash.encryption_context,
                trash.trashed_at,
            ],
        )?;
        transaction.execute(
            "DELETE FROM attachment_owner_references \
             WHERE attachment_id = ?1 AND owner_type = ?2 AND owner_id = ?3",
            params![trash.attachment_id, trash.owner_type, trash.owner_id],
        )?;
        let affected = transaction.execute(
            "UPDATE attachments SET status = 'removed', removed_at = ?2 \
             WHERE id = ?1 AND status = 'available'",
            params![trash.attachment_id, removed_at],
        )?;
        if affected != 1 {
            return Err(crate::error::AppError::new(
                crate::error::AppErrorCode::Attachment,
                "the attachment state changed before the trash entry was committed",
            ));
        }
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn get_trash(
        &self,
        trash_id: &str,
    ) -> Result<Option<AttachmentTrashRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {TRASH_COLUMNS} FROM attachment_trash WHERE id = ?1"),
                params![trash_id],
                trash_from_row,
            )
            .optional()?)
    }

    pub(crate) fn get_trash_for_attachment(
        &self,
        attachment_id: &str,
    ) -> Result<Option<AttachmentTrashRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {TRASH_COLUMNS} FROM attachment_trash WHERE attachment_id = ?1"),
                params![attachment_id],
                trash_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_trash_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<AttachmentTrashRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {TRASH_COLUMNS} FROM attachment_trash WHERE resource_id = ?1 \
             ORDER BY trashed_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![resource_id], trash_from_row)?;
        let mut entries = Vec::new();
        for entry in rows {
            entries.push(entry?);
        }
        Ok(entries)
    }

    pub(crate) fn restore_trash_entry(
        &self,
        trash: &AttachmentTrashRecord,
        reference_id: &str,
        restored_at: &str,
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE attachments SET status = 'available', removed_at = NULL \
             WHERE id = ?1 AND status = 'removed'",
            params![trash.attachment_id],
        )?;
        if affected != 1 {
            return Err(crate::error::AppError::new(
                crate::error::AppErrorCode::Attachment,
                "the attachment state changed before the restore committed",
            ));
        }
        transaction.execute(
            "DELETE FROM attachment_trash WHERE id = ?1",
            params![trash.id],
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO attachment_owner_references (\
                id, attachment_id, owner_type, owner_id, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                reference_id,
                trash.attachment_id,
                trash.owner_type,
                trash.owner_id,
                restored_at,
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Finalizes a trash purge after every managed file has been removed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_trash_purge(
        &self,
        trash_id: &str,
        attachment_id: &str,
        event_id: &str,
        owner_type: &str,
        owner_id: &str,
        categories: Option<&str>,
        detail: Option<&str>,
        purged_at: &str,
    ) -> Result<bool, AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE attachments SET purged_at = ?2 \
             WHERE id = ?1 AND status = 'removed' AND purged_at IS NULL",
            params![attachment_id, purged_at],
        )?;
        if affected != 1 {
            return Err(crate::error::AppError::new(
                crate::error::AppErrorCode::Attachment,
                "the trashed attachment state changed before the purge committed",
            ));
        }
        transaction.execute(
            "DELETE FROM attachment_trash WHERE id = ?1",
            params![trash_id],
        )?;
        transaction.execute(
            "DELETE FROM attachment_revisions WHERE attachment_id = ?1",
            params![attachment_id],
        )?;
        transaction.execute(
            "DELETE FROM attachment_derivatives WHERE attachment_id = ?1",
            params![attachment_id],
        )?;
        transaction.execute(
            "DELETE FROM attachment_exports WHERE attachment_id = ?1",
            params![attachment_id],
        )?;
        transaction.execute(
            "INSERT INTO attachment_security_events (\
                id, owner_type, owner_id, attachment_id, event_kind, categories, detail, created_at\
             ) VALUES (?1, ?2, ?3, ?4, 'purged', ?5, ?6, ?7)",
            params![
                event_id,
                owner_type,
                owner_id,
                attachment_id,
                categories,
                detail,
                purged_at,
            ],
        )?;
        transaction.commit()?;
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_pending_export(
        &self,
        id: &str,
        attachment_id: &str,
        staging_path: &str,
        export_path: &str,
        content_hash: &str,
        created_at: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO attachment_exports (\
                id, attachment_id, status, staging_path, export_path, content_hash, created_at\
             ) VALUES (?1, ?2, 'pending', ?3, ?4, ?5, ?6)",
            params![
                id,
                attachment_id,
                staging_path,
                export_path,
                content_hash,
                created_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn complete_export(&self, id: &str, completed_at: &str) -> Result<bool, AppError> {
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE attachment_exports SET status = 'completed', staging_path = NULL, \
                completed_at = ?2 \
             WHERE id = ?1 AND status = 'pending'",
            params![id, completed_at],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn delete_export(&self, id: &str) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute("DELETE FROM attachment_exports WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub(crate) fn list_exports_for_attachment(
        &self,
        attachment_id: &str,
    ) -> Result<Vec<AttachmentExportRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, attachment_id, status, staging_path, export_path, content_hash, \
                    created_at, completed_at \
             FROM attachment_exports WHERE attachment_id = ?1 ORDER BY created_at, id",
        )?;
        let rows = statement.query_map(params![attachment_id], export_from_row)?;
        let mut exports = Vec::new();
        for export in rows {
            exports.push(export?);
        }
        Ok(exports)
    }

    pub(crate) fn list_owner_references(
        &self,
        attachment_id: &str,
    ) -> Result<Vec<AttachmentOwnerReferenceRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT attachment_id, owner_type, owner_id, created_at \
             FROM attachment_owner_references WHERE attachment_id = ?1 \
             ORDER BY owner_type, owner_id",
        )?;
        let rows = statement.query_map(params![attachment_id], |row| {
            Ok(AttachmentOwnerReferenceRecord {
                attachment_id: row.get(0)?,
                owner_type: row.get(1)?,
                owner_id: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;
        let mut references = Vec::new();
        for reference in rows {
            references.push(reference?);
        }
        Ok(references)
    }
}

const ATTACHMENT_COLUMNS: &str =
    "id, owner_type, owner_id, classification, display_name, storage_reference, \
    content_hash, size_bytes, media_type, encryption_format, encryption_context, status, \
    quarantine_state, quarantined_at, purged_at, created_at";

const REVISION_COLUMNS: &str =
    "id, attachment_id, storage_reference, content_hash, size_bytes, media_type, \
    encryption_context, created_at";

const TRASH_COLUMNS: &str =
    "id, attachment_id, resource_id, owner_type, owner_id, display_name, storage_reference, \
    content_hash, size_bytes, media_type, encryption_context, trashed_at";

const ATTACHMENT_COLUMNS_QUALIFIED: &str =
    "a.id, a.owner_type, a.owner_id, a.classification, a.display_name, a.storage_reference, \
    a.content_hash, a.size_bytes, a.media_type, a.encryption_format, a.encryption_context, \
    a.status, a.quarantine_state, a.quarantined_at, a.purged_at, a.created_at";

/// Deletes attachment metadata for a resource or account purge inside the caller's
/// transaction. Managed files must already be deleted; this is the single metadata
/// finalization point. Returns None when the scope value is invalid.
pub(crate) fn finalize_scope_purge(
    transaction: &rusqlite::Transaction<'_>,
    scope_type: &str,
    scope_id: &str,
    event_at: &str,
) -> Result<Option<AttachmentScopePurgeCounts>, AppError> {
    let owned_filter = match scope_type {
        "resource" => {
            "(owner_type = 'resource' AND owner_id = ?1) OR \
             (owner_type = 'account' AND owner_id IN (\
                 SELECT id FROM resource_accounts WHERE resource_id = ?1\
             ))"
        }
        "account" => "owner_type = 'account' AND owner_id = ?1",
        _ => return Ok(None),
    };
    let revisions: i64 = transaction.query_row(
        &format!(
            "SELECT count(*) FROM attachment_revisions WHERE attachment_id IN \
             (SELECT id FROM attachments WHERE {owned_filter})"
        ),
        params![scope_id],
        |row| row.get(0),
    )?;
    let trash_entries: i64 = transaction.query_row(
        &format!(
            "SELECT count(*) FROM attachment_trash WHERE attachment_id IN \
             (SELECT id FROM attachments WHERE {owned_filter})"
        ),
        params![scope_id],
        |row| row.get(0),
    )?;
    let pending_exports: i64 = transaction.query_row(
        &format!(
            "SELECT count(*) FROM attachment_exports WHERE status = 'pending' \
             AND attachment_id IN (SELECT id FROM attachments WHERE {owned_filter})"
        ),
        params![scope_id],
        |row| row.get(0),
    )?;
    let completed_exports: i64 = transaction.query_row(
        &format!(
            "SELECT count(*) FROM attachment_exports WHERE status = 'completed' \
             AND attachment_id IN (SELECT id FROM attachments WHERE {owned_filter})"
        ),
        params![scope_id],
        |row| row.get(0),
    )?;
    let attachment_ids: Vec<(String, String, String)> = {
        let mut statement = transaction.prepare(&format!(
            "SELECT id, owner_type, owner_id FROM attachments WHERE {owned_filter}"
        ))?;
        let rows = statement.query_map(params![scope_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        let mut ids = Vec::new();
        for id in rows {
            ids.push(id?);
        }
        ids
    };
    for (attachment_id, owner_type, owner_id) in &attachment_ids {
        transaction.execute(
            "INSERT INTO attachment_security_events (\
                id, owner_type, owner_id, attachment_id, event_kind, categories, detail, created_at\
             ) VALUES (?1, ?2, ?3, ?4, 'purged', NULL, 'owner_purged', ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                owner_type,
                owner_id,
                attachment_id,
                event_at,
            ],
        )?;
    }
    transaction.execute(
        &format!("DELETE FROM attachment_owner_references WHERE {owned_filter}"),
        params![scope_id],
    )?;
    let affected = transaction.execute(
        &format!("DELETE FROM attachments WHERE {owned_filter}"),
        params![scope_id],
    )?;
    Ok(Some(AttachmentScopePurgeCounts {
        attachments: i64::try_from(affected).unwrap_or(i64::MAX),
        revisions,
        trash_entries,
        pending_exports,
        completed_exports,
    }))
}

fn revision_from_row(row: &Row<'_>) -> rusqlite::Result<AttachmentRevisionRecord> {
    Ok(AttachmentRevisionRecord {
        id: row.get(0)?,
        attachment_id: row.get(1)?,
        storage_reference: row.get(2)?,
        content_hash: row.get(3)?,
        size_bytes: row.get(4)?,
        media_type: row.get(5)?,
        encryption_context: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn trash_from_row(row: &Row<'_>) -> rusqlite::Result<AttachmentTrashRecord> {
    Ok(AttachmentTrashRecord {
        id: row.get(0)?,
        attachment_id: row.get(1)?,
        resource_id: row.get(2)?,
        owner_type: row.get(3)?,
        owner_id: row.get(4)?,
        display_name: row.get(5)?,
        storage_reference: row.get(6)?,
        content_hash: row.get(7)?,
        size_bytes: row.get(8)?,
        media_type: row.get(9)?,
        encryption_context: row.get(10)?,
        trashed_at: row.get(11)?,
    })
}

fn export_from_row(row: &Row<'_>) -> rusqlite::Result<AttachmentExportRecord> {
    Ok(AttachmentExportRecord {
        id: row.get(0)?,
        attachment_id: row.get(1)?,
        status: row.get(2)?,
        staging_path: row.get(3)?,
        export_path: row.get(4)?,
        content_hash: row.get(5)?,
        created_at: row.get(6)?,
        completed_at: row.get(7)?,
    })
}

fn attachment_from_row(row: &Row<'_>) -> rusqlite::Result<AttachmentRecord> {
    Ok(AttachmentRecord {
        id: row.get(0)?,
        owner_type: row.get(1)?,
        owner_id: row.get(2)?,
        classification: row.get(3)?,
        display_name: row.get(4)?,
        storage_reference: row.get(5)?,
        content_hash: row.get(6)?,
        size_bytes: row.get(7)?,
        media_type: row.get(8)?,
        encryption_format: row.get(9)?,
        encryption_context: row.get(10)?,
        status: row.get(11)?,
        quarantine_state: row.get(12)?,
        quarantined_at: row.get(13)?,
        purged_at: row.get(14)?,
        created_at: row.get(15)?,
    })
}

fn derivative_from_row(row: &Row<'_>) -> rusqlite::Result<AttachmentDerivativeRecord> {
    Ok(AttachmentDerivativeRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        attachment_id: row.get(2)?,
        derivative_kind: row.get(3)?,
        storage_reference: row.get(4)?,
        content_hash: row.get(5)?,
        size_bytes: row.get(6)?,
        media_type: row.get(7)?,
        encryption_context: row.get(8)?,
        created_at: row.get(9)?,
    })
}
