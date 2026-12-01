use serde::Serialize;
use uuid::Uuid;

use crate::db::resources::{
    NewHistoryEvent, ResourceHistoryEventRecord, ResourceRecord, ResourceReferenceRecord,
    ResourcesRepository,
};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::launch::ValidatedHttpsUrl;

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

    fn as_str(self) -> &'static str {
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

/// M1 has no access routes, accounts, or allowances to evaluate. Ownership alone can
/// establish that a resource is not available, but it can never establish availability.
/// P4-M2 and P4-M10 extend this function with the route, account, and allowance inputs.
pub fn derive_readiness(ownership: OwnershipStatus) -> ReadinessState {
    match ownership {
        OwnershipStatus::Potential | OwnershipStatus::Archived => ReadinessState::Unavailable,
        OwnershipStatus::Owned => ReadinessState::Unknown,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceHistoryEventType {
    ResourceCreated,
    ResourceUpdated,
    ResourceClaimed,
    ReferenceAdded,
    ReferenceRemoved,
}

impl ResourceHistoryEventType {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            EVENT_RESOURCE_CREATED => Some(Self::ResourceCreated),
            EVENT_RESOURCE_UPDATED => Some(Self::ResourceUpdated),
            EVENT_RESOURCE_CLAIMED => Some(Self::ResourceClaimed),
            EVENT_REFERENCE_ADDED => Some(Self::ReferenceAdded),
            EVENT_REFERENCE_REMOVED => Some(Self::ReferenceRemoved),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::ResourceCreated => EVENT_RESOURCE_CREATED,
            Self::ResourceUpdated => EVENT_RESOURCE_UPDATED,
            Self::ResourceClaimed => EVENT_RESOURCE_CLAIMED,
            Self::ReferenceAdded => EVENT_REFERENCE_ADDED,
            Self::ReferenceRemoved => EVENT_REFERENCE_REMOVED,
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
}

impl<'a> ResourceService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
        }
    }

    pub fn list(&self, filters: &ResourceListFilters) -> Result<Vec<ResourceSummary>, AppError> {
        let summaries = self
            .resources
            .list()?
            .iter()
            .map(ResourceSummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(summaries
            .into_iter()
            .filter(|resource| resource_matches_filters(resource, filters))
            .collect())
    }

    pub fn get(&self, resource_id: &str) -> Result<ResourceDetail, AppError> {
        let resource = self.resource(resource_id)?;
        let references = self
            .resources
            .list_references(&resource.id)?
            .iter()
            .map(ResourceReferenceSummary::from_record)
            .collect();
        let history = self
            .resources
            .list_history(&resource.id)?
            .iter()
            .map(ResourceHistorySummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ResourceDetail {
            resource: ResourceSummary::from_record(&resource)?,
            references,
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
                resource: ResourceSummary::from_record(&existing)?,
            }),
            None => Ok(ResourceCreateResult {
                outcome: ResourceCreateOutcome::Created,
                resource: ResourceSummary::from_record(&record)?,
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
        ResourceSummary::from_record(&record)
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
        ResourceSummary::from_record(&claimed)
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
    fn from_record(record: &ResourceRecord) -> Result<Self, AppError> {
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
            readiness: derive_readiness(ownership),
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
            readiness: derive_readiness(ownership),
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
            derive_readiness(OwnershipStatus::Potential),
            ReadinessState::Unavailable
        );
        assert_eq!(
            derive_readiness(OwnershipStatus::Archived),
            ReadinessState::Unavailable
        );
        assert_eq!(
            derive_readiness(OwnershipStatus::Owned),
            ReadinessState::Unknown
        );
        for ownership in [
            OwnershipStatus::Potential,
            OwnershipStatus::Owned,
            OwnershipStatus::Archived,
        ] {
            assert_ne!(derive_readiness(ownership), ReadinessState::Available);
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
    fn normalized_names_ignore_case_and_repeated_whitespace() {
        assert_eq!(name_key("  GitHub   Copilot "), "github copilot");
        assert_eq!(name_key("github\tcopilot"), "github copilot");
        assert_ne!(name_key("GitHub Copilot"), name_key("GitHub Copilot Pro"));
    }
}
