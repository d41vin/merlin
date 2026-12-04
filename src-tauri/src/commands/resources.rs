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
use crate::services::resource_allocations::{
    ProjectResourceAllocationSummary, ResourceAllocationService, ResourceProjectAllocationSummary,
};
use crate::services::resource_attachments::{
    ResourceAttachmentExportResult, ResourceAttachmentImportOutcome, ResourceAttachmentPurgeResult,
    ResourceAttachmentQuarantineResult, ResourceAttachmentReferenceResult,
    ResourceAttachmentReplaceOutcome, ResourceAttachmentRevisionRestoreResult,
    ResourceAttachmentRevisionSummary, ResourceAttachmentService, ResourceAttachmentShareCandidate,
    ResourceAttachmentSummary, ResourceAttachmentTrashRestoreResult, ResourceAttachmentTrashResult,
    ResourceAttachmentTrashSummary,
};
use crate::services::resource_lifecycle::{
    PurgeResult, ResourceLifecycleService, TrashEntrySummary,
};
use crate::services::resource_models::{
    ModelAssociationCreateInput, ModelAssociationResult, ModelAssociationUpdateInput,
    ModelProjectAssociationSummary, ResourceModelCreateInput, ResourceModelService,
    ResourceModelSummary, ResourceModelUpdateInput,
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceModelCreateArgs {
    name: ContentFreeString,
    description: ContentFreeString,
    pricing_note: ContentFreeString,
    active: bool,
}

impl ResourceModelCreateArgs {
    fn into_input(self) -> ResourceModelCreateInput {
        ResourceModelCreateInput {
            name: self.name.0,
            description: self.description.0,
            pricing_note: self.pricing_note.0,
            active: self.active,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceModelUpdateArgs {
    name: ContentFreeString,
    description: ContentFreeString,
    pricing_note: ContentFreeString,
}

impl ResourceModelUpdateArgs {
    fn into_input(self) -> ResourceModelUpdateInput {
        ResourceModelUpdateInput {
            name: self.name.0,
            description: self.description.0,
            pricing_note: self.pricing_note.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceModelAssociationCreateArgs {
    project_id: ContentFreeString,
    relationship: ContentFreeString,
    notes: ContentFreeString,
}

impl ResourceModelAssociationCreateArgs {
    fn into_input(self) -> ModelAssociationCreateInput {
        ModelAssociationCreateInput {
            project_id: self.project_id.0,
            relationship: self.relationship.0,
            notes: self.notes.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceModelAssociationUpdateArgs {
    relationship: ContentFreeString,
    notes: ContentFreeString,
}

impl ResourceModelAssociationUpdateArgs {
    fn into_input(self) -> ModelAssociationUpdateInput {
        ModelAssociationUpdateInput {
            relationship: self.relationship.0,
            notes: self.notes.0,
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

pub fn create_resource_model(
    database: &AppDatabase,
    resource_id: &str,
    input: &ResourceModelCreateInput,
) -> Result<ResourceModelSummary, AppError> {
    ResourceModelService::new(database).create(resource_id, input)
}

pub fn update_resource_model(
    database: &AppDatabase,
    resource_id: &str,
    model_id: &str,
    input: &ResourceModelUpdateInput,
) -> Result<ResourceModelSummary, AppError> {
    ResourceModelService::new(database).update(resource_id, model_id, input)
}

pub fn set_resource_model_active(
    database: &AppDatabase,
    resource_id: &str,
    model_id: &str,
    active: bool,
) -> Result<ResourceModelSummary, AppError> {
    ResourceModelService::new(database).set_active(resource_id, model_id, active)
}

pub fn add_resource_model_association(
    database: &AppDatabase,
    resource_id: &str,
    model_id: &str,
    input: &ModelAssociationCreateInput,
) -> Result<ModelAssociationResult, AppError> {
    ResourceModelService::new(database).add_association(resource_id, model_id, input)
}

pub fn update_resource_model_association(
    database: &AppDatabase,
    resource_id: &str,
    model_id: &str,
    association_id: &str,
    input: &ModelAssociationUpdateInput,
) -> Result<ModelProjectAssociationSummary, AppError> {
    ResourceModelService::new(database).update_association(
        resource_id,
        model_id,
        association_id,
        input,
    )
}

pub fn remove_resource_model_association(
    database: &AppDatabase,
    resource_id: &str,
    model_id: &str,
    association_id: &str,
) -> Result<(), AppError> {
    ResourceModelService::new(database).remove_association(resource_id, model_id, association_id)
}

pub fn allocate_resource(
    database: &AppDatabase,
    project_id: &str,
    resource_id: &str,
    notes: &str,
) -> Result<ProjectResourceAllocationSummary, AppError> {
    ResourceAllocationService::new(database).allocate(project_id, resource_id, notes)
}

pub fn remove_resource_allocation(
    database: &AppDatabase,
    project_id: &str,
    resource_id: &str,
) -> Result<(), AppError> {
    ResourceAllocationService::new(database).unallocate(project_id, resource_id)
}

pub fn list_project_resource_allocations(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<ProjectResourceAllocationSummary>, AppError> {
    ResourceAllocationService::new(database).list_allocations_for_project(project_id)
}

pub fn list_resource_project_allocations(
    database: &AppDatabase,
    resource_id: &str,
) -> Result<Vec<ResourceProjectAllocationSummary>, AppError> {
    ResourceAllocationService::new(database).list_projects_for_resource(resource_id)
}

pub fn archive_resource(
    database: &AppDatabase,
    resource_id: &str,
    reason: Option<&str>,
) -> Result<ResourceSummary, AppError> {
    ResourceLifecycleService::new(database).archive_resource(resource_id, reason)
}

pub fn restore_resource(
    database: &AppDatabase,
    resource_id: &str,
) -> Result<ResourceSummary, AppError> {
    ResourceLifecycleService::new(database).restore_resource(resource_id)
}

pub fn archive_resource_account(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
) -> Result<ResourceAccountSummary, AppError> {
    ResourceLifecycleService::new(database).archive_account(resource_id, account_id)
}

pub fn restore_resource_account(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
) -> Result<ResourceAccountSummary, AppError> {
    ResourceLifecycleService::new(database).restore_account(resource_id, account_id)
}

pub fn trash_resource_allowance(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
    reason: Option<&str>,
) -> Result<AllowanceSummary, AppError> {
    ResourceLifecycleService::new(database).trash_allowance(resource_id, allowance_id, reason)
}

pub fn restore_resource_allowance(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
) -> Result<AllowanceSummary, AppError> {
    ResourceLifecycleService::new(database).restore_allowance(resource_id, allowance_id)
}

pub fn list_resource_trash(database: &AppDatabase) -> Result<Vec<TrashEntrySummary>, AppError> {
    ResourceLifecycleService::new(database).trash()
}

pub fn purge_resource(
    database: &AppDatabase,
    resource_id: &str,
    confirmed: bool,
) -> Result<PurgeResult, AppError> {
    ResourceLifecycleService::new(database).purge_resource(resource_id, confirmed)
}

pub fn purge_resource_account(
    database: &AppDatabase,
    resource_id: &str,
    account_id: &str,
    confirmed: bool,
) -> Result<PurgeResult, AppError> {
    ResourceLifecycleService::new(database).purge_account(resource_id, account_id, confirmed)
}

pub fn purge_resource_allowance(
    database: &AppDatabase,
    resource_id: &str,
    allowance_id: &str,
    confirmed: bool,
) -> Result<PurgeResult, AppError> {
    ResourceLifecycleService::new(database).purge_allowance(resource_id, allowance_id, confirmed)
}

pub fn list_resource_attachments(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
) -> Result<Vec<ResourceAttachmentSummary>, AppError> {
    ResourceAttachmentService::new(database).list(resource_id, account_id)
}

pub fn list_resource_attachment_share_candidates(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
) -> Result<Vec<ResourceAttachmentShareCandidate>, AppError> {
    ResourceAttachmentService::new(database).share_candidates(resource_id, account_id)
}

pub fn import_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    source_path: &str,
    display_name: Option<&str>,
    redaction_confirmed: bool,
) -> Result<ResourceAttachmentImportOutcome, AppError> {
    ResourceAttachmentService::new(database).import(
        resource_id,
        account_id,
        source_path,
        display_name,
        redaction_confirmed,
    )
}

pub fn add_resource_attachment_reference(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
) -> Result<ResourceAttachmentReferenceResult, AppError> {
    ResourceAttachmentService::new(database).add_reference(resource_id, account_id, attachment_id)
}

pub fn remove_resource_attachment_reference(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
) -> Result<ResourceAttachmentReferenceResult, AppError> {
    ResourceAttachmentService::new(database).remove_reference(
        resource_id,
        account_id,
        attachment_id,
    )
}

pub fn read_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
) -> Result<crate::services::resource_attachments::ResourceAttachmentContent, AppError> {
    ResourceAttachmentService::new(database).read(resource_id, account_id, attachment_id)
}

pub fn export_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
    destination_directory: &str,
) -> Result<ResourceAttachmentExportResult, AppError> {
    ResourceAttachmentService::new(database).export(
        resource_id,
        account_id,
        attachment_id,
        destination_directory,
    )
}

pub fn quarantine_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
) -> Result<ResourceAttachmentQuarantineResult, AppError> {
    ResourceAttachmentService::new(database).quarantine(resource_id, account_id, attachment_id)
}

pub fn purge_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
) -> Result<ResourceAttachmentPurgeResult, AppError> {
    ResourceAttachmentService::new(database).purge(resource_id, account_id, attachment_id)
}

pub fn replace_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
    source_path: &str,
    redaction_confirmed: bool,
) -> Result<ResourceAttachmentReplaceOutcome, AppError> {
    ResourceAttachmentService::new(database).replace(
        resource_id,
        account_id,
        attachment_id,
        source_path,
        redaction_confirmed,
    )
}

pub fn list_resource_attachment_revisions(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
) -> Result<Vec<ResourceAttachmentRevisionSummary>, AppError> {
    ResourceAttachmentService::new(database).list_revisions(resource_id, account_id, attachment_id)
}

pub fn restore_resource_attachment_revision(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
    revision_id: &str,
) -> Result<ResourceAttachmentRevisionRestoreResult, AppError> {
    ResourceAttachmentService::new(database).restore_revision(
        resource_id,
        account_id,
        attachment_id,
        revision_id,
    )
}

pub fn trash_resource_attachment(
    database: &AppDatabase,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
    confirmed: bool,
) -> Result<ResourceAttachmentTrashResult, AppError> {
    ResourceAttachmentService::new(database).trash(
        resource_id,
        account_id,
        attachment_id,
        confirmed,
    )
}

pub fn list_resource_attachment_trash(
    database: &AppDatabase,
    resource_id: &str,
) -> Result<Vec<ResourceAttachmentTrashSummary>, AppError> {
    ResourceAttachmentService::new(database).list_trash(resource_id)
}

pub fn restore_resource_attachment_trash(
    database: &AppDatabase,
    trash_id: &str,
) -> Result<ResourceAttachmentTrashRestoreResult, AppError> {
    ResourceAttachmentService::new(database).restore_trash(trash_id)
}

pub fn purge_resource_attachment_trash(
    database: &AppDatabase,
    trash_id: &str,
    confirmed: bool,
) -> Result<ResourceAttachmentPurgeResult, AppError> {
    ResourceAttachmentService::new(database).purge_trash(trash_id, confirmed)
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

#[tauri::command]
pub fn resource_model_create(
    resource_id: ContentFreeString,
    input: ResourceModelCreateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ResourceModelSummary, AppError> {
    create_resource_model(database.inner(), &resource_id.0, &input.into_input())
}

#[tauri::command]
pub fn resource_model_update(
    resource_id: ContentFreeString,
    model_id: ContentFreeString,
    input: ResourceModelUpdateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ResourceModelSummary, AppError> {
    update_resource_model(
        database.inner(),
        &resource_id.0,
        &model_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn resource_model_active(
    resource_id: ContentFreeString,
    model_id: ContentFreeString,
    active: bool,
    database: State<'_, AppDatabase>,
) -> Result<ResourceModelSummary, AppError> {
    set_resource_model_active(database.inner(), &resource_id.0, &model_id.0, active)
}

#[tauri::command]
pub fn resource_model_association_add(
    resource_id: ContentFreeString,
    model_id: ContentFreeString,
    input: ResourceModelAssociationCreateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ModelAssociationResult, AppError> {
    add_resource_model_association(
        database.inner(),
        &resource_id.0,
        &model_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn resource_model_association_update(
    resource_id: ContentFreeString,
    model_id: ContentFreeString,
    association_id: ContentFreeString,
    input: ResourceModelAssociationUpdateArgs,
    database: State<'_, AppDatabase>,
) -> Result<ModelProjectAssociationSummary, AppError> {
    update_resource_model_association(
        database.inner(),
        &resource_id.0,
        &model_id.0,
        &association_id.0,
        &input.into_input(),
    )
}

#[tauri::command]
pub fn resource_model_association_remove(
    resource_id: ContentFreeString,
    model_id: ContentFreeString,
    association_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    remove_resource_model_association(
        database.inner(),
        &resource_id.0,
        &model_id.0,
        &association_id.0,
    )
}

#[tauri::command]
pub fn resource_allocation_allocate(
    project_id: ContentFreeString,
    resource_id: ContentFreeString,
    notes: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ProjectResourceAllocationSummary, AppError> {
    allocate_resource(database.inner(), &project_id.0, &resource_id.0, &notes.0)
}

#[tauri::command]
pub fn resource_allocation_remove(
    project_id: ContentFreeString,
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    remove_resource_allocation(database.inner(), &project_id.0, &resource_id.0)
}

#[tauri::command]
pub fn project_resource_allocations_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ProjectResourceAllocationSummary>, AppError> {
    list_project_resource_allocations(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn resource_project_allocations_list(
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ResourceProjectAllocationSummary>, AppError> {
    list_resource_project_allocations(database.inner(), &resource_id.0)
}

#[tauri::command]
pub fn resource_archive(
    resource_id: ContentFreeString,
    reason: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<ResourceSummary, AppError> {
    archive_resource(
        database.inner(),
        &resource_id.0,
        reason.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn resource_restore(
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceSummary, AppError> {
    restore_resource(database.inner(), &resource_id.0)
}

#[tauri::command]
pub fn resource_account_archive(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAccountSummary, AppError> {
    archive_resource_account(database.inner(), &resource_id.0, &account_id.0)
}

#[tauri::command]
pub fn resource_account_restore(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAccountSummary, AppError> {
    restore_resource_account(database.inner(), &resource_id.0, &account_id.0)
}

#[tauri::command]
pub fn resource_allowance_trash(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    reason: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<AllowanceSummary, AppError> {
    trash_resource_allowance(
        database.inner(),
        &resource_id.0,
        &allowance_id.0,
        reason.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn resource_allowance_restore(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<AllowanceSummary, AppError> {
    restore_resource_allowance(database.inner(), &resource_id.0, &allowance_id.0)
}

#[tauri::command]
pub fn resource_trash_list(
    database: State<'_, AppDatabase>,
) -> Result<Vec<TrashEntrySummary>, AppError> {
    list_resource_trash(database.inner())
}

#[tauri::command]
pub fn resource_purge(
    resource_id: ContentFreeString,
    confirm: bool,
    database: State<'_, AppDatabase>,
) -> Result<PurgeResult, AppError> {
    purge_resource(database.inner(), &resource_id.0, confirm)
}

#[tauri::command]
pub fn resource_account_purge(
    resource_id: ContentFreeString,
    account_id: ContentFreeString,
    confirm: bool,
    database: State<'_, AppDatabase>,
) -> Result<PurgeResult, AppError> {
    purge_resource_account(database.inner(), &resource_id.0, &account_id.0, confirm)
}

#[tauri::command]
pub fn resource_allowance_purge(
    resource_id: ContentFreeString,
    allowance_id: ContentFreeString,
    confirm: bool,
    database: State<'_, AppDatabase>,
) -> Result<PurgeResult, AppError> {
    purge_resource_allowance(database.inner(), &resource_id.0, &allowance_id.0, confirm)
}

#[tauri::command]
pub fn resource_attachment_list(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ResourceAttachmentSummary>, AppError> {
    list_resource_attachments(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn resource_attachment_share_candidates(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ResourceAttachmentShareCandidate>, AppError> {
    list_resource_attachment_share_candidates(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
    )
}

#[tauri::command]
pub fn resource_attachment_import(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    source_path: ContentFreeString,
    display_name: Option<String>,
    redaction_confirmed: bool,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentImportOutcome, AppError> {
    import_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &source_path.0,
        display_name.as_deref(),
        redaction_confirmed,
    )
}

#[tauri::command]
pub fn resource_attachment_reference_add(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentReferenceResult, AppError> {
    add_resource_attachment_reference(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
    )
}

#[tauri::command]
pub fn resource_attachment_reference_remove(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentReferenceResult, AppError> {
    remove_resource_attachment_reference(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
    )
}

#[tauri::command]
pub fn resource_attachment_read(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<tauri::ipc::Response, AppError> {
    let content = read_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
    )?;
    Ok(tauri::ipc::Response::new(content.bytes))
}

#[tauri::command]
pub fn resource_attachment_export(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    destination_directory: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentExportResult, AppError> {
    export_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
        &destination_directory.0,
    )
}

#[tauri::command]
pub fn resource_attachment_quarantine(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentQuarantineResult, AppError> {
    quarantine_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
    )
}

#[tauri::command]
pub fn resource_attachment_purge(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentPurgeResult, AppError> {
    purge_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
    )
}

#[tauri::command]
pub fn resource_attachment_replace(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    source_path: ContentFreeString,
    redaction_confirmed: bool,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentReplaceOutcome, AppError> {
    replace_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
        &source_path.0,
        redaction_confirmed,
    )
}

#[tauri::command]
pub fn resource_attachment_revisions(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ResourceAttachmentRevisionSummary>, AppError> {
    list_resource_attachment_revisions(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
    )
}

#[tauri::command]
pub fn resource_attachment_revision_restore(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    revision_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentRevisionRestoreResult, AppError> {
    restore_resource_attachment_revision(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
        &revision_id.0,
    )
}

#[tauri::command]
pub fn resource_attachment_trash(
    resource_id: ContentFreeString,
    account_id: Option<ContentFreeString>,
    attachment_id: ContentFreeString,
    confirm: bool,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentTrashResult, AppError> {
    trash_resource_attachment(
        database.inner(),
        &resource_id.0,
        account_id.as_ref().map(|value| value.0.as_str()),
        &attachment_id.0,
        confirm,
    )
}

#[tauri::command]
pub fn resource_attachment_trash_list(
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<ResourceAttachmentTrashSummary>, AppError> {
    list_resource_attachment_trash(database.inner(), &resource_id.0)
}

#[tauri::command]
pub fn resource_attachment_trash_restore(
    trash_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentTrashRestoreResult, AppError> {
    restore_resource_attachment_trash(database.inner(), &trash_id.0)
}

#[tauri::command]
pub fn resource_attachment_trash_purge(
    trash_id: ContentFreeString,
    confirm: bool,
    database: State<'_, AppDatabase>,
) -> Result<ResourceAttachmentPurgeResult, AppError> {
    purge_resource_attachment_trash(database.inner(), &trash_id.0, confirm)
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
