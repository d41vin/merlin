use std::collections::{HashMap, HashSet};

use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db::allowances::AllowancesRepository;
use crate::db::api_keys::ApiKeysRepository;
use crate::db::launch_actions::{LaunchActionRecord, LaunchActionsRepository, LaunchRoutePresence};
use crate::db::resource_accounts::{ResourceAccountRecord, ResourceAccountsRepository};
use crate::db::resources::{
    NewHistoryEvent, ResourceHistoryEventRecord, ResourceRecord, ResourceReferenceRecord,
    ResourcesRepository,
};
use crate::db::usage::UsageRepository;
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::aggregation::{build_aggregates, AllowanceAggregate};
use crate::services::allowances::{
    summarize_records, AllowanceCapacity, AllowanceScope, AllowanceStatusFilter, AllowanceSummary,
    ResourceAllowanceListSummary,
};
use crate::services::api_keys::ApiKeySummary;
use crate::services::launch::ValidatedHttpsUrl;
use crate::services::launch_actions::LaunchActionSummary;
use crate::services::readiness::{
    combined_capacity, AccessRouteState, AccountReadiness, ReadinessInput,
};
use crate::services::resource_accounts::{AccountStatus, ResourceAccountSummary};
use crate::services::resource_models::{
    ModelProjectChoice, ResourceModelService, ResourceModelSummary,
};
use crate::services::usage::UsageRecordSummary;

pub use crate::services::readiness::derive_readiness;

const MAX_NAME_LENGTH: usize = 120;
const MAX_DESCRIPTION_LENGTH: usize = 10_000;
const MAX_REFERENCE_LABEL_LENGTH: usize = 120;

const EVENT_RESOURCE_CREATED: &str = "resource_created";
const EVENT_RESOURCE_UPDATED: &str = "resource_updated";
const EVENT_RESOURCE_CLAIMED: &str = "resource_claimed";
const EVENT_REFERENCE_ADDED: &str = "reference_added";
const EVENT_REFERENCE_REMOVED: &str = "reference_removed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceCategory {
    AiCoding,
    LlmApi,
    OtherDeveloper,
}

impl ResourceCategory {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "ai_coding" => Some(Self::AiCoding),
            "llm_api" => Some(Self::LlmApi),
            "other_developer" => Some(Self::OtherDeveloper),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::AiCoding => "ai_coding",
            Self::LlmApi => "llm_api",
            Self::OtherDeveloper => "other_developer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnershipStatus {
    Potential,
    Owned,
    Archived,
}

impl OwnershipStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "potential" => Some(Self::Potential),
            "owned" => Some(Self::Owned),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Potential => "potential",
            Self::Owned => "owned",
            Self::Archived => "archived",
        }
    }
}

/// Readiness is derived on read and is never stored on a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadinessState {
    Available,
    Unavailable,
    Unknown,
}

