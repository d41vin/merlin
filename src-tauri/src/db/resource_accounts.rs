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
                id, resource_id, label, email, notes, account_status, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                account.id,
                account.resource_id,
                account.label,
                account.email,
                account.notes,
                account.account_status,
                account.created_at,
                account.updated_at,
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
}

const ACCOUNT_COLUMNS: &str =
    "id, resource_id, label, email, notes, account_status, created_at, updated_at";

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
