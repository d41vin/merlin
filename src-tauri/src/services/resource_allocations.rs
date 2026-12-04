use serde::Serialize;
use serde_json::json;

use crate::db::activity::ActivityEventRecord;
use crate::db::projects::ProjectsRepository;
use crate::db::resource_accounts::ResourceAccountsRepository;
use crate::db::resource_allocations::{
    new_allocation_id, ProjectAllocationRow, ResourceAllocationRecord,
    ResourceAllocationsRepository, ResourceProjectAllocationRow,
};
use crate::db::resources::{NewHistoryEvent, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::activity::{ActivityEventType, ActivitySource};
use crate::services::projects::ProjectStatus;
use crate::services::resource_accounts::ResourceAccountSummary;
use crate::services::resources::{OwnershipStatus, ResourceCategory};

const MAX_NOTES_LENGTH: usize = 10_000;
const ALLOCATION_ACTIVITY_SUMMARY: &str = "Resource allocated";
const EVENT_RESOURCE_ALLOCATED: &str = "resource_allocated";
const EVENT_RESOURCE_UNALLOCATED: &str = "resource_unallocated";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocatedResourceSummary {
    pub id: String,
    pub name: String,
    pub category: ResourceCategory,
    pub ownership: OwnershipStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectResourceAllocationSummary {
    pub id: String,
    pub project_id: String,
    pub allocated_at: String,
    pub notes: String,
    pub resource: AllocatedResourceSummary,
    pub accounts: Vec<ResourceAccountSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceProjectAllocationSummary {
    pub id: String,
    pub resource_id: String,
    pub project_id: String,
    pub project_name: String,
    pub allocated_at: String,
    pub notes: String,
}

pub struct ResourceAllocationService<'a> {
    allocations: ResourceAllocationsRepository<'a>,
    projects: ProjectsRepository<'a>,
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
}

impl<'a> ResourceAllocationService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            allocations: ResourceAllocationsRepository::new(database),
            projects: ProjectsRepository::new(database),
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
        }
    }

    pub fn allocate(
        &self,
        project_id: &str,
        resource_id: &str,
        notes: &str,
    ) -> Result<ProjectResourceAllocationSummary, AppError> {
        let project = self
            .projects
            .get(project_id)?
            .ok_or_else(|| invalid_allocation("project does not exist"))?;
        let resource = self
            .resources
            .get(resource_id)?
            .ok_or_else(|| invalid_allocation("resource does not exist"))?;
        let ownership = OwnershipStatus::parse(&resource.ownership_status)
            .ok_or_else(invalid_stored_allocation)?;

        if let Some(existing) = self.allocations.get(&project.id, &resource.id)? {
            return self.summary_for_record(&existing, &resource);
        }

        if ProjectStatus::parse(&project.status) == Some(ProjectStatus::Archived) {
            return Err(invalid_allocation(
                "archived projects cannot receive resource allocations",
            ));
        }
        if !allocation_eligible(ownership) {
            return Err(invalid_allocation(
                "only owned, non-archived resources can be allocated",
            ));
        }
        let notes = validate_optional_notes(notes)?;
        let timestamp = utc_timestamp()?;
        let record = ResourceAllocationRecord {
            id: new_allocation_id(),
            resource_id: resource.id.clone(),
            project_id: project.id.clone(),
            allocated_at: timestamp.clone(),
            notes,
        };
        let category =
            ResourceCategory::parse(&resource.category).ok_or_else(invalid_stored_allocation)?;
        let activity = ActivityEventRecord {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            source: ActivitySource::Merlin.as_str().to_owned(),
            event_type: ActivityEventType::ResourceAllocated.as_str().to_owned(),
            summary: ALLOCATION_ACTIVITY_SUMMARY.to_owned(),
            occurred_at: timestamp.clone(),
            external_id: None,
            metadata_json: allocation_activity_metadata(&resource.id, category)?,
            created_at: timestamp,
        };
        let history_metadata = allocation_removal_metadata(&project.id)?;
        let history = NewHistoryEvent {
            event_type: EVENT_RESOURCE_ALLOCATED,
            summary: "Resource allocated to a project",
            metadata_json: &history_metadata,
            occurred_at: &activity.created_at,
        };
        let (stored, _) = self.allocations.allocate(&record, &activity, &history)?;
        self.summary_for_record(&stored, &resource)
    }

    pub fn unallocate(&self, project_id: &str, resource_id: &str) -> Result<(), AppError> {
        let timestamp = utc_timestamp()?;
        let metadata = allocation_removal_metadata(project_id)?;
        let event = NewHistoryEvent {
            event_type: EVENT_RESOURCE_UNALLOCATED,
            summary: "Project allocation removed",
            metadata_json: &metadata,
            occurred_at: &timestamp,
        };
        if !self
            .allocations
            .unallocate(project_id, resource_id, &event)?
        {
            return Err(invalid_allocation("resource allocation does not exist"));
        }
        Ok(())
    }

    pub fn list_allocations_for_project(
        &self,
        project_id: &str,
    ) -> Result<Vec<ProjectResourceAllocationSummary>, AppError> {
        if self.projects.get(project_id)?.is_none() {
            return Err(invalid_allocation("project does not exist"));
        }
        let mut summaries = Vec::new();
        for row in self.allocations.list_for_project(project_id)? {
            summaries.push(self.summary_for_row(&row)?);
        }
        Ok(summaries)
    }

    pub fn list_projects_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceProjectAllocationSummary>, AppError> {
        if self.resources.get(resource_id)?.is_none() {
            return Err(invalid_allocation("resource does not exist"));
        }
        Ok(self
            .allocations
            .list_for_resource(resource_id)?
            .iter()
            .map(ResourceProjectAllocationSummary::from_row)
            .collect())
    }

    fn summary_for_record(
        &self,
        record: &ResourceAllocationRecord,
        resource: &crate::db::resources::ResourceRecord,
    ) -> Result<ProjectResourceAllocationSummary, AppError> {
        let accounts = self
            .accounts
            .list_for_resource(&resource.id)?
            .iter()
            .map(ResourceAccountSummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ProjectResourceAllocationSummary {
            id: record.id.clone(),
            project_id: record.project_id.clone(),
            allocated_at: record.allocated_at.clone(),
            notes: record.notes.clone(),
            resource: AllocatedResourceSummary {
                id: resource.id.clone(),
                name: resource.name.clone(),
                category: ResourceCategory::parse(&resource.category)
                    .ok_or_else(invalid_stored_allocation)?,
                ownership: OwnershipStatus::parse(&resource.ownership_status)
                    .ok_or_else(invalid_stored_allocation)?,
            },
            accounts,
        })
    }

    fn summary_for_row(
        &self,
        row: &ProjectAllocationRow,
    ) -> Result<ProjectResourceAllocationSummary, AppError> {
        let accounts = self
            .accounts
            .list_for_resource(&row.allocation.resource_id)?
            .iter()
            .map(ResourceAccountSummary::from_record)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ProjectResourceAllocationSummary {
            id: row.allocation.id.clone(),
            project_id: row.allocation.project_id.clone(),
            allocated_at: row.allocation.allocated_at.clone(),
            notes: row.allocation.notes.clone(),
            resource: AllocatedResourceSummary {
                id: row.allocation.resource_id.clone(),
                name: row.resource_name.clone(),
                category: ResourceCategory::parse(&row.resource_category)
                    .ok_or_else(invalid_stored_allocation)?,
                ownership: OwnershipStatus::parse(&row.resource_ownership)
                    .ok_or_else(invalid_stored_allocation)?,
            },
            accounts,
        })
    }
}