impl ReadinessState {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "available" => Some(Self::Available),
            "unavailable" => Some(Self::Unavailable),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceHistoryEventType {
    ResourceCreated,
    ResourceUpdated,
    ResourceClaimed,
    ResourceArchived,
    ResourceRestored,
    ResourceAllocated,
    ResourceUnallocated,
    ReferenceAdded,
    ReferenceRemoved,
    AccountCreated,
    AccountUpdated,
    AccountStatusChanged,
    AccountArchived,
    AccountRestored,
    AllowanceCreated,
    AllowanceUpdated,
    AllowanceStatusChanged,
    AllowanceTrashed,
    AllowanceRestored,
    UsageRecorded,
    AllowanceVerified,
    CredentialCreated,
    CredentialUpdated,
    CredentialArchived,
    ModelCreated,
    ModelUpdated,
    ModelActiveChanged,
    ModelAssociationAdded,
    ModelAssociationUpdated,
    ModelAssociationRemoved,
}

impl ResourceHistoryEventType {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            EVENT_RESOURCE_CREATED => Some(Self::ResourceCreated),
            EVENT_RESOURCE_UPDATED => Some(Self::ResourceUpdated),
            EVENT_RESOURCE_CLAIMED => Some(Self::ResourceClaimed),
            "resource_archived" => Some(Self::ResourceArchived),
            "resource_restored" => Some(Self::ResourceRestored),
            "resource_allocated" => Some(Self::ResourceAllocated),
            "resource_unallocated" => Some(Self::ResourceUnallocated),
            EVENT_REFERENCE_ADDED => Some(Self::ReferenceAdded),
            EVENT_REFERENCE_REMOVED => Some(Self::ReferenceRemoved),
            "account_created" => Some(Self::AccountCreated),
            "account_updated" => Some(Self::AccountUpdated),
            "account_status_changed" => Some(Self::AccountStatusChanged),
            "account_archived" => Some(Self::AccountArchived),
            "account_restored" => Some(Self::AccountRestored),
            "allowance_created" => Some(Self::AllowanceCreated),
            "allowance_updated" => Some(Self::AllowanceUpdated),
            "allowance_status_changed" => Some(Self::AllowanceStatusChanged),
            "allowance_trashed" => Some(Self::AllowanceTrashed),
            "allowance_restored" => Some(Self::AllowanceRestored),
            "usage_recorded" => Some(Self::UsageRecorded),
            "allowance_verified" => Some(Self::AllowanceVerified),
            "credential_created" => Some(Self::CredentialCreated),
            "credential_updated" => Some(Self::CredentialUpdated),
            "credential_archived" => Some(Self::CredentialArchived),
            "model_created" => Some(Self::ModelCreated),
            "model_updated" => Some(Self::ModelUpdated),
            "model_active_changed" => Some(Self::ModelActiveChanged),
            "model_association_added" => Some(Self::ModelAssociationAdded),
            "model_association_updated" => Some(Self::ModelAssociationUpdated),
            "model_association_removed" => Some(Self::ModelAssociationRemoved),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::ResourceCreated => EVENT_RESOURCE_CREATED,
            Self::ResourceUpdated => EVENT_RESOURCE_UPDATED,
            Self::ResourceClaimed => EVENT_RESOURCE_CLAIMED,
            Self::ResourceArchived => "resource_archived",
            Self::ResourceRestored => "resource_restored",
            Self::ResourceAllocated => "resource_allocated",
            Self::ResourceUnallocated => "resource_unallocated",
            Self::ReferenceAdded => EVENT_REFERENCE_ADDED,
            Self::ReferenceRemoved => EVENT_REFERENCE_REMOVED,
            Self::AccountCreated => "account_created",
            Self::AccountUpdated => "account_updated",
            Self::AccountStatusChanged => "account_status_changed",
            Self::AccountArchived => "account_archived",
            Self::AccountRestored => "account_restored",
            Self::AllowanceCreated => "allowance_created",
            Self::AllowanceUpdated => "allowance_updated",
            Self::AllowanceStatusChanged => "allowance_status_changed",
            Self::AllowanceTrashed => "allowance_trashed",
            Self::AllowanceRestored => "allowance_restored",
            Self::UsageRecorded => "usage_recorded",
            Self::AllowanceVerified => "allowance_verified",
            Self::CredentialCreated => "credential_created",
            Self::CredentialUpdated => "credential_updated",
            Self::CredentialArchived => "credential_archived",
            Self::ModelCreated => "model_created",
            Self::ModelUpdated => "model_updated",
            Self::ModelActiveChanged => "model_active_changed",
            Self::ModelAssociationAdded => "model_association_added",
            Self::ModelAssociationUpdated => "model_association_updated",
            Self::ModelAssociationRemoved => "model_association_removed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: ResourceCategory,
    pub ownership: OwnershipStatus,
    pub readiness: ReadinessState,
    pub allowance_summary: Option<ResourceAllowanceListSummary>,
    pub product_info: String,
    pub source_url: Option<String>,
    pub claimed_at: Option<String>,
    pub archived_at: Option<String>,
    pub archive_reason: Option<String>,
    pub status_before_archive: Option<OwnershipStatus>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceReferenceSummary {
    pub id: String,
    pub label: String,
    pub url: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceHistorySummary {
    pub id: String,
    pub event_type: ResourceHistoryEventType,
    pub summary: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDetail {
    pub resource: ResourceSummary,
    pub references: Vec<ResourceReferenceSummary>,
    pub accounts: Vec<ResourceAccountSummary>,
    pub api_keys: Vec<ApiKeySummary>,
    pub shared_allowances: Vec<AllowanceSummary>,
    pub account_allowances: Vec<AllowanceSummary>,
    pub usage_records: Vec<UsageRecordSummary>,
    pub allowance_aggregates: Vec<AllowanceAggregate>,
    pub models: Vec<ResourceModelSummary>,
    pub projects: Vec<ModelProjectChoice>,
    pub launch_actions: Vec<LaunchActionSummary>,
    pub history: Vec<ResourceHistorySummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceCreateOutcome {
    Created,
    Existing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceCreateResult {
    pub outcome: ResourceCreateOutcome,
    pub resource: ResourceSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResourceListFilters {
    pub search: Option<String>,
    pub category: Option<ResourceCategory>,
    pub ownership: Option<OwnershipStatus>,
    pub readiness: Option<ReadinessState>,
    pub allowance_status: Option<AllowanceStatusFilter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceCreateInput {
    pub name: String,
    pub description: String,
    pub category: String,
    pub ownership: String,
    pub product_info: String,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceUpdateInput {
    pub name: String,
    pub description: String,
    pub category: String,
    pub product_info: String,
    pub source_url: Option<String>,
}

pub struct ResourceService<'a> {
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
    allowances: AllowancesRepository<'a>,
    usage: UsageRepository<'a>,
    api_keys: ApiKeysRepository<'a>,
    models: ResourceModelService<'a>,
    launch_actions: LaunchActionsRepository<'a>,
}

impl<'a> ResourceService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
            allowances: AllowancesRepository::new(database),
            usage: UsageRepository::new(database),
            api_keys: ApiKeysRepository::new(database),
            models: ResourceModelService::new(database),
            launch_actions: LaunchActionsRepository::new(database),
        }
    }

    pub fn list(&self, filters: &ResourceListFilters) -> Result<Vec<ResourceSummary>, AppError> {
        self.list_at(filters, OffsetDateTime::now_utc())
    }

    /// Clock-injected list used by read models that must evaluate allowance
    /// timing against one explicit instant.
    pub(crate) fn list_at(
        &self,
        filters: &ResourceListFilters,
        now: OffsetDateTime,
    ) -> Result<Vec<ResourceSummary>, AppError> {
        let records = self.resources.list()?;
        let account_records = self.accounts.list_all()?;
        let allowance_records = self.allowances.list_all()?;
        let usage_records = self.usage.list_all()?;
        let route_presence = self.launch_actions.list_route_presence("resource")?;
        let allowances = summarize_records(&allowance_records, &usage_records, now)?;
        let mut summaries = Vec::with_capacity(records.len());
        for record in &records {
            let resource_allowances: Vec<AllowanceSummary> = allowances
                .iter()
                .filter(|allowance| allowance.resource_id == record.id)
                .cloned()
                .collect();
            let resource_accounts: Vec<_> = account_records
                .iter()
                .filter(|account| account.resource_id == record.id)
                .cloned()
                .collect();
            let access_routes = route_state_from_presence(
                route_presence
                    .iter()
                    .find(|presence| presence.owner_id == record.id),
            );
            let readiness = readiness_for(
                record,
                &resource_allowances,
                &resource_accounts,
                access_routes,
            )?;
            summaries.push(ResourceSummary::from_record(
                record,
                ResourceAllowanceListSummary::from_summaries(&resource_allowances),
                readiness,
            )?);
        }
        Ok(summaries
            .into_iter()
            .filter(|resource| resource_matches_filters(resource, filters))
            .collect())
    }

    /// Clock-injected live allowance summaries used by narrow read models that
    /// need the accepted `expiring` flag and stored expiry dates without
    /// loading credential or attachment surfaces.
    pub(crate) fn list_allowance_summaries_at(
        &self,
        now: OffsetDateTime,
    ) -> Result<Vec<AllowanceSummary>, AppError> {
        let allowance_records = self.allowances.list_all()?;
        let usage_records = self.usage.list_all()?;
        summarize_records(&allowance_records, &usage_records, now)
    }

    pub fn get(&self, resource_id: &str) -> Result<ResourceDetail, AppError> {
        let resource = self.resource(resource_id)?;
        let references = self
            .resources
            .list_references(&resource.id)?
            .iter()
            .map(ResourceReferenceSummary::from_record)
            .collect();
        let account_records = self.accounts.list_for_resource(&resource.id)?;
        let accounts = account_records
            .iter()
            .map(ResourceAccountSummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        let api_keys = self
            .api_keys
            .list_for_resource(&resource.id)?
            .iter()
            .map(ApiKeySummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        let allowance_records = self.allowances.list_for_resource(&resource.id)?;
        let usage_records = self.usage.list_for_resource(&resource.id)?;
        let allowances = summarize_records(
            &allowance_records,
            &usage_records,
            OffsetDateTime::now_utc(),
        )?;
        let allowance_summary = ResourceAllowanceListSummary::from_summaries(&allowances);
        let launch_action_records = self.launch_actions.list("resource", &resource.id)?;
        let access_routes = route_state_from_actions(&launch_action_records);
        let readiness = readiness_for(&resource, &allowances, &account_records, access_routes)?;
        let shared_allowances = allowances
            .iter()
            .filter(|allowance| allowance.scope == AllowanceScope::ResourceShared)
            .cloned()
            .collect();
        let account_allowances = allowances
            .iter()
            .filter(|allowance| allowance.scope == AllowanceScope::AccountSpecific)
            .cloned()
            .collect();
        let account_labels: HashMap<String, String> = accounts
            .iter()
            .map(|account| (account.id.clone(), account.label.clone()))
            .collect();
        let allowance_aggregates = build_aggregates(&resource.id, &allowances, &account_labels);
        let active_allowance_ids: HashSet<&str> = allowances
            .iter()
            .map(|allowance| allowance.id.as_str())
            .collect();
        let usage_records = usage_records
            .iter()
            .filter(|record| active_allowance_ids.contains(record.allowance_id.as_str()))
            .map(UsageRecordSummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        let models = self.models.summaries_for_resource(&resource.id)?;
        let projects = self.models.project_choices()?;
        let launch_actions = launch_action_records
            .iter()
            .map(LaunchActionSummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        let history = self
            .resources
            .list_history(&resource.id)?
            .iter()
            .map(ResourceHistorySummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ResourceDetail {
            resource: ResourceSummary::from_record(&resource, allowance_summary, readiness)?,
            references,
            accounts,
            api_keys,
            shared_allowances,
            account_allowances,
            usage_records,
            allowance_aggregates,
            models,
            projects,
            launch_actions,
            history,
        })
    }

    pub fn create(&self, input: &ResourceCreateInput) -> Result<ResourceCreateResult, AppError> {
        let name = validate_text(&input.name, MAX_NAME_LENGTH, "resource name")?;
        let description =
            validate_optional_text(&input.description, MAX_DESCRIPTION_LENGTH, "description")?;
        let product_info = validate_optional_text(
            &input.product_info,
            MAX_DESCRIPTION_LENGTH,
            "product information",
        )?;
        let category = parse_category(&input.category)?;
        let ownership = parse_ownership(&input.ownership)?;
        if ownership == OwnershipStatus::Archived {
            return Err(invalid_resource(
                "the archive workflow is not available; create a potential or owned resource",
            ));
        }
        let source_url = normalize_source_url(input.source_url.as_deref())?;
        let name_normalized = name_key(&name);
        let timestamp = utc_timestamp()?;
        let record = ResourceRecord {
            id: Uuid::new_v4().to_string(),
            name,
            description,
            category: category.as_str().to_owned(),
            ownership_status: ownership.as_str().to_owned(),
            product_info,
            source_url,
            claimed_at: None,
            archived_at: None,
            archive_reason: None,
            status_before_archive: None,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: ResourceHistoryEventType::ResourceCreated.as_str(),
            summary: "Resource created",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        match self
            .resources
            .create_unless_name_exists(&record, &name_normalized, &event)?
        {
            Some(existing) => Ok(ResourceCreateResult {
                outcome: ResourceCreateOutcome::Existing,
                resource: self.summary_for_resource(&existing)?,
            }),
            None => Ok(ResourceCreateResult {
                outcome: ResourceCreateOutcome::Created,
                resource: ResourceSummary::from_record(
                    &record,
                    None,
                    derive_current_readiness(ownership),
                )?,
            }),
        }
    }

    pub fn update(
        &self,
        resource_id: &str,
        input: &ResourceUpdateInput,
    ) -> Result<ResourceSummary, AppError> {
        let current = self.resource(resource_id)?;
        self.ensure_mutable(&current)?;
        let name = validate_text(&input.name, MAX_NAME_LENGTH, "resource name")?;
        let description =
            validate_optional_text(&input.description, MAX_DESCRIPTION_LENGTH, "description")?;
        let product_info = validate_optional_text(
            &input.product_info,
            MAX_DESCRIPTION_LENGTH,
            "product information",
        )?;
        let category = parse_category(&input.category)?;
        let source_url = normalize_source_url(input.source_url.as_deref())?;
        let name_normalized = name_key(&name);
        let timestamp = utc_timestamp()?;
        let record = ResourceRecord {
            id: current.id.clone(),
            name,
            description,
            category: category.as_str().to_owned(),
            ownership_status: current.ownership_status.clone(),
            product_info,
            source_url,
            claimed_at: current.claimed_at.clone(),
            archived_at: current.archived_at.clone(),
            archive_reason: current.archive_reason.clone(),
            status_before_archive: current.status_before_archive.clone(),
            created_at: current.created_at.clone(),
            updated_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: ResourceHistoryEventType::ResourceUpdated.as_str(),
            summary: "Resource details updated",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .resources
            .update_details(&record, &name_normalized, &event)?
        {
            return Err(invalid_resource("resource could not be updated"));
        }
        self.summary_for_resource(&record)
    }

    pub fn claim(&self, resource_id: &str) -> Result<ResourceSummary, AppError> {
        let current = self.resource(resource_id)?;
        let ownership = parse_stored_ownership(&current.ownership_status)?;
        match ownership {
            OwnershipStatus::Potential => {}
            OwnershipStatus::Owned => {
                return Err(invalid_resource("resource is already owned"));
            }
            OwnershipStatus::Archived => {
                return Err(invalid_resource(
                    "archived resources cannot be claimed until they are restored",
                ));
            }
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: ResourceHistoryEventType::ResourceClaimed.as_str(),
            summary: "Resource claimed; ownership changed from potential to owned",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.resources.claim(&current.id, &timestamp, &event)? {
            return Err(invalid_resource("resource could not be claimed"));
        }
        let claimed = self.resource(&current.id)?;
        self.summary_for_resource(&claimed)
    }

    pub fn add_reference(
        &self,
        resource_id: &str,
        label: &str,
        url: &str,
    ) -> Result<ResourceReferenceSummary, AppError> {
        let resource = self.resource(resource_id)?;
        self.ensure_mutable(&resource)?;
        let label = validate_text(label, MAX_REFERENCE_LABEL_LENGTH, "reference label")?;
        let url = normalize_required_url(url)?;
        let timestamp = utc_timestamp()?;
        let record = ResourceReferenceRecord {
            id: Uuid::new_v4().to_string(),
            label,
            url,
            created_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: ResourceHistoryEventType::ReferenceAdded.as_str(),
            summary: "Reference added",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        self.resources
            .add_reference(&resource.id, &record, &timestamp, &event)?;
        Ok(ResourceReferenceSummary::from_record(&record))
    }

    pub fn remove_reference(&self, resource_id: &str, reference_id: &str) -> Result<(), AppError> {
        let resource = self.resource(resource_id)?;
        self.ensure_mutable(&resource)?;
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: ResourceHistoryEventType::ReferenceRemoved.as_str(),
            summary: "Reference removed",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .resources
            .remove_reference(&resource.id, reference_id, &event)?
        {
            return Err(invalid_resource("reference does not exist"));
        }
        Ok(())
    }

    fn summary_for_resource(&self, resource: &ResourceRecord) -> Result<ResourceSummary, AppError> {
        let account_records = self.accounts.list_for_resource(&resource.id)?;
        let records = self.allowances.list_for_resource(&resource.id)?;
        let usage = self.usage.list_for_resource(&resource.id)?;
        let launch_action_records = self.launch_actions.list("resource", &resource.id)?;
        let access_routes = route_state_from_actions(&launch_action_records);
        let allowances = summarize_records(&records, &usage, OffsetDateTime::now_utc())?;
        let readiness = readiness_for(resource, &allowances, &account_records, access_routes)?;
        ResourceSummary::from_record(
            resource,
            ResourceAllowanceListSummary::from_summaries(&allowances),
            readiness,
        )
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_resource("resource does not exist"))
    }

    fn ensure_mutable(&self, resource: &ResourceRecord) -> Result<(), AppError> {
        match parse_stored_ownership(&resource.ownership_status)? {
            OwnershipStatus::Archived => Err(invalid_resource(
                "archived resources are read-only until they are restored",
            )),
            OwnershipStatus::Potential | OwnershipStatus::Owned => Ok(()),
        }
    }
}

impl ResourceSummary {
    fn from_record(
        record: &ResourceRecord,
        allowance_summary: Option<ResourceAllowanceListSummary>,
        readiness: ReadinessState,
    ) -> Result<Self, AppError> {
        let category = ResourceCategory::parse(&record.category).ok_or_else(invalid_stored_data)?;
        let ownership =
            OwnershipStatus::parse(&record.ownership_status).ok_or_else(invalid_stored_data)?;
        let status_before_archive = record
            .status_before_archive
            .as_deref()
            .map(|value| OwnershipStatus::parse(value).ok_or_else(invalid_stored_data))
            .transpose()?;
        Ok(Self {
            id: record.id.clone(),
            name: record.name.clone(),
            description: record.description.clone(),
            category,
            ownership,
            readiness,
            allowance_summary,
            product_info: record.product_info.clone(),
            source_url: record.source_url.clone(),
            claimed_at: record.claimed_at.clone(),
            archived_at: record.archived_at.clone(),
            archive_reason: record.archive_reason.clone(),
            status_before_archive,
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }
}

impl ResourceReferenceSummary {
    fn from_record(record: &ResourceReferenceRecord) -> Self {
        Self {
            id: record.id.clone(),
            label: record.label.clone(),
            url: record.url.clone(),
            created_at: record.created_at.clone(),
        }
    }
}

impl ResourceHistorySummary {
    fn from_record(record: &ResourceHistoryEventRecord) -> Result<Self, AppError> {
        let event_type =
            ResourceHistoryEventType::parse(&record.event_type).ok_or_else(invalid_stored_data)?;
        Ok(Self {
            id: record.id.clone(),
            event_type,
            summary: record.summary.clone(),
            occurred_at: record.occurred_at.clone(),
        })
    }
}

fn resource_matches_filters(resource: &ResourceSummary, filters: &ResourceListFilters) -> bool {
    if filters.ownership.is_none() && resource.ownership == OwnershipStatus::Archived {
        // Archived resources stay out of the default active view. They remain
        // reachable through the explicit Archived filter and Trash.
        return false;
    }
    if filters
        .category
        .is_some_and(|category| resource.category != category)
    {
        return false;
    }
    if filters
        .ownership
        .is_some_and(|ownership| resource.ownership != ownership)
    {
        return false;
    }
    if filters
        .readiness
        .is_some_and(|readiness| resource.readiness != readiness)
    {
        return false;
    }
    if filters.allowance_status.is_some_and(|filter| {
        resource
            .allowance_summary
            .as_ref()
            .is_none_or(|summary| !filter.matches_summary(summary))
    }) {
        return false;
    }
    let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .map(str::to_lowercase)
        .filter(|value| !value.is_empty())
    else {
        return true;
    };
    [
        &resource.name,
        &resource.description,
        &resource.product_info,
    ]
    .iter()
    .any(|value| value.to_lowercase().contains(&search))
}

fn parse_category(value: &str) -> Result<ResourceCategory, AppError> {
    ResourceCategory::parse(value).ok_or_else(|| invalid_resource("resource category is invalid"))
}

fn derive_current_readiness(ownership: OwnershipStatus) -> ReadinessState {
    derive_readiness(&ReadinessInput {
        ownership,
        access_routes: AccessRouteState::None,
        allowance_required: true,
        shared_capacity: AllowanceCapacity::Missing,
        accounts: &[],
    })
}

fn route_state_from_presence(presence: Option<&LaunchRoutePresence>) -> AccessRouteState {
    match presence {
        Some(presence) => {
            AccessRouteState::from_action_counts(presence.action_count, presence.enabled_count)
        }
        None => AccessRouteState::None,
    }
}

fn route_state_from_actions(actions: &[LaunchActionRecord]) -> AccessRouteState {
    let action_count = u32::try_from(actions.len()).unwrap_or(u32::MAX);
    let enabled_count =
        u32::try_from(actions.iter().filter(|action| action.enabled).count()).unwrap_or(u32::MAX);
    AccessRouteState::from_action_counts(action_count, enabled_count)
}

fn readiness_for(
    record: &ResourceRecord,
    allowances: &[AllowanceSummary],
    accounts: &[ResourceAccountRecord],
    access_routes: AccessRouteState,
) -> Result<ReadinessState, AppError> {
    let ownership = parse_stored_ownership(&record.ownership_status)?;
    let shared: Vec<&AllowanceSummary> = allowances
        .iter()
        .filter(|allowance| allowance.scope == AllowanceScope::ResourceShared)
        .collect();
    let shared_capacity = combined_capacity(
        &shared
            .iter()
            .map(|allowance| allowance.capacity())
            .collect::<Vec<_>>(),
    );
    let mut account_readiness = Vec::with_capacity(accounts.len());
    for account in accounts {
        let status =
            AccountStatus::parse(&account.account_status).ok_or_else(invalid_stored_data)?;
        let account_specific: Vec<&AllowanceSummary> = allowances
            .iter()
            .filter(|allowance| allowance.account_id.as_deref() == Some(account.id.as_str()))
            .collect();
        let mut capacities = Vec::new();
        for shared_allowance in &shared {
            let effective = account_specific.iter().find(|allowance| {
                allowance.overrides_allowance_id.as_deref() == Some(shared_allowance.id.as_str())
            });
            capacities.push(
                effective
                    .map(|allowance| allowance.capacity())
                    .unwrap_or_else(|| shared_allowance.capacity()),
            );
        }
        for allowance in &account_specific {
            if allowance.overrides_allowance_id.is_none() {
                capacities.push(allowance.capacity());
            }
        }
        account_readiness.push(AccountReadiness::new(status, capacities));
    }
    Ok(derive_readiness(&ReadinessInput {
        ownership,
        access_routes,
        allowance_required: !allowances.is_empty(),
        shared_capacity,
        accounts: &account_readiness,
    }))
}

fn parse_ownership(value: &str) -> Result<OwnershipStatus, AppError> {
    OwnershipStatus::parse(value).ok_or_else(|| invalid_resource("resource ownership is invalid"))
}

fn parse_stored_ownership(value: &str) -> Result<OwnershipStatus, AppError> {
    OwnershipStatus::parse(value).ok_or_else(invalid_stored_data)
}

fn validate_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_resource(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn validate_optional_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_resource(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn name_key(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn normalize_source_url(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let parsed = ValidatedHttpsUrl::parse(value)?;
    Ok(Some(parsed.as_str().to_owned()))
}

fn normalize_required_url(value: &str) -> Result<String, AppError> {
    let parsed = ValidatedHttpsUrl::parse(value.trim())?;
    Ok(parsed.as_str().to_owned())
}

fn invalid_resource(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_stored_data() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored resource data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use super::{
        derive_readiness, name_key, resource_matches_filters, OwnershipStatus, ReadinessState,
        ResourceCategory, ResourceListFilters, ResourceSummary,
    };
    use crate::services::allowances::{
        AllowanceCapacity, AllowanceStatus, AllowanceStatusFilter, ResourceAllowanceListSummary,
    };
    use crate::services::readiness::{AccessRouteState, ReadinessInput};

    fn m2_readiness(ownership: OwnershipStatus) -> ReadinessState {
        derive_readiness(&ReadinessInput {
            ownership,
            access_routes: AccessRouteState::None,
            allowance_required: true,
            shared_capacity: AllowanceCapacity::Missing,
            accounts: &[],
        })
    }

    fn summary(
        name: &str,
        category: ResourceCategory,
        ownership: OwnershipStatus,
        description: &str,
    ) -> ResourceSummary {
        ResourceSummary {
            id: format!("id-{name}"),
            name: name.to_owned(),
            description: description.to_owned(),
            category,
            ownership,
            readiness: m2_readiness(ownership),
            allowance_summary: None,
            product_info: String::new(),
            source_url: None,
            claimed_at: None,
            archived_at: None,
            archive_reason: None,
            status_before_archive: None,
            created_at: "2026-12-02T00:00:00Z".to_owned(),
            updated_at: "2026-12-02T00:00:00Z".to_owned(),
        }
    }

    #[test]
    fn fixed_categories_and_ownership_values_parse_exactly() {
        for (value, expected) in [
            ("ai_coding", ResourceCategory::AiCoding),
            ("llm_api", ResourceCategory::LlmApi),
            ("other_developer", ResourceCategory::OtherDeveloper),
        ] {
            assert_eq!(ResourceCategory::parse(value), Some(expected));
        }
        for invalid in ["", "custom", "AI Coding", "ai-coding"] {
            assert_eq!(ResourceCategory::parse(invalid), None);
        }
        assert_eq!(
            ResourceCategory::parse("ai_coding "),
            Some(ResourceCategory::AiCoding)
        );
        for (value, expected) in [
            ("potential", OwnershipStatus::Potential),
            ("owned", OwnershipStatus::Owned),
            ("archived", OwnershipStatus::Archived),
        ] {
            assert_eq!(OwnershipStatus::parse(value), Some(expected));
        }
        assert_eq!(OwnershipStatus::parse("custom"), None);
    }

    #[test]
    fn readiness_never_claims_availability_without_evaluated_routes() {
        assert_eq!(
            m2_readiness(OwnershipStatus::Potential),
            ReadinessState::Unavailable
        );
        assert_eq!(
            m2_readiness(OwnershipStatus::Archived),
            ReadinessState::Unavailable
        );
        assert_eq!(
            m2_readiness(OwnershipStatus::Owned),
            ReadinessState::Unknown
        );
        for ownership in [
            OwnershipStatus::Potential,
            OwnershipStatus::Owned,
            OwnershipStatus::Archived,
        ] {
            assert_ne!(m2_readiness(ownership), ReadinessState::Available);
        }
    }

    #[test]
    fn list_filter_predicates_match_search_category_ownership_and_readiness() {
        let resources = [
            summary(
                "GitHub Copilot",
                ResourceCategory::AiCoding,
                OwnershipStatus::Owned,
                "Inline coding assistant",
            ),
            summary(
                "OpenAI API",
                ResourceCategory::LlmApi,
                OwnershipStatus::Potential,
                "Credit-based API access",
            ),
            summary(
                "Local tooling",
                ResourceCategory::OtherDeveloper,
                OwnershipStatus::Owned,
                "Developer utility",
            ),
        ];

        let mut filters = ResourceListFilters {
            search: Some("  COPILOT ".to_owned()),
            ..ResourceListFilters::default()
        };
        assert_eq!(
            resources
                .iter()
                .filter(|resource| resource_matches_filters(resource, &filters))
                .map(|resource| resource.name.as_str())
                .collect::<Vec<_>>(),
            ["GitHub Copilot"]
        );

        filters = ResourceListFilters {
            category: Some(ResourceCategory::LlmApi),
            ..ResourceListFilters::default()
        };
        assert_eq!(
            resources
                .iter()
                .filter(|resource| resource_matches_filters(resource, &filters))
                .count(),
            1
        );

        filters = ResourceListFilters {
            ownership: Some(OwnershipStatus::Potential),
            ..ResourceListFilters::default()
        };
        assert_eq!(
            resources
                .iter()
                .filter(|resource| resource_matches_filters(resource, &filters))
                .map(|resource| resource.name.as_str())
                .collect::<Vec<_>>(),
            ["OpenAI API"]
        );

        filters = ResourceListFilters {
            readiness: Some(ReadinessState::Unknown),
            ..ResourceListFilters::default()
        };
        assert_eq!(
            resources
                .iter()
                .filter(|resource| resource_matches_filters(resource, &filters))
                .count(),
            2
        );

        filters = ResourceListFilters {
            readiness: Some(ReadinessState::Available),
            ..ResourceListFilters::default()
        };
        assert_eq!(
            resources
                .iter()
                .filter(|resource| resource_matches_filters(resource, &filters))
                .count(),
            0
        );

        filters = ResourceListFilters {
            category: Some(ResourceCategory::AiCoding),
            ownership: Some(OwnershipStatus::Owned),
            search: Some("coding".to_owned()),
            ..ResourceListFilters::default()
        };
        assert_eq!(
            resources
                .iter()
                .filter(|resource| resource_matches_filters(resource, &filters))
                .count(),
            1
        );
    }

    #[test]
    fn list_filter_predicates_match_allowance_status_and_expiring() {
        let mut expected = summary(
            "Expected allowance",
            ResourceCategory::LlmApi,
            OwnershipStatus::Owned,
            "",
        );
        expected.allowance_summary = Some(ResourceAllowanceListSummary {
            shared_count: 1,
            account_specific_count: 0,
            statuses: vec![AllowanceStatus::Expected],
            expiring: true,
        });
        let mut expired = summary(
            "Expired allowance",
            ResourceCategory::LlmApi,
            OwnershipStatus::Owned,
            "",
        );
        expired.allowance_summary = Some(ResourceAllowanceListSummary {
            shared_count: 1,
            account_specific_count: 0,
            statuses: vec![AllowanceStatus::Expired],
            expiring: false,
        });
        let mut stale = summary(
            "Stale allowance",
            ResourceCategory::LlmApi,
            OwnershipStatus::Owned,
            "",
        );
        stale.allowance_summary = Some(ResourceAllowanceListSummary {
            shared_count: 0,
            account_specific_count: 1,
            statuses: vec![AllowanceStatus::Stale],
            expiring: false,
        });
        let resources = [
            expected,
            expired,
            stale,
            summary(
                "No allowance",
                ResourceCategory::OtherDeveloper,
                OwnershipStatus::Owned,
                "",
            ),
        ];

        for (filter, expected_name) in [
            (AllowanceStatusFilter::Expected, Some("Expected allowance")),
            (AllowanceStatusFilter::Expired, Some("Expired allowance")),
            (AllowanceStatusFilter::Stale, Some("Stale allowance")),
            (AllowanceStatusFilter::Unknown, None),
            (AllowanceStatusFilter::Expiring, Some("Expected allowance")),
        ] {
            let filters = ResourceListFilters {
                allowance_status: Some(filter),
                ..ResourceListFilters::default()
            };
            assert_eq!(
                resources
                    .iter()
                    .filter(|resource| resource_matches_filters(resource, &filters))
                    .map(|resource| resource.name.as_str())
                    .collect::<Vec<_>>(),
                expected_name.into_iter().collect::<Vec<_>>(),
                "{filter:?}"
            );
        }
    }

    #[test]
    fn normalized_names_ignore_case_and_repeated_whitespace() {
        assert_eq!(name_key("  GitHub   Copilot "), "github copilot");
        assert_eq!(name_key("github\tcopilot"), "github copilot");
        assert_ne!(name_key("GitHub Copilot"), name_key("GitHub Copilot Pro"));
    }
}
