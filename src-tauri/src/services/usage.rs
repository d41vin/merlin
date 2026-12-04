use serde::Serialize;
use serde_json::json;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use crate::db::allowances::{AllowanceRecord, AllowancesRepository, VerificationValues};
use crate::db::resources::{NewHistoryEvent, ResourcesRepository};
use crate::db::usage::{new_usage_id, UsageBalanceAdjustment, UsageRecord, UsageRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::allowances::{summarize_records, AllowanceBaseStatus, AllowanceSummary};
use crate::services::amount::normalize_amount;
use crate::services::resource_accounts::ensure_resource_mutable;

const MAX_NOTES_LENGTH: usize = 10_000;

pub const EVENT_USAGE_RECORDED: &str = "usage_recorded";
pub const EVENT_ALLOWANCE_VERIFIED: &str = "allowance_verified";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    Manual,
    Imported,
}

impl UsageSource {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "manual" => Some(Self::Manual),
            "imported" => Some(Self::Imported),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Imported => "imported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRecordSummary {
    pub id: String,
    pub resource_id: String,
    pub allowance_id: String,
    pub amount: String,
    pub unit: String,
    pub stated_remaining_amount: Option<String>,
    pub recorded_at: String,
    pub source: UsageSource,
    pub notes: String,
    pub created_at: String,
}

impl UsageRecordSummary {
    pub(crate) fn from_record(record: &UsageRecord) -> Result<Self, AppError> {
        Ok(Self {
            id: record.id.clone(),
            resource_id: record.resource_id.clone(),
            allowance_id: record.allowance_id.clone(),
            amount: record.amount.clone(),
            unit: record.unit.clone(),
            stated_remaining_amount: record.stated_remaining_amount.clone(),
            recorded_at: record.recorded_at.clone(),
            source: UsageSource::parse(&record.source).ok_or_else(invalid_stored_usage)?,
            notes: record.notes.clone(),
            created_at: record.created_at.clone(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UsageRecordCreateInput {
    pub amount: String,
    pub recorded_at: Option<String>,
    pub stated_remaining_amount: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AllowanceVerifyInput {
    pub verified_at: Option<String>,
    pub initial_amount: Option<String>,
    pub consumed_amount: Option<String>,
    pub remaining_amount: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ManualUsageEffect {
    HistoryOnly,
    AdjustBalance,
}

/// A manual usage record only writes a user-stated balance. It can never verify
/// the allowance or advance last_verified_at.
pub(crate) fn manual_usage_effect(stated_remaining: Option<&str>) -> ManualUsageEffect {
    match stated_remaining {
        Some(value) if !value.trim().is_empty() => ManualUsageEffect::AdjustBalance,
        _ => ManualUsageEffect::HistoryOnly,
    }
}

pub(crate) fn verification_advances(
    previous: Option<OffsetDateTime>,
    next: OffsetDateTime,
) -> bool {
    previous.is_none_or(|previous| next > previous)
}

pub struct UsageService<'a> {
    resources: ResourcesRepository<'a>,
    allowances: AllowancesRepository<'a>,
    usage: UsageRepository<'a>,
}

impl<'a> UsageService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
            allowances: AllowancesRepository::new(database),
            usage: UsageRepository::new(database),
        }
    }

    pub fn record_usage(
        &self,
        resource_id: &str,
        allowance_id: &str,
        input: &UsageRecordCreateInput,
    ) -> Result<UsageRecordSummary, AppError> {
        let resource = self
            .resources
            .get(resource_id)?
            .ok_or_else(|| invalid_usage("resource does not exist"))?;
        ensure_resource_mutable(&resource)?;
        let allowance = self.allowance(resource_id, allowance_id)?;
        let amount = normalize_amount(Some(&input.amount), "usage amount")?
            .ok_or_else(|| invalid_usage("usage amount is required"))?;
        let stated_remaining = normalize_amount(
            input.stated_remaining_amount.as_deref(),
            "stated remaining balance",
        )?;
        let recorded_at = normalize_timestamp(input.recorded_at.as_deref(), "usage recorded time")?;
        let notes = validate_optional_text(&input.notes, MAX_NOTES_LENGTH, "usage notes")?;
        let timestamp = utc_timestamp()?;
        let record = UsageRecord {
            id: new_usage_id(),
            resource_id: allowance.resource_id.clone(),
            allowance_id: allowance.id.clone(),
            amount,
            unit: allowance.unit.clone(),
            stated_remaining_amount: stated_remaining.clone(),
            recorded_at,
            source: UsageSource::Manual.as_str().to_owned(),
            notes,
            created_at: timestamp.clone(),
        };
        let event_metadata = json!({
            "allowanceId": record.allowance_id.clone(),
            "source": record.source.clone(),
            "amount": record.amount.clone(),
            "unit": record.unit.clone(),
            "statedRemainingAmount": record.stated_remaining_amount.clone(),
        })
        .to_string();
        let summary = match manual_usage_effect(stated_remaining.as_deref()) {
            ManualUsageEffect::AdjustBalance => "Manual usage recorded with a user-stated balance",
            ManualUsageEffect::HistoryOnly => "Manual usage recorded",
        };
        let event = NewHistoryEvent {
            event_type: EVENT_USAGE_RECORDED,
            summary,
            metadata_json: &event_metadata,
            occurred_at: &timestamp,
        };
        let adjustment =
            stated_remaining
                .as_deref()
                .map(|stated_remaining| UsageBalanceAdjustment {
                    remaining_amount: stated_remaining,
                    base_status: AllowanceBaseStatus::Expected.as_str(),
                    updated_at: &timestamp,
                });
        self.usage.create(&record, adjustment.as_ref(), &event)?;
        UsageRecordSummary::from_record(&record)
    }

    /// The explicit verification action. This is the only path that sets
    /// Verified or advances last_verified_at.
    pub fn verify_allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
        input: &AllowanceVerifyInput,
    ) -> Result<AllowanceSummary, AppError> {
        let resource = self
            .resources
            .get(resource_id)?
            .ok_or_else(|| invalid_usage("resource does not exist"))?;
        ensure_resource_mutable(&resource)?;
        let allowance = self.allowance(resource_id, allowance_id)?;
        let verified_at = normalize_timestamp(input.verified_at.as_deref(), "verification time")?;
        let parsed_verified_at = parse_timestamp(&verified_at)?;
        let previous_verified_at = allowance
            .last_verified_at
            .as_deref()
            .map(parse_timestamp)
            .transpose()?;
        if !verification_advances(previous_verified_at, parsed_verified_at) {
            return Err(invalid_usage(
                "verification time must be later than the recorded verification",
            ));
        }
        let initial_amount = normalize_amount(input.initial_amount.as_deref(), "initial amount")?
            .or_else(|| allowance.initial_amount.clone());
        let consumed_amount =
            normalize_amount(input.consumed_amount.as_deref(), "consumed amount")?
                .or_else(|| allowance.consumed_amount.clone());
        let remaining_amount =
            normalize_amount(input.remaining_amount.as_deref(), "remaining amount")?
                .or_else(|| allowance.remaining_amount.clone())
                .ok_or_else(|| {
                    invalid_usage("explicit verification requires a known remaining balance")
                })?;
        let timestamp = utc_timestamp()?;
        let event_metadata = json!({
            "allowanceId": allowance.id.clone(),
            "source": "user",
            "verifiedAt": verified_at.clone(),
            "initialAmount": initial_amount.clone(),
            "consumedAmount": consumed_amount.clone(),
            "remainingAmount": remaining_amount.clone(),
            "unit": allowance.unit.clone(),
        })
        .to_string();
        let event = NewHistoryEvent {
            event_type: EVENT_ALLOWANCE_VERIFIED,
            summary: "Allowance verified by explicit user action",
            metadata_json: &event_metadata,
            occurred_at: &timestamp,
        };
        let values = VerificationValues {
            initial_amount: initial_amount.as_deref(),
            consumed_amount: consumed_amount.as_deref(),
            remaining_amount: &remaining_amount,
            verified_at: &verified_at,
            updated_at: &timestamp,
        };
        if !self.allowances.apply_verification(
            &allowance.resource_id,
            &allowance.id,
            &values,
            &event,
        )? {
            return Err(invalid_usage("allowance could not be verified"));
        }
        let updated = self.allowance(&allowance.resource_id, &allowance.id)?;
        let usage = self
            .usage
            .list_for_allowance(&updated.resource_id, &updated.id)?;
        let mut summaries = summarize_records(
            std::slice::from_ref(&updated),
            &usage,
            OffsetDateTime::now_utc(),
        )?;
        summaries
            .pop()
            .ok_or_else(|| invalid_usage("verified allowance could not be summarized"))
    }

    fn allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<AllowanceRecord, AppError> {
        let allowance = self
            .allowances
            .get(resource_id, allowance_id)?
            .ok_or_else(|| invalid_usage("allowance does not exist"))?;
        if allowance.trashed_at.is_some() {
            return Err(invalid_usage(
                "allowance is in Trash; restore it before recording usage or verification",
            ));
        }
        Ok(allowance)
    }
}

fn normalize_timestamp(value: Option<&str>, label: &str) -> Result<String, AppError> {
    let Some(value) = value else {
        return utc_timestamp();
    };
    let value = value.trim();
    if value.is_empty() {
        return utc_timestamp();
    }
    let parsed = OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| invalid_usage(format!("{label} must be an ISO 8601 timestamp")))?
        .to_offset(UtcOffset::UTC);
    parsed
        .format(&Rfc3339)
        .map_err(|_| invalid_usage(format!("{label} must be an ISO 8601 timestamp")))
}

fn parse_timestamp(value: &str) -> Result<OffsetDateTime, AppError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map(|timestamp| timestamp.to_offset(UtcOffset::UTC))
        .map_err(|_| invalid_stored_usage())
}

