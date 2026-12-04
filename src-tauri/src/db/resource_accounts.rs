use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::resources::{insert_history, validate_resource_id, NewHistoryEvent};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceAccountRecord {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) label: String,
    pub(crate) email: Option<String>,
    pub(crate) notes: String,
    pub(crate) account_status: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) archived_at: Option<String>,
    pub(crate) status_before_archive: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct AccountPurgeCounts {
    pub(crate) allowances: u64,
    pub(crate) usage_records: u64,
    pub(crate) api_keys: u64,
    pub(crate) attachments: u64,
    pub(crate) attachment_revisions: u64,
    pub(crate) attachment_trash: u64,
    pub(crate) attachment_pending_exports: u64,
    pub(crate) attachment_completed_exports: u64,
}

pub(crate) struct ResourceAccountsRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> ResourceAccountsRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn get(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<Option<ResourceAccountRecord>, AppError> {
        validate_resource_id(resource_id)?;
        validate_account_id(account_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {ACCOUNT_COLUMNS} FROM resource_accounts \
                     WHERE id = ?1 AND resource_id = ?2"
                ),
                params![account_id, resource_id],
                account_from_row,
            )
            .optional()?)
    }

    /// Resolves an account without knowing its resource first. Used only to locate the
    /// canonical resource store for an attachment whose origin is an account.
    pub(crate) fn get_by_id(
        &self,
        account_id: &str,
    ) -> Result<Option<ResourceAccountRecord>, AppError> {
        validate_account_id(account_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {ACCOUNT_COLUMNS} FROM resource_accounts WHERE id = ?1"),
                params![account_id],
                account_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceAccountRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ACCOUNT_COLUMNS} FROM resource_accounts WHERE resource_id = ?1 \
             ORDER BY label COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![resource_id], account_from_row)?;
        let mut accounts = Vec::new();
        for account in rows {
            accounts.push(account?);
        }
        Ok(accounts)
    }

    pub(crate) fn list_all(&self) -> Result<Vec<ResourceAccountRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ACCOUNT_COLUMNS} FROM resource_accounts \
             ORDER BY resource_id, label COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], account_from_row)?;
        let mut accounts = Vec::new();
        for account in rows {
            accounts.push(account?);
        }
        Ok(accounts)
    }

    pub(crate) fn list_archived(&self) -> Result<Vec<ResourceAccountRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ACCOUNT_COLUMNS} FROM resource_accounts \
             WHERE account_status = 'archived' AND archived_at IS NOT NULL \
             ORDER BY archived_at, resource_id, label COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], account_from_row)?;
        let mut accounts = Vec::new();
        for account in rows {
            accounts.push(account?);
        }
        Ok(accounts)
    }

    pub(crate) fn create(
        &self,
        account: &ResourceAccountRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(), AppError> {
        validate_resource_id(&account.resource_id)?;
        validate_account_id(&account.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO resource_accounts (\
                id, resource_id, label, email, notes, account_status, created_at, updated_at, \
                archived_at, status_before_archive\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                account.id,
                account.resource_id,
                account.label,
                account.email,
                account.notes,
                account.account_status,
                account.created_at,
                account.updated_at,
                account.archived_at,
                account.status_before_archive,
            ],
        )?;
        insert_history(&transaction, &account.resource_id, event)?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn update(
        &self,
        account: &ResourceAccountRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(&account.resource_id)?;
        validate_account_id(&account.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_accounts SET label = ?3, email = ?4, notes = ?5, updated_at = ?6 \
             WHERE id = ?1 AND resource_id = ?2",
            params![
                account.id,
                account.resource_id,
                account.label,
                account.email,
                account.notes,
                account.updated_at,
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, &account.resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn set_status(
        &self,
        resource_id: &str,
        account_id: &str,
        status: &str,
        updated_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_account_id(account_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_accounts SET account_status = ?3, updated_at = ?4 \
             WHERE id = ?1 AND resource_id = ?2",
            params![account_id, resource_id, status, updated_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    /// Moves an ordinary account into the reversible archive state and records
    /// the prior ordinary status for deterministic restore.
    pub(crate) fn archive(
        &self,
        resource_id: &str,
        account_id: &str,
        archived_at: &str,
        status_before_archive: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_account_id(account_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_accounts SET account_status = 'archived', archived_at = ?3, \
                status_before_archive = ?4, updated_at = ?3 \
             WHERE id = ?1 AND resource_id = ?2 AND account_status <> 'archived'",
            params![account_id, resource_id, archived_at, status_before_archive],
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
        account_id: &str,
        restored_status: &str,
        restored_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_account_id(account_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_accounts SET account_status = ?3, archived_at = NULL, \
                status_before_archive = NULL, updated_at = ?4 \
             WHERE id = ?1 AND resource_id = ?2 AND account_status = 'archived'",
            params![account_id, resource_id, restored_status, restored_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn purge_with_counts(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<Option<AccountPurgeCounts>, AppError> {
        validate_resource_id(resource_id)?;
        validate_account_id(account_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let allowances: i64 = transaction.query_row(
            "SELECT count(*) FROM allowances WHERE account_id = ?1 AND resource_id = ?2",
            params![account_id, resource_id],
            |row| row.get(0),
        )?;
        let usage_records: i64 = transaction.query_row(
            "SELECT count(*) FROM usage_records WHERE resource_id = ?1 \
             AND allowance_id IN (SELECT id FROM allowances WHERE account_id = ?2)",
            params![resource_id, account_id],
            |row| row.get(0),
        )?;
        let api_keys: i64 = transaction.query_row(
            "SELECT count(*) FROM api_keys WHERE account_id = ?1 AND resource_id = ?2",
            params![account_id, resource_id],
            |row| row.get(0),
        )?;
        let attachment_counts = crate::db::attachments::finalize_scope_purge(
            &transaction,
            "account",
            account_id,
            &crate::db::utc_timestamp()?,
        )?
        .ok_or_else(AppError::database)?;
        let affected = transaction.execute(
            "DELETE FROM resource_accounts \
             WHERE id = ?1 AND resource_id = ?2 AND account_status = 'archived'",
            params![account_id, resource_id],
        )?;
        if affected != 1 {
            return Ok(None);
        }
        transaction.commit()?;
        Ok(Some(AccountPurgeCounts {
            allowances: u64::try_from(allowances).unwrap_or(0),
            usage_records: u64::try_from(usage_records).unwrap_or(0),
            api_keys: u64::try_from(api_keys).unwrap_or(0),
            attachments: u64::try_from(attachment_counts.attachments).unwrap_or(0),
            attachment_revisions: u64::try_from(attachment_counts.revisions).unwrap_or(0),
            attachment_trash: u64::try_from(attachment_counts.trash_entries).unwrap_or(0),
            attachment_pending_exports: u64::try_from(attachment_counts.pending_exports)
                .unwrap_or(0),
            attachment_completed_exports: u64::try_from(attachment_counts.completed_exports)
                .unwrap_or(0),
        }))
    }
}

const ACCOUNT_COLUMNS: &str = "id, resource_id, label, email, notes, account_status, created_at, \
    updated_at, archived_at, status_before_archive";

fn account_from_row(row: &Row<'_>) -> rusqlite::Result<ResourceAccountRecord> {
    Ok(ResourceAccountRecord {
        id: row.get(0)?,
        resource_id: row.get(1)?,
        label: row.get(2)?,
        email: row.get(3)?,
        notes: row.get(4)?,
        account_status: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        archived_at: row.get(8)?,
        status_before_archive: row.get(9)?,
    })
}

pub(crate) fn new_account_id() -> String {
    Uuid::new_v4().to_string()
}

pub(crate) fn validate_account_id(account_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(account_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid account ID"))?;
    if parsed.to_string() != account_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid account ID",
        ));
    }
    Ok(())
}