impl ResourceProjectAllocationSummary {
    fn from_row(row: &ResourceProjectAllocationRow) -> Self {
        Self {
            id: row.id.clone(),
            resource_id: row.resource_id.clone(),
            project_id: row.project_id.clone(),
            project_name: row.project_name.clone(),
            allocated_at: row.allocated_at.clone(),
            notes: row.notes.clone(),
        }
    }
}

pub(crate) fn allocation_eligible(ownership: OwnershipStatus) -> bool {
    ownership == OwnershipStatus::Owned
}

pub(crate) fn allocation_activity_metadata(
    resource_id: &str,
    category: ResourceCategory,
) -> Result<String, AppError> {
    Ok(serde_json::to_string(
        &json!({ "resourceId": resource_id, "category": category }),
    )?)
}

fn allocation_removal_metadata(project_id: &str) -> Result<String, AppError> {
    Ok(serde_json::to_string(&json!({ "projectId": project_id }))?)
}

pub(crate) fn validate_optional_notes(notes: &str) -> Result<String, AppError> {
    let notes = notes.trim();
    if notes.len() > MAX_NOTES_LENGTH || notes.chars().any(char::is_control) {
        return Err(invalid_allocation("allocation notes are invalid"));
    }
    Ok(notes.to_owned())
}

fn invalid_allocation(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_stored_allocation() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored resource allocation data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use super::{
        allocation_activity_metadata, allocation_eligible, validate_optional_notes,
        ALLOCATION_ACTIVITY_SUMMARY,
    };
    use crate::services::activity::MAX_ACTIVITY_SUMMARY_LENGTH;
    use crate::services::resources::{OwnershipStatus, ResourceCategory};

    #[test]
    fn only_owned_resources_are_eligible_for_new_allocations() {
        assert!(allocation_eligible(OwnershipStatus::Owned));
        assert!(!allocation_eligible(OwnershipStatus::Potential));
        assert!(!allocation_eligible(OwnershipStatus::Archived));
    }

    #[test]
    fn allocation_activity_is_bounded_and_minimal() {
        assert!(ALLOCATION_ACTIVITY_SUMMARY.chars().count() <= MAX_ACTIVITY_SUMMARY_LENGTH);
        let metadata = allocation_activity_metadata(
            "11111111-1111-4111-8111-111111111111",
            ResourceCategory::LlmApi,
        )
        .expect("allocation metadata");
        let value: serde_json::Value = serde_json::from_str(&metadata).expect("metadata JSON");
        let object = value.as_object().expect("metadata object");
        assert_eq!(object.len(), 2);
        assert_eq!(
            object.get("resourceId"),
            Some(&serde_json::json!("11111111-1111-4111-8111-111111111111"))
        );
        assert_eq!(object.get("category"), Some(&serde_json::json!("llm_api")));
        for forbidden in [
            "notes",
            "resourceName",
            "projectName",
            "summary",
            "usage",
            "balance",
        ] {
            assert!(
                !object.contains_key(forbidden),
                "{forbidden} must not exist"
            );
        }
    }

    #[test]
    fn allocation_notes_are_optional_and_bounded() {
        assert_eq!(validate_optional_notes("   ").unwrap(), "");
        assert_eq!(
            validate_optional_notes("  Batch allocation  ").unwrap(),
            "Batch allocation"
        );
        assert!(validate_optional_notes("line\nbreak").is_err());
        assert!(validate_optional_notes(&"x".repeat(10_001)).is_err());
    }
}