fn validate_optional_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_usage(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn invalid_usage(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_stored_usage() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored usage data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::{manual_usage_effect, verification_advances, ManualUsageEffect};
    use crate::services::allowances::AllowanceBaseStatus;

    #[test]
    fn a_manual_usage_record_only_adjusts_a_balance_when_the_user_states_one() {
        assert_eq!(manual_usage_effect(None), ManualUsageEffect::HistoryOnly);
        assert_eq!(
            manual_usage_effect(Some("   ")),
            ManualUsageEffect::HistoryOnly
        );
        assert_eq!(
            manual_usage_effect(Some("0")),
            ManualUsageEffect::AdjustBalance
        );
        assert_eq!(
            manual_usage_effect(Some("12.5")),
            ManualUsageEffect::AdjustBalance
        );
        assert_ne!(AllowanceBaseStatus::Expected.as_str(), "verified");
    }

    #[test]
    fn verification_timestamps_can_only_advance() {
        assert!(verification_advances(
            None,
            datetime!(2026-12-02 00:00:00 UTC)
        ));
        assert!(verification_advances(
            Some(datetime!(2026-12-01 00:00:00 UTC)),
            datetime!(2026-12-02 00:00:00 UTC)
        ));
        assert!(!verification_advances(
            Some(datetime!(2026-12-02 00:00:00 UTC)),
            datetime!(2026-12-02 00:00:00 UTC)
        ));
        assert!(!verification_advances(
            Some(datetime!(2026-12-03 00:00:00 UTC)),
            datetime!(2026-12-02 00:00:00 UTC)
        ));
    }
}
