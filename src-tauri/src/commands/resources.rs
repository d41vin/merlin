use serde::Deserialize;
use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};
use crate::services::resources::{
    OwnershipStatus, ReadinessState, ResourceCategory, ResourceCreateInput, ResourceCreateResult,
    ResourceDetail, ResourceListFilters, ResourceReferenceSummary, ResourceService,
    ResourceSummary, ResourceUpdateInput,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceListFiltersArgs {
    search: Option<ContentFreeString>,
    category: Option<ContentFreeString>,
    ownership: Option<ContentFreeString>,
    readiness: Option<ContentFreeString>,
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
        Ok(ResourceListFilters {
            search: self.search.map(|value| value.0),
            category,
            ownership,
            readiness,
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
            },
            ResourceListFiltersArgs {
                search: None,
                category: None,
                ownership: Some(text("leased")),
                readiness: None,
            },
            ResourceListFiltersArgs {
                search: None,
                category: None,
                ownership: None,
                readiness: Some(text("ready")),
            },
        ] {
            assert_eq!(
                args.into_filters().expect_err("invalid filter").code,
                AppErrorCode::InvalidResource
            );
        }
    }
}
