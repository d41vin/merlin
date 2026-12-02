use serde::Deserialize;
use tauri::State;
use zeroize::Zeroizing;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::api_keys::{
    ApiKeyCreateInput, ApiKeyReveal, ApiKeyService, ApiKeySummary, ApiKeyUpdateLabelInput,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyCreateArgs {
    label: ContentFreeString,
    masked_identifier: Option<ContentFreeString>,
    secret: Zeroizing<String>,
}

impl ApiKeyCreateArgs {
    fn into_input(self) -> ApiKeyCreateInput {
        ApiKeyCreateInput {
            label: self.label.0,
            masked_identifier: self.masked_identifier.map(|value| value.0),
            secret: self.secret,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyUpdateLabelArgs {
    label: ContentFreeString,
}

impl ApiKeyUpdateLabelArgs {
    fn into_input(self) -> ApiKeyUpdateLabelInput {
        ApiKeyUpdateLabelInput {
            label: self.label.0,
        }
    }
}

pub fn create_api_key(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    input: &ApiKeyCreateInput,
) -> Result<ApiKeySummary, AppError> {
    ApiKeyService::new(database).create(resource_id, account_id, input)
}

pub fn update_api_key_label(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    key_id: &str,
    input: &ApiKeyUpdateLabelInput,
) -> Result<ApiKeySummary, AppError> {
    ApiKeyService::new(database).update_label(resource_id, account_id, key_id, input)
}

pub fn archive_api_key(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    key_id: &str,
) -> Result<ApiKeySummary, AppError> {
    ApiKeyService::new(database).archive(resource_id, account_id, key_id)
}

pub fn list_api_keys(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
) -> Result<Vec<ApiKeySummary>, AppError> {
    ApiKeyService::new(database).list(resource_id, account_id)
}

pub fn reveal_api_key(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    key_id: &str,
) -> Result<ApiKeyReveal, AppError> {
    ApiKeyService::new(database).reveal(resource_id, account_id, key_id)
}

pub fn hide_api_key(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    key_id: &str,
) -> Result<ApiKeySummary, AppError> {
    ApiKeyService::new(database).hide(resource_id, account_id, key_id)
}

pub fn copy_api_key(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    key_id: &str,
) -> Result<(), AppError> {
    ApiKeyService::new(database).copy(resource_id, account_id, key_id)
}

#[tauri::command]
pub fn api_key_create(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    input: ApiKeyCreateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ApiKeySummary, AppError> {
    create_api_key(
        database.inner(),
        &resource_id.0,
        &account_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn api_key_update_label(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    key_id: ContentFreeString,
    input: ApiKeyUpdateLabelArgs,
    database: State<'_, AppDatabase>,
) -> Result<ApiKeySummary, AppError> {
    update_api_key_label(
        database.inner(),
        &resource_id.0,
        &account_id.0,
        &key_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn api_key_archive(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    key_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ApiKeySummary, AppError> {
    archive_api_key(database.inner(), &resource_id.0, &account_id.0, &key_id.0)
}

#[tauri::command]
pub fn api_key_list(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ApiKeySummary>, AppError> {
    list_api_keys(database.inner(), &resource_id.0, &account_id.0)
}

#[tauri::command]
pub fn api_key_reveal(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    key_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ApiKeyReveal, AppError> {
    reveal_api_key(database.inner(), &resource_id.0, &account_id.0, &key_id.0)
}

#[tauri::command]
pub fn api_key_hide(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    key_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ApiKeySummary, AppError> {
    hide_api_key(database.inner(), &resource_id.0, &account_id.0, &key_id.0)
}

#[tauri::command]
pub fn api_key_copy(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    key_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    copy_api_key(database.inner(), &resource_id.0, &account_id.0, &key_id.0)
}
