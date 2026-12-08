use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceRecord {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) category: String,
    pub(crate) ownership_status: String,
    pub(crate) product_info: String,
    pub(crate) source_url: Option<String>,
    pub(crate) claimed_at: Option<String>,
    pub(crate) archived_at: Option<String>,
    pub(crate) archive_reason: Option<String>,
    pub(crate) status_before_archive: Option<String>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceReferenceRecord {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) url: String,
    pub(crate) created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceHistoryEventRecord {
    pub(crate) id: String,
    pub(crate) event_type: String,
    pub(crate) summary: String,
    pub(crate) occurred_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ResourcePurgeCounts {
    pub(crate) accounts: u64,
    pub(crate) allowances: u64,
    pub(crate) usage_records: u64,
    pub(crate) models: u64,
    pub(crate) allocations: u64,
    pub(crate) references: u64,
    pub(crate) history_events: u64,
    pub(crate) launch_actions: u64,
    pub(crate) attachments: u64,
    pub(crate) attachment_revisions: u64,
    pub(crate) attachment_trash: u64,
    pub(crate) attachment_pending_exports: u64,
    pub(crate) attachment_completed_exports: u64,
}

pub(crate) struct ResourcesRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> ResourcesRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn list(&self) -> Result<Vec<ResourceRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {RESOURCE_COLUMNS} FROM resources \
             ORDER BY CASE category \
                WHEN 'ai_coding' THEN 0 \
                WHEN 'llm_api' THEN 1 \
                ELSE 2 \
             END, name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], resource_from_row)?;
        let mut resources = Vec::new();
        for resource in rows {
            resources.push(resource?);
        }
        Ok(resources)
    }

    pub(crate) fn get(&self, resource_id: &str) -> Result<Option<ResourceRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {RESOURCE_COLUMNS} FROM resources WHERE id = ?1"),
                params![resource_id],
                resource_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_archived(&self) -> Result<Vec<ResourceRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {RESOURCE_COLUMNS} FROM resources WHERE ownership_status = 'archived' \
             ORDER BY archived_at, name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], resource_from_row)?;
        let mut resources = Vec::new();
        for resource in rows {
            resources.push(resource?);
        }
        Ok(resources)
    }

    /// Moves an ordinary resource into the reversible archive state. The prior
    /// ownership status is stored so restore is deterministic.
    pub(crate) fn archive(
        &self,
        resource_id: &str,
        archived_at: &str,
        archive_reason: Option<&str>,
        status_before_archive: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resources SET ownership_status = 'archived', archived_at = ?2, \
                archive_reason = ?3, status_before_archive = ?4, updated_at = ?2 \
             WHERE id = ?1 AND ownership_status IN ('potential', 'owned')",
            params![
                resource_id,
                archived_at,
                archive_reason,
                status_before_archive
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn restore(
        &self,
        resource_id: &str,
        restored_status: &str,
        restored_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resources SET ownership_status = ?2, archived_at = NULL, \
                archive_reason = NULL, status_before_archive = NULL, updated_at = ?3 \
             WHERE id = ?1 AND ownership_status = 'archived'",
            params![resource_id, restored_status, restored_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    /// Deletes one archived resource row and reports what the intended tree
    /// removed. Foreign keys cascade the tree; the V24 trigger refuses any
    /// non-archived row. Returns None when nothing matched.
    pub(crate) fn purge_with_counts(
        &self,
        resource_id: &str,
    ) -> Result<Option<ResourcePurgeCounts>, AppError> {
        validate_resource_id(resource_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let counts = ResourcePurgeCounts {
            accounts: count_rows(
                &transaction,
                "SELECT count(*) FROM resource_accounts WHERE resource_id = ?1",
                resource_id,
            )?,
            allowances: count_rows(
                &transaction,
                "SELECT count(*) FROM allowances WHERE resource_id = ?1",
                resource_id,
            )?,
            usage_records: count_rows(
                &transaction,
                "SELECT count(*) FROM usage_records WHERE resource_id = ?1",
                resource_id,
            )?,
            models: count_rows(
                &transaction,
                "SELECT count(*) FROM resource_models WHERE resource_id = ?1",
                resource_id,
            )?,
            allocations: count_rows(
                &transaction,
                "SELECT count(*) FROM resource_project_allocations WHERE resource_id = ?1",
                resource_id,
            )?,
            references: count_rows(
                &transaction,
                "SELECT count(*) FROM resource_references WHERE resource_id = ?1",
                resource_id,
            )?,
            history_events: count_rows(
                &transaction,
                "SELECT count(*) FROM resource_history_events WHERE resource_id = ?1",
                resource_id,
            )?,
            launch_actions: count_rows(
                &transaction,
                "SELECT count(*) FROM launch_actions \
                 WHERE owner_type = 'resource' AND owner_id = ?1",
                resource_id,
            )?,
            ..ResourcePurgeCounts::default()
        };
        if transaction.query_row(
            "SELECT count(*) FROM resources WHERE id = ?1 AND ownership_status = 'archived'",
            params![resource_id],
            |row| row.get::<_, i64>(0),
        )? != 1
        {
            return Ok(None);
        }
        transaction.execute(
            "DELETE FROM launch_actions WHERE owner_type = 'resource' AND owner_id = ?1",
            params![resource_id],
        )?;
        let attachment_counts = crate::db::attachments::finalize_scope_purge(
            &transaction,
            "resource",
            resource_id,
            &utc_timestamp()?,
        )?
        .ok_or_else(AppError::database)?;
        let affected = transaction.execute(
            "DELETE FROM resources WHERE id = ?1 AND ownership_status = 'archived'",
            params![resource_id],
        )?;
        if affected != 1 {
            return Ok(None);
        }
        transaction.commit()?;
        Ok(Some(ResourcePurgeCounts {
            attachments: u64::try_from(attachment_counts.attachments).unwrap_or(0),
            attachment_revisions: u64::try_from(attachment_counts.revisions).unwrap_or(0),
            attachment_trash: u64::try_from(attachment_counts.trash_entries).unwrap_or(0),
            attachment_pending_exports: u64::try_from(attachment_counts.pending_exports)
                .unwrap_or(0),
            attachment_completed_exports: u64::try_from(attachment_counts.completed_exports)
                .unwrap_or(0),
            ..counts
        }))
    }

    /// Atomically checks the normalized name and inserts only when no resource uses it.
    /// The caller receives the existing record instead of silently creating a duplicate.
    pub(crate) fn create_unless_name_exists(
        &self,
        resource: &ResourceRecord,
        name_normalized: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<Option<ResourceRecord>, AppError> {
        validate_resource_id(&resource.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let existing = transaction
            .query_row(
                &format!(
                    "SELECT {RESOURCE_COLUMNS} FROM resources WHERE name_normalized = ?1 \
                     ORDER BY created_at, id LIMIT 1"
                ),
                params![name_normalized],
                resource_from_row,
            )
            .optional()?;
        if let Some(existing) = existing {
            return Ok(Some(existing));
        }
        transaction.execute(
            "INSERT INTO resources (\
                id, name, name_normalized, description, category, ownership_status, product_info, \
                source_url, claimed_at, archived_at, archive_reason, status_before_archive, \
                created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                resource.id,
                resource.name,
                name_normalized,
                resource.description,
                resource.category,
                resource.ownership_status,
                resource.product_info,
                resource.source_url,
                resource.claimed_at,
                resource.archived_at,
                resource.archive_reason,
                resource.status_before_archive,
                resource.created_at,
                resource.updated_at,
            ],
        )?;
        insert_history(&transaction, &resource.id, event)?;
        transaction.commit()?;
        Ok(None)
    }

    pub(crate) fn update_details(
        &self,
        resource: &ResourceRecord,
        name_normalized: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(&resource.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resources SET name = ?2, name_normalized = ?3, description = ?4, \
                category = ?5, product_info = ?6, source_url = ?7, updated_at = ?8 \
             WHERE id = ?1 AND ownership_status <> 'archived'",
            params![
                resource.id,
                resource.name,
                name_normalized,
                resource.description,
                resource.category,
                resource.product_info,
                resource.source_url,
                resource.updated_at,
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, &resource.id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn claim(
        &self,
        resource_id: &str,
        claimed_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resources SET ownership_status = 'owned', claimed_at = ?2, updated_at = ?2 \
             WHERE id = ?1 AND ownership_status = 'potential'",
            params![resource_id, claimed_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn list_references(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceReferenceRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {REFERENCE_COLUMNS} FROM resource_references WHERE resource_id = ?1 \
             ORDER BY label COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![resource_id], reference_from_row)?;
        let mut references = Vec::new();
        for reference in rows {
            references.push(reference?);
        }
        Ok(references)
    }

    pub(crate) fn add_reference(
        &self,
        resource_id: &str,
        reference: &ResourceReferenceRecord,
        timestamp: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(), AppError> {
        validate_resource_id(resource_id)?;
        validate_reference_id(&reference.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO resource_references (id, resource_id, label, url, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![
                reference.id,
                resource_id,
                reference.label,
                reference.url,
                timestamp,
            ],
        )?;
        insert_history(&transaction, resource_id, event)?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn remove_reference(
        &self,
        resource_id: &str,
        reference_id: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_reference_id(reference_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "DELETE FROM resource_references WHERE id = ?1 AND resource_id = ?2",
            params![reference_id, resource_id],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn list_history(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceHistoryEventRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, event_type, summary, occurred_at FROM resource_history_events \
             WHERE resource_id = ?1 ORDER BY occurred_at, rowid",
        )?;
        let rows = statement.query_map(params![resource_id], |row| {
            Ok(ResourceHistoryEventRecord {
                id: row.get(0)?,
                event_type: row.get(1)?,
                summary: row.get(2)?,
                occurred_at: row.get(3)?,
            })
        })?;
        let mut events = Vec::new();
        for event in rows {
            events.push(event?);
        }
        Ok(events)
    }
}

pub(crate) struct NewHistoryEvent<'a> {
    pub(crate) event_type: &'a str,
    pub(crate) summary: &'a str,
    pub(crate) metadata_json: &'a str,
    pub(crate) occurred_at: &'a str,
}

const RESOURCE_COLUMNS: &str = "id, name, description, category, ownership_status, product_info, \
    source_url, claimed_at, archived_at, archive_reason, status_before_archive, created_at, \
    updated_at";

const REFERENCE_COLUMNS: &str = "id, label, url, created_at";

fn resource_from_row(row: &Row<'_>) -> rusqlite::Result<ResourceRecord> {
    Ok(ResourceRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        category: row.get(3)?,
        ownership_status: row.get(4)?,
        product_info: row.get(5)?,
        source_url: row.get(6)?,
        claimed_at: row.get(7)?,
        archived_at: row.get(8)?,
        archive_reason: row.get(9)?,
        status_before_archive: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn reference_from_row(row: &Row<'_>) -> rusqlite::Result<ResourceReferenceRecord> {
    Ok(ResourceReferenceRecord {
        id: row.get(0)?,
        label: row.get(1)?,
        url: row.get(2)?,
        created_at: row.get(3)?,
    })
}

fn count_rows(
    connection: &rusqlite::Connection,
    sql: &str,
    resource_id: &str,
) -> Result<u64, AppError> {
    let count: i64 = connection.query_row(sql, params![resource_id], |row| row.get(0))?;
    Ok(u64::try_from(count).unwrap_or(0))
}

pub(crate) fn insert_history(
    connection: &rusqlite::Connection,
    resource_id: &str,
    event: &NewHistoryEvent<'_>,
) -> Result<(), AppError> {
    connection.execute(
        "INSERT INTO resource_history_events (\
            id, resource_id, event_type, summary, metadata_json, occurred_at\
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            resource_id,
            event.event_type,
            event.summary,
            event.metadata_json,
            event.occurred_at,
        ],
    )?;
    Ok(())
}

pub(crate) fn validate_resource_id(resource_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(resource_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid resource ID"))?;
    if parsed.to_string() != resource_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid resource ID",
        ));
    }
    Ok(())
}

fn validate_reference_id(reference_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(reference_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid reference ID"))?;
    if parsed.to_string() != reference_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid reference ID",
        ));
    }
    Ok(())
}
