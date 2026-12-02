use serde::Deserialize;
use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};
use crate::services::allowances::{
    AllowanceCreateInput, AllowanceService, AllowanceStatusFilter, AllowanceSummary,
    AllowanceUpdateInput,
};
use crate::services::resource_accounts::{
    ResourceAccountCreateInput, ResourceAccountService, ResourceAccountSummary,
    ResourceAccountUpdateInput,
};
use crate::services::resources::{
    OwnershipStatus, ReadinessState, ResourceCategory, ResourceCreateInput, ResourceCreateResult,
    ResourceDetail, ResourceListFilters, ResourceReferenceSummary, ResourceService,
    ResourceSummary, ResourceUpdateInput,
};
use crate::services::usage::{
    AllowanceVerifyInput, UsageRecordCreateInput, UsageRecordSummary, UsageService,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceListFiltersArgs {
    search: Option<ContentFreeString>,
    category: Option<ContentFreeString>,
    ownership: Option<ContentFreeString>,
    readiness: Option<ContentFreeString>,
    allowance_status: Option<ContentFreeString>,
}

impl ResourceListFiltersArgs {
    fn into_filters(self) -> Result<ResourceListFilters, AppError> {
        let category = self
            .category
            .map(|value| {
                ResourceCategory::parse(&value.0)
                    .ok_or_else(|| invalid_filter("resource category filter is invalid"))
            })
            .transpose()?;
        let ownership = self
            .ownership
            .map(|value| {
                OwnershipStatus::parse(&value.0)
                    .ok_or_else(|| invalid_filter("resource ownership filter is invalid"))
            })
            .transpose()?;
        let readiness = self
            .readiness
            .map(|value| {
                ReadinessState::parse(&value.0)
                    .ok_or_else(|| invalid_filter("resource readiness filter is invalid"))
            })
            .transpose()?;
        let allowance_status = self
            .allowance_status
            .map(|value| {
                AllowanceStatusFilter::parse(&value.0)
                    .ok_or_else(|| invalid_filter("allowance status filter is invalid"))
            })
            .transpose()?;
        Ok(ResourceListFilters {
            search: self.search.map(|value| value.0),
            category,
            ownership,
            readiness,
            allowance_status,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceCreateArgs {
    name: ContentFreeString,
    description: ContentFreeString,
    category: ContentFreeString,
    ownership: ContentFreeString,
    product_info: ContentFreeString,
    source_url: Option<ContentFreeString>,
}

impl ResourceCreateArgs {
    fn into_input(self) -> ResourceCreateInput {
        ResourceCreateInput {
            name: self.name.0,
            description: self.description.0,
            category: self.category.0,
            ownership: self.ownership.0,
            product_info: self.product_info.0,
            source_url: self.source_url.map(|value| value.0),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceUpdateArgs {
    name: ContentFreeString,
    description: ContentFreeString,
    category: ContentFreeString,
    product_info: ContentFreeString,
    source_url: Option<ContentFreeString>,
}

impl ResourceUpdateArgs {
    fn into_input(self) -> ResourceUpdateInput {
        ResourceUpdateInput {
            name: self.name.0,
            description: self.description.0,
            category: self.category.0,
            product_info: self.product_info.0,
            source_url: self.source_url.map(|value| value.0),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAccountCreateArgs {
    label: ContentFreeString,
    email: Option<ContentFreeString>,
    notes: ContentFreeString,
    status: ContentFreeString,
}

impl ResourceAccountCreateArgs {
    fn into_input(self) -> ResourceAccountCreateInput {
        ResourceAccountCreateInput {
            label: self.label.0,
            email: self.email.map(|value| value.0),
            notes: self.notes.0,
            status: self.status.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAccountUpdateArgs {
    label: ContentFreeString,
    email: Option<ContentFreeString>,
    notes: ContentFreeString,
}

impl ResourceAccountUpdateArgs {
    fn into_input(self) -> ResourceAccountUpdateInput {
        ResourceAccountUpdateInput {
            label: self.label.0,
            email: self.email.map(|value| value.0),
            notes: self.notes.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAllowanceCreateArgs {
    name: ContentFreeString,
    scope: ContentFreeString,
    account_id: Option<ContentFreeString>,
    overrides_allowance_id: Option<ContentFreeString>,
    initial_amount: Option<ContentFreeString>,
    consumed_amount: Option<ContentFreeString>,
    remaining_amount: Option<ContentFreeString>,
    unit: ContentFreeString,
    reset_type: ContentFreeString,
    reset_at: Option<ContentFreeString>,
    expires_at: Option<ContentFreeString>,
    status: ContentFreeString,
    aggregation_group: Option<ContentFreeString>,
    aggregation_basis: Option<ContentFreeString>,
    notes: ContentFreeString,
}

impl ResourceAllowanceCreateArgs {
    fn into_input(self) -> AllowanceCreateInput {
        AllowanceCreateInput {
            name: self.name.0,
            scope: self.scope.0,
            account_id: self.account_id.map(|value| value.0),
            overrides_allowance_id: self.overrides_allowance_id.map(|value| value.0),
            initial_amount: self.initial_amount.map(|value| value.0),
            consumed_amount: self.consumed_amount.map(|value| value.0),
            remaining_amount: self.remaining_amount.map(|value| value.0),
            unit: self.unit.0,
            reset_type: self.reset_type.0,
            reset_at: self.reset_at.map(|value| value.0),
            expires_at: self.expires_at.map(|value| value.0),
            status: self.status.0,
            aggregation_group: self.aggregation_group.map(|value| value.0),
            aggregation_basis: self.aggregation_basis.map(|value| value.0),
            notes: self.notes.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAllowanceUpdateArgs {
    name: ContentFreeString,
    scope: ContentFreeString,
    account_id: Option<ContentFreeString>,
    overrides_allowance_id: Option<ContentFreeString>,
    initial_amount: Option<ContentFreeString>,
    consumed_amount: Option<ContentFreeString>,
    remaining_amount: Option<ContentFreeString>,
    unit: ContentFreeString,
    reset_type: ContentFreeString,
    reset_at: Option<ContentFreeString>,
    expires_at: Option<ContentFreeString>,
    aggregation_group: Option<ContentFreeString>,
    aggregation_basis: Option<ContentFreeString>,
    notes: ContentFreeString,
}

impl ResourceAllowanceUpdateArgs {
    fn into_input(self) -> AllowanceUpdateInput {
        AllowanceUpdateInput {
            name: self.name.0,
            scope: self.scope.0,
            account_id: self.account_id.map(|value| value.0),
            overrides_allowance_id: self.overrides_allowance_id.map(|value| value.0),
            initial_amount: self.initial_amount.map(|value| value.0),
            consumed_amount: self.consumed_amount.map(|value| value.0),
            remaining_amount: self.remaining_amount.map(|value| value.0),
            unit: self.unit.0,
            reset_type: self.reset_type.0,
            reset_at: self.reset_at.map(|value| value.0),
            expires_at: self.expires_at.map(|value| value.0),
            aggregation_group: self.aggregation_group.map(|value| value.0),
            aggregation_basis: self.aggregation_basis.map(|value| value.0),
            notes: self.notes.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceUsageRecordArgs {
    amount: ContentFreeString,
    recorded_at: Option<ContentFreeString>,
    stated_remaining_amount: Option<ContentFreeString>,
    notes: ContentFreeString,
}

impl ResourceUsageRecordArgs {
    fn into_input(self) -> UsageRecordCreateInput {
        UsageRecordCreateInput {
            amount: self.amount.0,
            recorded_at: self.recorded_at.map(|value| value.0),
            stated_remaining_amount: self.stated_remaining_amount.map(|value| value.0),
            notes: self.notes.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAllowanceVerifyArgs {
    verified_at: Option<ContentFreeString>,
    initial_amount: Option<ContentFreeString>,
    consumed_amount: Option<ContentFreeString>,
    remaining_amount: Option<ContentFreeString>,
}

impl ResourceAllowanceVerifyArgs {
    fn into_input(self) -> AllowanceVerifyInput {
        AllowanceVerifyInput {
            verified_at: self.verified_at.map(|value| value.0),
            initial_amount: self.initial_amount.map(|value| value.0),
            consumed_amount: self.consumed_amount.map(|value| value.0),
            remaining_amount: self.remaining_amount.map(|value| value.0),
        }
    }
}

pub fn list_resources(
    database: &AppDatabase,
    filters: &ResourceListFilters,
) -> Result<Vec<ResourceSummary>, AppError> {
    ResourceService::new(database).list(filters)
}

pub fn get_resource(database: &AppDatabase, resource_id: &str) -> Result<ResourceDetail, AppError> {
    ResourceService::new(database).get(resource_id)
}

pub fn create_resource(
    database: &AppDatabase,
    input: &ResourceCreateInput,
) -> Result<ResourceCreateResult, AppError> {
    ResourceService::new(database).create(input)
}

pub fn update_resource(
    database: &AppDatabase,
    resource_id: &str,
    input: &ResourceUpdateInput,
) -> Result<ResourceSummary, AppError> {
    ResourceService::new(database).update(resource_id, input)
}

pub fn claim_resource(
    database: &AppDatabase,
    resource_id: &str,
) -> Result<ResourceSummary, AppError> {
    ResourceService::new(database).claim(resource_id)
}

pub fn add_resource_reference(
    database: &AppDatabase,
    resource_id: &str,
    label: &str,
    url: &str,
) -> Result<ResourceReferenceSummary, AppError> {
    ResourceService::new(database).add_reference(resource_id, label, url)
}

pub fn remove_resource_reference(
    database: &AppDatabase,
    resource_id: &str,
    reference_id: &str,
) -> Result<(), AppError> {
    ResourceService::new(database).remove_reference(resource_id, reference_id)
}

pub fn create_resource_account(
    database: &AppDatabase,
    resource_id: &str,
    input: &ResourceAccountCreateInput,
) -> Result<ResourceAccountSummary, AppError> {
    ResourceAccountService::new(database).create(resource_id, input)
}

pub fn update_resource_account(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    input: &ResourceAccountUpdateInput,
) -> Result<ResourceAccountSummary, AppError> {
    ResourceAccountService::new(database).update(resource_id, account_id, input)
}

pub fn set_resource_account_status(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    status: &str,
) -> Result<ResourceAccountSummary, AppError> {
    ResourceAccountService::new(database).set_status(resource_id, account_id, status)
}

pub fn create_resource_allowance(
    database: &AppDatabase,
    resource_id: &str,
    input: &AllowanceCreateInput,
) -> Result<AllowanceSummary, AppError> {
    AllowanceService::new(database).create(resource_id, input)
}

pub fn update_resource_allowance(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
    input: &AllowanceUpdateInput,
) -> Result<AllowanceSummary, AppError> {
    AllowanceService::new(database).update(resource_id, allowance_id, input)
}

pub fn set_resource_allowance_status(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
    status: &str,
) -> Result<AllowanceSummary, AppError> {
    AllowanceService::new(database).set_status(resource_id, allowance_id, status)
}

pub fn record_resource_usage(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
    input: &UsageRecordCreateInput,
) -> Result<UsageRecordSummary, AppError> {
    UsageService::new(database).record_usage(resource_id, allowance_id, input)
}

pub fn verify_resource_allowance(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
    input: &AllowanceVerifyInput,
) -> Result<AllowanceSummary, AppError> {
    UsageService::new(database).verify_allowance(resource_id, allowance_id, input)
}

fn invalid_filter(message: &str) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

#[tauri::command]
pub fn resources_list(
    filters: Option<ResourceListFiltersArgs>,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ResourceSummary>, AppError> {
    let filters = filters
        .map(ResourceListFiltersArgs::into_filters)
        .transpose()?
        .unwrap_or_default();
    list_resources(database.inner(), &filters)
}

#[tauri::command]
pub fn resource_get(
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceDetail, AppError> {
    get_resource(database.inner(), &resource_id.0)
}

#[tauri::command]
pub fn resource_create(
    input: ResourceCreateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ResourceCreateResult, AppError> {
    create_resource(database.inner(), &input.into_input())
}

#[tauri::command]
pub fn resource_update(
    resource_id: ContentFreeString,
    input: ResourceUpdateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ResourceSummary, AppError> {
    update_resource(database.inner(), &resource_id.0, &input.into_input())
}

#[tauri::command]
pub fn resource_claim(
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceSummary, AppError> {
    claim_resource(database.inner(), &resource_id.0)
}

#[tauri::command]
pub fn resource_reference_add(
    resource_id: ContentFreeString,
    label: ContentFreeString,
    url: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceReferenceSummary, AppError> {
    add_resource_reference(database.inner(), &resource_id.0, &label.0, &url.0)
}

#[tauri::command]
pub fn resource_reference_remove(
    resource_id: ContentFreeString,
    reference_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    remove_resource_reference(database.inner(), &resource_id.0, &reference_id.0)
}

#[tauri::command]
pub fn resource_account_create(
    resource_id: ContentFreeString,
    input: ResourceAccountCreateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAccountSummary, AppError> {
    create_resource_account(database.inner(), &resource_id.0, &input.into_input())
}

#[tauri::command]
pub fn resource_account_update(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    input: ResourceAccountUpdateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAccountSummary, AppError> {
    update_resource_account(
        database.inner(),
        &resource_id.0,
        &account_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn resource_account_status(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    status: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAccountSummary, AppError> {
    set_resource_account_status(database.inner(), &resource_id.0, &account_id.0, &status.0)
}

#[tauri::command]
pub fn resource_allowance_create(
    resource_id: ContentFreeString,
    input: ResourceAllowanceCreateArgs,
    database: State<'_, AppDatabase>,
) -> Result<AllowanceSummary, AppError> {
    create_resource_allowance(database.inner(), &resource_id.0, &input.into_input())
}

#[tauri::command]
pub fn resource_allowance_update(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    input: ResourceAllowanceUpdateArgs,
    database: State<'_, AppDatabase>,
) -> Result<AllowanceSummary, AppError> {
    update_resource_allowance(
        database.inner(),
        &resource_id.0,
        &allowance_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn resource_allowance_status(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    status: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AllowanceSummary, AppError> {
    set_resource_allowance_status(database.inner(), &resource_id.0, &allowance_id.0, &status.0)
}

#[tauri::command]
pub fn resource_usage_record_create(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    input: ResourceUsageRecordArgs,
    database: State<'_, AppDatabase>,
) -> Result<UsageRecordSummary, AppError> {
    record_resource_usage(
        database.inner(),
        &resource_id.0,
        &allowance_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn resource_allowance_verify(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    input: ResourceAllowanceVerifyArgs,
    database: State<'_, AppDatabase>,
) -> Result<AllowanceSummary, AppError> {
    verify_resource_allowance(
        database.inner(),
        &resource_id.0,
        &allowance_id.0,
        &input.into_input(),
    )
}

#[cfg(test)]
mod tests {
    use super::{ContentFreeString, ResourceListFiltersArgs};
    use crate::error::AppErrorCode;

    fn text(value: &str) -> ContentFreeString {
        ContentFreeString(value.to_owned())
    }

    #[test]
    fn list_filter_args_accept_only_fixed_category_ownership_and_readiness_values() {
        let filters = ResourceListFiltersArgs {
            search: Some(text(" copilot ")),
            category: Some(text("ai_coding")),
            ownership: Some(text("owned")),
            readiness: Some(text("unknown")),
            allowance_status: Some(text("expiring")),
        }
        .into_filters()
        .expect("valid filters");
        assert_eq!(filters.search.as_deref(), Some(" copilot "));

        for args in [
            ResourceListFiltersArgs {
                search: None,
                category: Some(text("custom")),
                ownership: None,
                readiness: None,
                allowance_status: None,
            },
            ResourceListFiltersArgs {
                search: None,
                category: None,
                ownership: Some(text("leased")),
                readiness: None,
                allowance_status: None,
            },
            ResourceListFiltersArgs {
                search: None,
                category: None,
                ownership: None,
                readiness: Some(text("ready")),
                allowance_status: None,
            },
            ResourceListFiltersArgs {
                search: None,
                category: None,
                ownership: None,
                readiness: None,
                allowance_status: Some(text("verified")),
            },
        ] {
            assert_eq!(
                args.into_filters().expect_err("invalid filter").code,
                AppErrorCode::InvalidResource
            );
        }
    }
}
