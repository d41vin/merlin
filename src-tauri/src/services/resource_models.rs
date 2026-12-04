use serde::Serialize;

use crate::db::projects::ProjectsRepository;
use crate::db::resource_models::{
    new_association_id, new_model_id, validate_project_id_for_association, AssociationUpdate,
    ModelProjectAssociationRecord, ResourceModelRecord, ResourceModelsRepository,
};
use crate::db::resources::{NewHistoryEvent, ResourceRecord, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::resource_accounts::ensure_resource_mutable;

const MAX_NAME_LENGTH: usize = 120;
const MAX_TEXT_LENGTH: usize = 10_000;

const EVENT_MODEL_CREATED: &str = "model_created";
const EVENT_MODEL_UPDATED: &str = "model_updated";
const EVENT_MODEL_ACTIVE_CHANGED: &str = "model_active_changed";
const EVENT_MODEL_ASSOCIATION_ADDED: &str = "model_association_added";
const EVENT_MODEL_ASSOCIATION_UPDATED: &str = "model_association_updated";
const EVENT_MODEL_ASSOCIATION_REMOVED: &str = "model_association_removed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRelationship {
    Uses,
    Prefers,
}

impl ModelRelationship {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "uses" => Some(Self::Uses),
            "prefers" => Some(Self::Prefers),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uses => "uses",
            Self::Prefers => "prefers",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelAssociationOutcome {
    Created,
    Existing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProjectAssociationSummary {
    pub id: String,
    pub model_id: String,
    pub project_id: String,
    pub project_name: String,
    pub relationship: ModelRelationship,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceModelSummary {
    pub id: String,
    pub resource_id: String,
    pub name: String,
    pub description: String,
    pub pricing_note: String,
    pub active: bool,
    pub associations: Vec<ModelProjectAssociationSummary>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProjectChoice {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelAssociationResult {
    pub outcome: ModelAssociationOutcome,
    pub association: ModelProjectAssociationSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResourceModelCreateInput {
    pub name: String,
    pub description: String,
    pub pricing_note: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResourceModelUpdateInput {
    pub name: String,
    pub description: String,
    pub pricing_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelAssociationCreateInput {
    pub project_id: String,
    pub relationship: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelAssociationUpdateInput {
    pub relationship: String,
    pub notes: String,
}

pub struct ResourceModelService<'a> {
    resources: ResourcesRepository<'a>,
    models: ResourceModelsRepository<'a>,
    projects: ProjectsRepository<'a>,
}

impl<'a> ResourceModelService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
            models: ResourceModelsRepository::new(database),
            projects: ProjectsRepository::new(database),
        }
    }

    pub fn create(
        &self,
        resource_id: &str,
        input: &ResourceModelCreateInput,
    ) -> Result<ResourceModelSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let name = validate_text(&input.name, MAX_NAME_LENGTH, "model name")?;
        let description =
            validate_optional_text(&input.description, MAX_TEXT_LENGTH, "model description")?;
        let pricing_note =
            validate_optional_text(&input.pricing_note, MAX_TEXT_LENGTH, "model pricing note")?;
        let timestamp = utc_timestamp()?;
        let record = ResourceModelRecord {
            id: new_model_id(),
            resource_id: resource.id.clone(),
            name,
            description,
            pricing_note,
            active: input.active,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: EVENT_MODEL_CREATED,
            summary: "Model created",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        self.models.create(&record, &event)?;
        Ok(ResourceModelSummary::from_record(&record, Vec::new()))
    }

    pub fn update(
        &self,
        resource_id: &str,
        model_id: &str,
        input: &ResourceModelUpdateInput,
    ) -> Result<ResourceModelSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.model(resource_id, model_id)?;
        let name = validate_text(&input.name, MAX_NAME_LENGTH, "model name")?;
        let description =
            validate_optional_text(&input.description, MAX_TEXT_LENGTH, "model description")?;
        let pricing_note =
            validate_optional_text(&input.pricing_note, MAX_TEXT_LENGTH, "model pricing note")?;
        let timestamp = utc_timestamp()?;
        let record = ResourceModelRecord {
            id: current.id.clone(),
            resource_id: current.resource_id.clone(),
            name,
            description,
            pricing_note,
            active: current.active,
            created_at: current.created_at.clone(),
            updated_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: EVENT_MODEL_UPDATED,
            summary: "Model details updated",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.models.update(&record, &event)? {
            return Err(invalid_model("model could not be updated"));
        }
        self.summary_for_model(&record)
    }

    pub fn set_active(
        &self,
        resource_id: &str,
        model_id: &str,
        active: bool,
    ) -> Result<ResourceModelSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.model(resource_id, model_id)?;
        if current.active == active {
            return self.summary_for_model(&current);
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_MODEL_ACTIVE_CHANGED,
            summary: if active {
                "Model marked active"
            } else {
                "Model marked inactive"
            },
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .models
            .set_active(resource_id, model_id, active, &timestamp, &event)?
        {
            return Err(invalid_model("model could not be updated"));
        }
        let updated = self.model(resource_id, model_id)?;
        self.summary_for_model(&updated)
    }

    pub fn add_association(
        &self,
        resource_id: &str,
        model_id: &str,
        input: &ModelAssociationCreateInput,
    ) -> Result<ModelAssociationResult, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let model = self.model(resource_id, model_id)?;
        if !model.active {
            return Err(invalid_model(
                "inactive models cannot receive new project associations",
            ));
        }
        validate_project_id_for_association(&input.project_id)?;
        let project = self
            .projects
            .get(&input.project_id)?
            .ok_or_else(|| invalid_model("project does not exist"))?;
        if project.status == "archived" {
            return Err(invalid_model(
                "archived projects cannot receive new model associations",
            ));
        }
        let relationship = ModelRelationship::parse(&input.relationship)
            .ok_or_else(|| invalid_model("association relationship is invalid"))?;
        let notes = validate_optional_text(&input.notes, MAX_TEXT_LENGTH, "association notes")?;
        if let Some(existing) = self
            .models
            .find_association_for_project(model_id, &project.id)?
        {
            return Ok(ModelAssociationResult {
                outcome: ModelAssociationOutcome::Existing,
                association: ModelProjectAssociationSummary::from_record(&existing)?,
            });
        }
        let timestamp = utc_timestamp()?;
        let record = ModelProjectAssociationRecord {
            id: new_association_id(),
            model_id: model.id.clone(),
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            relationship: relationship.as_str().to_owned(),
            notes,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: EVENT_MODEL_ASSOCIATION_ADDED,
            summary: "Model project association added (descriptive only)",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        let (association, created) = self.models.add_association(resource_id, &record, &event)?;
        Ok(ModelAssociationResult {
            outcome: if created {
                ModelAssociationOutcome::Created
            } else {
                ModelAssociationOutcome::Existing
            },
            association: ModelProjectAssociationSummary::from_record(&association)?,
        })
    }

    pub fn update_association(
        &self,
        resource_id: &str,
        model_id: &str,
        association_id: &str,
        input: &ModelAssociationUpdateInput,
    ) -> Result<ModelProjectAssociationSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        self.model(resource_id, model_id)?;
        self.models
            .get_association(model_id, association_id)?
            .ok_or_else(|| invalid_model("project association does not exist"))?;
        let relationship = ModelRelationship::parse(&input.relationship)
            .ok_or_else(|| invalid_model("association relationship is invalid"))?;
        let notes = validate_optional_text(&input.notes, MAX_TEXT_LENGTH, "association notes")?;
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_MODEL_ASSOCIATION_UPDATED,
            summary: "Model project association updated (descriptive only)",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.models.update_association(
            resource_id,
            model_id,
            association_id,
            &AssociationUpdate {
                relationship: relationship.as_str(),
                notes: &notes,
                updated_at: &timestamp,
            },
            &event,
        )? {
            return Err(invalid_model("project association could not be updated"));
        }
        let updated = self
            .models
            .get_association(model_id, association_id)?
            .ok_or_else(|| invalid_model("project association does not exist"))?;
        ModelProjectAssociationSummary::from_record(&updated)
    }

    pub fn remove_association(
        &self,
        resource_id: &str,
        model_id: &str,
        association_id: &str,
    ) -> Result<(), AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        self.model(resource_id, model_id)?;
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_MODEL_ASSOCIATION_REMOVED,
            summary: "Model project association removed",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .models
            .remove_association(resource_id, model_id, association_id, &event)?
        {
            return Err(invalid_model("project association does not exist"));
        }
        Ok(())
    }

    pub fn summaries_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceModelSummary>, AppError> {
        let models = self.models.list_for_resource(resource_id)?;
        let associations = self.models.list_associations_for_resource(resource_id)?;
        let mut summaries = Vec::with_capacity(models.len());
        for model in &models {
            let mut model_associations = Vec::new();
            for association in &associations {
                if association.model_id == model.id {
                    model_associations
                        .push(ModelProjectAssociationSummary::from_record(association)?);
                }
            }
            summaries.push(ResourceModelSummary::from_record(model, model_associations));
        }
        Ok(summaries)
    }

    pub fn project_choices(&self) -> Result<Vec<ModelProjectChoice>, AppError> {
        let mut choices = Vec::new();
        for project in self.projects.list()? {
            if project.status == "archived" {
                continue;
            }
            choices.push(ModelProjectChoice {
                id: project.id,
                name: project.name,
            });
        }
        Ok(choices)
    }

    fn summary_for_model(
        &self,
        model: &ResourceModelRecord,
    ) -> Result<ResourceModelSummary, AppError> {
        let associations = self
            .models
            .list_associations_for_resource(&model.resource_id)?
            .into_iter()
            .filter(|association| association.model_id == model.id)
            .map(|association| ModelProjectAssociationSummary::from_record(&association))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ResourceModelSummary::from_record(model, associations))
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_model("resource does not exist"))
    }

    fn model(&self, resource_id: &str, model_id: &str) -> Result<ResourceModelRecord, AppError> {
        self.models
            .get(resource_id, model_id)?
            .ok_or_else(|| invalid_model("model does not exist"))
    }
}

impl ResourceModelSummary {
    pub(crate) fn from_record(
        record: &ResourceModelRecord,
        associations: Vec<ModelProjectAssociationSummary>,
    ) -> Self {
        Self {
            id: record.id.clone(),
            resource_id: record.resource_id.clone(),
            name: record.name.clone(),
            description: record.description.clone(),
            pricing_note: record.pricing_note.clone(),
            active: record.active,
            associations,
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        }
    }
}

impl ModelProjectAssociationSummary {
    pub(crate) fn from_record(record: &ModelProjectAssociationRecord) -> Result<Self, AppError> {
        Ok(Self {
            id: record.id.clone(),
            model_id: record.model_id.clone(),
            project_id: record.project_id.clone(),
            project_name: record.project_name.clone(),
            relationship: ModelRelationship::parse(&record.relationship)
                .ok_or_else(invalid_stored_model)?,
            notes: record.notes.clone(),
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }
}

fn validate_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_model(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn validate_optional_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_model(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn invalid_model(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_stored_model() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored model data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use super::{
        validate_optional_text, validate_text, ModelProjectAssociationSummary, ModelRelationship,
        ResourceModelSummary,
    };

    #[test]
    fn model_and_association_relationships_parse_exactly() {
        assert_eq!(
            ModelRelationship::parse("uses"),
            Some(ModelRelationship::Uses)
        );
        assert_eq!(
            ModelRelationship::parse("prefers"),
            Some(ModelRelationship::Prefers)
        );
        assert_eq!(
            ModelRelationship::parse(" prefers "),
            Some(ModelRelationship::Prefers)
        );
        for invalid in ["", "owned", "usage", "preference"] {
            assert_eq!(ModelRelationship::parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn model_text_validation_rejects_blank_and_control_values() {
        assert_eq!(
            validate_text("  Claude Sonnet  ", 120, "model name").unwrap(),
            "Claude Sonnet"
        );
        assert!(validate_text("   ", 120, "model name").is_err());
        assert!(validate_text("line\nbreak", 120, "model name").is_err());
        assert!(validate_text(&"x".repeat(121), 120, "model name").is_err());
        assert_eq!(
            validate_optional_text("", 10_000, "description").unwrap(),
            ""
        );
        assert!(validate_optional_text("tab\tvalue", 10_000, "description").is_err());
    }

    #[test]
    fn model_summaries_serialize_only_descriptive_fields() {
        let model = ResourceModelSummary {
            id: "model-1".to_owned(),
            resource_id: "resource-1".to_owned(),
            name: "Claude Sonnet".to_owned(),
            description: "Manual description".to_owned(),
            pricing_note: "$3 per million input tokens (descriptive only)".to_owned(),
            active: true,
            associations: vec![ModelProjectAssociationSummary {
                id: "association-1".to_owned(),
                model_id: "model-1".to_owned(),
                project_id: "project-1".to_owned(),
                project_name: "Merlin".to_owned(),
                relationship: ModelRelationship::Uses,
                notes: "Harness note is descriptive".to_owned(),
                created_at: "2026-12-04T00:00:00Z".to_owned(),
                updated_at: "2026-12-04T00:00:00Z".to_owned(),
            }],
            created_at: "2026-12-04T00:00:00Z".to_owned(),
            updated_at: "2026-12-04T00:00:00Z".to_owned(),
        };
        let value = serde_json::to_value(&model).expect("serialize model");
        let object = value.as_object().expect("model object");
        for forbidden in [
            "remainingAmount",
            "allowanceStatus",
            "usageRecords",
            "readiness",
            "projectActivity",
            "measuredConsumption",
        ] {
            assert!(
                !object.contains_key(forbidden),
                "{forbidden} must not exist"
            );
        }
        assert_eq!(object.get("active"), Some(&serde_json::json!(true)));
        assert_eq!(
            object.get("pricingNote"),
            Some(&serde_json::json!(
                "$3 per million input tokens (descriptive only)"
            ))
        );
        let association = object["associations"][0]
            .as_object()
            .expect("association object");
        assert_eq!(
            association.get("relationship"),
            Some(&serde_json::json!("uses"))
        );
        assert!(!association.contains_key("consumption"));
        assert!(!association.contains_key("readiness"));
    }
}
