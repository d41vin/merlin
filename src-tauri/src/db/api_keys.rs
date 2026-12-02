use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::resource_accounts::validate_account_id;
use crate::db::resources::{insert_history, validate_resource_id, NewHistoryEvent};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};
use crate::security::credentials::CredentialReference;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApiKeyRecord {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) account_id: String,
    pub(crate) label: String,
    pub(crate) credential_reference: String,
    pub(crate) masked_identifier: Option<String>,
    pub(crate) last_used_at: Option<String>,
    pub(crate) archived_at: Option<String>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

pub(crate) struct ApiKeysRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> ApiKeysRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn get(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
    ) -> Result<Option<ApiKeyRecord>, AppError> {
        validate_api_key_scope(resource_id, account_id, key_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {API_KEY_COLUMNS} FROM api_keys \
                     WHERE id = ?1 AND account_id = ?2 AND resource_id = ?3"
                ),
                params![key_id, account_id, resource_id],
                api_key_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ApiKeyRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {API_KEY_COLUMNS} FROM api_keys WHERE resource_id = ?1 \
             ORDER BY account_id, label COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![resource_id], api_key_from_row)?;
        let mut keys = Vec::new();
        for key in rows {
            keys.push(key?);
        }
        Ok(keys)
    }

    pub(crate) fn list_for_account(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<Vec<ApiKeyRecord>, AppError> {
        validate_resource_id(resource_id)?;
        validate_account_id(account_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {API_KEY_COLUMNS} FROM api_keys \
             WHERE resource_id = ?1 AND account_id = ?2 ORDER BY label COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![resource_id, account_id], api_key_from_row)?;
        let mut keys = Vec::new();
        for key in rows {
            keys.push(key?);
        }
        Ok(keys)
    }

    pub(crate) fn create(
        &self,
        key: &ApiKeyRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(), AppError> {
        validate_api_key_scope(&key.resource_id, &key.account_id, &key.id)?;
        // The reference is non-secret, but re-parsing keeps the storage boundary strict.
        CredentialReference::parse_production(&key.credential_reference)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO api_keys (\
                id, resource_id, account_id, label, credential_reference, masked_identifier, \
                last_used_at, archived_at, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                key.id,
                key.resource_id,
                key.account_id,
                key.label,
                key.credential_reference,
                key.masked_identifier,
                key.last_used_at,
                key.archived_at,
                key.created_at,
                key.updated_at,
            ],
        )?;
        insert_history(&transaction, &key.resource_id, event)?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn update_label(
        &self,
        key: &ApiKeyRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_api_key_scope(&key.resource_id, &key.account_id, &key.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE api_keys SET label = ?4, updated_at = ?5 \
             WHERE id = ?1 AND account_id = ?2 AND resource_id = ?3",
            params![
                key.id,
                key.account_id,
                key.resource_id,
                key.label,
                key.updated_at,
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, &key.resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn archive(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
        archived_at: &str,
        updated_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_api_key_scope(resource_id, account_id, key_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE api_keys SET archived_at = ?4, updated_at = ?5 \
             WHERE id = ?1 AND account_id = ?2 AND resource_id = ?3 AND archived_at IS NULL",
            params![key_id, account_id, resource_id, archived_at, updated_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }
}

const API_KEY_COLUMNS: &str = "id, resource_id, account_id, label, credential_reference, \
    masked_identifier, last_used_at, archived_at, created_at, updated_at";

fn api_key_from_row(row: &Row<'_>) -> rusqlite::Result<ApiKeyRecord> {
    Ok(ApiKeyRecord {
        id: row.get(0)?,
        resource_id: row.get(1)?,
        account_id: row.get(2)?,
        label: row.get(3)?,
        credential_reference: row.get(4)?,
        masked_identifier: row.get(5)?,
        last_used_at: row.get(6)?,
        archived_at: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

pub(crate) fn new_api_key_id() -> String {
    Uuid::new_v4().to_string()
}

fn validate_api_key_scope(
    resource_id: &str,
    account_id: &str,
    key_id: &str,
) -> Result<(), AppError> {
    validate_resource_id(resource_id)?;
    validate_account_id(account_id)?;
    validate_api_key_id(key_id)
}

pub(crate) fn validate_api_key_id(key_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(key_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid API key ID"))?;
    if parsed.to_string() != key_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid API key ID",
        ));
    }
    Ok(())
}
