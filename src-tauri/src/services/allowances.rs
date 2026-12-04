use std::collections::HashMap;

use serde::Serialize;
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{Date, Duration, Month, OffsetDateTime, Time, UtcOffset, Weekday};

use crate::db::allowances::{new_allowance_id, AllowanceRecord, AllowancesRepository};
use crate::db::resource_accounts::ResourceAccountsRepository;
use crate::db::resources::{NewHistoryEvent, ResourceRecord, ResourcesRepository};
use crate::db::usage::UsageRecord;
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::amount::normalize_amount;
use crate::services::resource_accounts::ensure_resource_mutable;

const MAX_NAME_LENGTH: usize = 120;
const MAX_UNIT_LENGTH: usize = 40;
const MAX_NOTES_LENGTH: usize = 10_000;
const MAX_GROUP_LENGTH: usize = 120;
const MAX_TRASH_REASON_LENGTH: usize = 2000;
const EXPIRING_WINDOW_DAYS: i64 = 7;

const EVENT_ALLOWANCE_CREATED: &str = "allowance_created";
const EVENT_ALLOWANCE_UPDATED: &str = "allowance_updated";
const EVENT_ALLOWANCE_STATUS_CHANGED: &str = "allowance_status_changed";
const EVENT_ALLOWANCE_TRASHED: &str = "allowance_trashed";
const EVENT_ALLOWANCE_RESTORED: &str = "allowance_restored";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AllowanceScope {
    ResourceShared,
    AccountSpecific,
}

impl AllowanceScope {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "resource_shared" => Some(Self::ResourceShared),
            "account_specific" => Some(Self::AccountSpecific),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ResourceShared => "resource_shared",
            Self::AccountSpecific => "account_specific",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AllowanceBaseStatus {
    Expected,
    Stale,
    Unknown,
    Verified,
}

impl AllowanceBaseStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "expected" => Some(Self::Expected),
            "stale" => Some(Self::Stale),
            "unknown" => Some(Self::Unknown),
            "verified" => Some(Self::Verified),
            _ => None,
        }
    }

    pub fn parse_writable(value: &str) -> Option<Self> {
        match Self::parse(value)? {
            Self::Expected => Some(Self::Expected),
            Self::Stale => Some(Self::Stale),
            Self::Unknown => Some(Self::Unknown),
            Self::Verified => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expected => "expected",
            Self::Stale => "stale",
            Self::Unknown => "unknown",
            Self::Verified => "verified",
        }
    }
}

/// Presentation status. Expired is derived from expires_at and never stored as a
/// user-selected base status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AllowanceStatus {
    Verified,
    Expected,
    Stale,
    Unknown,
    Expired,
}

impl AllowanceStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "verified" => Some(Self::Verified),
            "expected" => Some(Self::Expected),
            "stale" => Some(Self::Stale),
            "unknown" => Some(Self::Unknown),
            "expired" => Some(Self::Expired),
            _ => None,
        }
    }

    fn sort_key(self) -> u8 {
        match self {
            Self::Verified => 0,
            Self::Expected => 1,
            Self::Stale => 2,
            Self::Unknown => 3,
            Self::Expired => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetType {
    None,
    Daily,
    Weekly,
    Monthly,
    FixedDate,
    RollingWindow,
    CustomDate,
}

impl ResetType {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "none" => Some(Self::None),
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            "fixed_date" => Some(Self::FixedDate),
            "rolling_window" => Some(Self::RollingWindow),
            "custom_date" => Some(Self::CustomDate),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::FixedDate => "fixed_date",
            Self::RollingWindow => "rolling_window",
            Self::CustomDate => "custom_date",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregationBasis {
    ProviderConfirmed,
    ManuallyDeclared,
}

impl AggregationBasis {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "provider_confirmed" => Some(Self::ProviderConfirmed),
            "manually_declared" => Some(Self::ManuallyDeclared),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProviderConfirmed => "provider_confirmed",
            Self::ManuallyDeclared => "manually_declared",
        }
    }
}

/// Provenance of the explicit verification timestamp. Phase 4 has no provider
/// check, so the only possible value is an explicit user action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationSource {
    User,
}

impl VerificationSource {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "user" => Some(Self::User),
            _ => None,
        }
    }
}

/// Where the currently displayed remaining balance came from. Manual means a
/// user-stated balance adjustment recorded with usage, never a provider check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BalanceSource {
    Verified,
    Manual,
    Declared,
    Stale,
    Unknown,
    Expired,
}

/// Effective capacity of one allowance. Unknown, Stale, and Expired capacities
/// are never treated as a known usable balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowanceCapacity {
    Verified,
    Expected,
    Unknown,
    Stale,
    Expired,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowanceSummary {
    pub id: String,
    pub resource_id: String,
    pub account_id: Option<String>,
    pub overrides_allowance_id: Option<String>,
    pub overrides_allowance_name: Option<String>,
    pub name: String,
    pub scope: AllowanceScope,
    pub initial_amount: Option<String>,
    pub consumed_amount: Option<String>,
    pub remaining_amount: Option<String>,
    pub unit: String,
    pub reset_type: ResetType,
    pub reset_at: Option<String>,
    pub expires_at: Option<String>,
    pub status: AllowanceStatus,
    pub base_status: AllowanceBaseStatus,
    pub last_verified_at: Option<String>,
    pub verification_source: Option<VerificationSource>,
    pub balance_source: BalanceSource,
    pub aggregation_group: Option<String>,
    pub aggregation_basis: Option<AggregationBasis>,
    pub expiring: bool,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAllowanceListSummary {
    pub shared_count: usize,
    pub account_specific_count: usize,
    pub statuses: Vec<AllowanceStatus>,
    pub expiring: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowanceStatusFilter {
    Expiring,
    Expired,
    Expected,
    Stale,
    Unknown,
}

impl AllowanceStatusFilter {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "expiring" => Some(Self::Expiring),
            "expired" => Some(Self::Expired),
            "expected" => Some(Self::Expected),
            "stale" => Some(Self::Stale),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }

    pub fn matches(self, allowance: &AllowanceSummary) -> bool {
        match self {
            Self::Expiring => allowance.expiring,
            Self::Expired => allowance.status == AllowanceStatus::Expired,
            Self::Expected => allowance.status == AllowanceStatus::Expected,
            Self::Stale => allowance.status == AllowanceStatus::Stale,
            Self::Unknown => allowance.status == AllowanceStatus::Unknown,
        }
    }

    pub fn matches_summary(self, summary: &ResourceAllowanceListSummary) -> bool {
        match self {
            Self::Expiring => summary.expiring,
            Self::Expired => summary.statuses.contains(&AllowanceStatus::Expired),
            Self::Expected => summary.statuses.contains(&AllowanceStatus::Expected),
            Self::Stale => summary.statuses.contains(&AllowanceStatus::Stale),
            Self::Unknown => summary.statuses.contains(&AllowanceStatus::Unknown),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowanceCreateInput {
    pub name: String,
    pub scope: String,
    pub account_id: Option<String>,
    pub overrides_allowance_id: Option<String>,
    pub initial_amount: Option<String>,
    pub consumed_amount: Option<String>,
    pub remaining_amount: Option<String>,
    pub unit: String,
    pub reset_type: String,
    pub reset_at: Option<String>,
    pub expires_at: Option<String>,
    pub status: String,
    pub aggregation_group: Option<String>,
    pub aggregation_basis: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowanceUpdateInput {
    pub name: String,
    pub scope: String,
    pub account_id: Option<String>,
    pub overrides_allowance_id: Option<String>,
    pub initial_amount: Option<String>,
    pub consumed_amount: Option<String>,
    pub remaining_amount: Option<String>,
    pub unit: String,
    pub reset_type: String,
    pub reset_at: Option<String>,
    pub expires_at: Option<String>,
    pub aggregation_group: Option<String>,
    pub aggregation_basis: Option<String>,
    pub notes: String,
}

pub struct AllowanceService<'a> {
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
    allowances: AllowancesRepository<'a>,
    usage: crate::db::usage::UsageRepository<'a>,
}

impl<'a> AllowanceService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
            allowances: AllowancesRepository::new(database),
            usage: crate::db::usage::UsageRepository::new(database),
        }
    }

    pub fn create(
        &self,
        resource_id: &str,
        input: &AllowanceCreateInput,
    ) -> Result<AllowanceSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let base_status = AllowanceBaseStatus::parse_writable(&input.status)
            .ok_or_else(invalid_allowance_status)?;
        let validated = self.validate_fields(resource_id, input)?;
        let timestamp = utc_timestamp()?;
        let record = AllowanceRecord {
            id: new_allowance_id(),
            resource_id: resource.id.clone(),
            account_id: validated.account_id,
            overrides_allowance_id: validated.overrides_allowance_id,
            name: validated.name,
            scope: validated.scope.as_str().to_owned(),
            initial_amount: validated.initial_amount,
            consumed_amount: validated.consumed_amount,
            remaining_amount: validated.remaining_amount,
            unit: validated.unit,
            reset_type: validated.reset_type.as_str().to_owned(),
            reset_at: validated.reset_at,
            expires_at: validated.expires_at,
            allowance_status: base_status.as_str().to_owned(),
            last_verified_at: None,
            verification_source: None,
            aggregation_group: validated.aggregation_group,
            aggregation_basis: validated
                .aggregation_basis
                .map(|basis| basis.as_str().to_owned()),
            notes: validated.notes,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
            trashed_at: None,
            trash_reason: None,
        };
        let event = NewHistoryEvent {
            event_type: EVENT_ALLOWANCE_CREATED,
            summary: "Allowance created",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        self.allowances.create(&record, &event)?;
        self.summary_for_record(&record, OffsetDateTime::now_utc())
    }

    pub fn update(
        &self,
        resource_id: &str,
        allowance_id: &str,
        input: &AllowanceUpdateInput,
    ) -> Result<AllowanceSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.allowance(resource_id, allowance_id)?;
        ensure_allowance_live(&current)?;
        let validated = self.validate_fields(resource_id, input)?;
        let balance_changed = current.initial_amount != validated.initial_amount
            || current.consumed_amount != validated.consumed_amount
            || current.remaining_amount != validated.remaining_amount
            || current.unit != validated.unit;
        let status_downgraded =
            balance_changed && current.allowance_status == AllowanceBaseStatus::Verified.as_str();
        let allowance_status = if status_downgraded {
            AllowanceBaseStatus::Expected
        } else {
            AllowanceBaseStatus::parse(&current.allowance_status)
                .ok_or_else(invalid_stored_allowance)?
        };
        let timestamp = utc_timestamp()?;
        let record = AllowanceRecord {
            id: current.id.clone(),
            resource_id: current.resource_id.clone(),
            account_id: validated.account_id,
            overrides_allowance_id: validated.overrides_allowance_id,
            name: validated.name,
            scope: validated.scope.as_str().to_owned(),
            initial_amount: validated.initial_amount,
            consumed_amount: validated.consumed_amount,
            remaining_amount: validated.remaining_amount,
            unit: validated.unit,
            reset_type: validated.reset_type.as_str().to_owned(),
            reset_at: validated.reset_at,
            expires_at: validated.expires_at,
            allowance_status: allowance_status.as_str().to_owned(),
            last_verified_at: current.last_verified_at.clone(),
            verification_source: current.verification_source.clone(),
            aggregation_group: validated.aggregation_group,
            aggregation_basis: validated
                .aggregation_basis
                .map(|basis| basis.as_str().to_owned()),
            notes: validated.notes,
            created_at: current.created_at.clone(),
            updated_at: timestamp.clone(),
            trashed_at: current.trashed_at.clone(),
            trash_reason: current.trash_reason.clone(),
        };
        let event = NewHistoryEvent {
            event_type: EVENT_ALLOWANCE_UPDATED,
            summary: if status_downgraded {
                "Allowance details updated; changed balance is now Expected"
            } else {
                "Allowance details updated"
            },
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.allowances.update(&record, &event)? {
            return Err(invalid_allowance("allowance could not be updated"));
        }
        self.summary_for_record(&record, OffsetDateTime::now_utc())
    }

    pub fn set_status(
        &self,
        resource_id: &str,
        allowance_id: &str,
        status: &str,
    ) -> Result<AllowanceSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.allowance(resource_id, allowance_id)?;
        ensure_allowance_live(&current)?;
        let status =
            AllowanceBaseStatus::parse_writable(status).ok_or_else(invalid_allowance_status)?;
        if current.allowance_status == status.as_str() {
            return self.summary_for_record(&current, OffsetDateTime::now_utc());
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_ALLOWANCE_STATUS_CHANGED,
            summary: match status {
                AllowanceBaseStatus::Expected => "Allowance status changed to Expected",
                AllowanceBaseStatus::Stale => "Allowance status changed to Stale",
                AllowanceBaseStatus::Unknown => "Allowance status changed to Unknown",
                AllowanceBaseStatus::Verified => unreachable!("verified status is reserved"),
            },
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.allowances.set_status(
            resource_id,
            allowance_id,
            status.as_str(),
            &timestamp,
            &event,
        )? {
            return Err(invalid_allowance("allowance could not be updated"));
        }
        let updated = self.allowance(resource_id, allowance_id)?;
        self.summary_for_record(&updated, OffsetDateTime::now_utc())
    }

    /// Moves an allowance to trash without changing any source value and without
    /// deleting usage records. A shared allowance with dependent overrides is
    /// refused until the user resolves them explicitly.
    pub fn trash(
        &self,
        resource_id: &str,
        allowance_id: &str,
        reason: &str,
    ) -> Result<AllowanceSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.allowance(resource_id, allowance_id)?;
        if current.trashed_at.is_some() {
            return self.summary_for_record(&current, OffsetDateTime::now_utc());
        }
        if current.scope == AllowanceScope::ResourceShared.as_str()
            && self.allowances.count_overrides(resource_id, allowance_id)? > 0
        {
            return Err(invalid_allowance(
                "resolve dependent overrides before moving this shared allowance to Trash",
            ));
        }
        let reason = validate_optional_text(reason, MAX_TRASH_REASON_LENGTH, "trash reason")?;
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_ALLOWANCE_TRASHED,
            summary: "Allowance moved to Trash",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.allowances.trash(
            resource_id,
            allowance_id,
            &timestamp,
            (!reason.is_empty()).then_some(reason.as_str()),
            &event,
        )? {
            return Err(invalid_allowance("allowance could not be moved to trash"));
        }
        let updated = self.allowance(resource_id, allowance_id)?;
        self.summary_for_record(&updated, OffsetDateTime::now_utc())
    }

    pub fn restore(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<AllowanceSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.allowance(resource_id, allowance_id)?;
        if current.trashed_at.is_none() {
            return self.summary_for_record(&current, OffsetDateTime::now_utc());
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_ALLOWANCE_RESTORED,
            summary: "Allowance restored from Trash",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .allowances
            .restore(resource_id, allowance_id, &timestamp, &event)?
        {
            return Err(invalid_allowance("allowance could not be restored"));
        }
        let updated = self.allowance(resource_id, allowance_id)?;
        self.summary_for_record(&updated, OffsetDateTime::now_utc())
    }

    fn summary_for_record(
        &self,
        record: &AllowanceRecord,
        now: OffsetDateTime,
    ) -> Result<AllowanceSummary, AppError> {
        let override_name = match record.overrides_allowance_id.as_deref() {
            Some(id) => self
                .allowances
                .get(&record.resource_id, id)?
                .map(|target| target.name),
            None => None,
        };
        let usage = self
            .usage
            .list_for_allowance(&record.resource_id, &record.id)?;
        let mut summaries = summarize_records(std::slice::from_ref(record), &usage, now)?;
        let summary = summaries
            .pop()
            .ok_or_else(|| invalid_allowance("allowance could not be summarized"))?;
        Ok(AllowanceSummary {
            overrides_allowance_name: override_name,
            ..summary
        })
    }

    fn validate_fields(
        &self,
        resource_id: &str,
        input: &impl AllowanceFields,
    ) -> Result<ValidatedAllowance, AppError> {
        let name = validate_text(&input.name(), MAX_NAME_LENGTH, "allowance name")?;
        let unit = validate_text(&input.unit(), MAX_UNIT_LENGTH, "allowance unit")?;
        let notes = validate_optional_text(&input.notes(), MAX_NOTES_LENGTH, "allowance notes")?;
        let scope = AllowanceScope::parse(&input.scope())
            .ok_or_else(|| invalid_allowance("allowance scope is invalid"))?;
        let account_id = input
            .account_id()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let overrides_allowance_id = input
            .overrides_allowance_id()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        match scope {
            AllowanceScope::ResourceShared => {
                if account_id.is_some() {
                    return Err(invalid_allowance(
                        "a resource-shared allowance cannot have an account",
                    ));
                }
                if overrides_allowance_id.is_some() {
                    return Err(invalid_allowance(
                        "a resource-shared allowance cannot override another allowance",
                    ));
                }
            }
            AllowanceScope::AccountSpecific => {
                let account_id = account_id.as_deref().ok_or_else(|| {
                    invalid_allowance("an account-specific allowance requires an account")
                })?;
                if self.accounts.get(resource_id, account_id)?.is_none() {
                    return Err(invalid_allowance(
                        "the allowance account must belong to the same resource",
                    ));
                }
                if let Some(override_id) = overrides_allowance_id.as_deref() {
                    let target = self
                        .allowances
                        .get(resource_id, override_id)?
                        .ok_or_else(|| {
                            invalid_allowance(
                                "the override target must be a resource-shared allowance on the same resource",
                            )
                        })?;
                    if target.scope != AllowanceScope::ResourceShared.as_str()
                        || target.trashed_at.is_some()
                    {
                        return Err(invalid_allowance(
                            "only a live resource-shared allowance can be overridden",
                        ));
                    }
                }
            }
        }
        let initial_amount = normalize_amount(input.initial_amount().as_deref(), "initial amount")?;
        let consumed_amount =
            normalize_amount(input.consumed_amount().as_deref(), "consumed amount")?;
        let remaining_amount =
            normalize_amount(input.remaining_amount().as_deref(), "remaining amount")?;
        let reset_type = ResetType::parse(&input.reset_type())
            .ok_or_else(|| invalid_allowance("reset type is invalid"))?;
        let reset_at = normalize_reset_schedule(reset_type, input.reset_at().as_deref())?;
        let expires_at = normalize_expires_at(input.expires_at().as_deref())?;
        let aggregation_group = input
            .aggregation_group()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        if let Some(group) = aggregation_group.as_deref() {
            if group.len() > MAX_GROUP_LENGTH || group.chars().any(char::is_control) {
                return Err(invalid_allowance("aggregation group is invalid"));
            }
        }
        let aggregation_basis = input
            .aggregation_basis()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .map(|value| {
                AggregationBasis::parse(&value)
                    .ok_or_else(|| invalid_allowance("aggregation basis is invalid"))
            })
            .transpose()?;
        if aggregation_group.is_some() != aggregation_basis.is_some() {
            return Err(invalid_allowance(
                "aggregation group and basis must be provided together",
            ));
        }
        Ok(ValidatedAllowance {
            name,
            scope,
            account_id,
            overrides_allowance_id,
            initial_amount,
            consumed_amount,
            remaining_amount,
            unit,
            reset_type,
            reset_at,
            expires_at,
            aggregation_group,
            aggregation_basis,
            notes,
        })
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_allowance("resource does not exist"))
    }

    fn allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<AllowanceRecord, AppError> {
        self.allowances
            .get(resource_id, allowance_id)?
            .ok_or_else(|| invalid_allowance("allowance does not exist"))
    }
}

pub(crate) fn summarize_records(
    records: &[AllowanceRecord],
    usage_records: &[UsageRecord],
    now: OffsetDateTime,
) -> Result<Vec<AllowanceSummary>, AppError> {
    let names: HashMap<&str, &str> = records
        .iter()
        .map(|record| (record.id.as_str(), record.name.as_str()))
        .collect();
    let mut manual_adjustments: HashMap<&str, OffsetDateTime> = HashMap::new();
    for usage in usage_records {
        if usage.stated_remaining_amount.is_none() {
            continue;
        }
        let recorded_at = parse_stored_timestamp(&usage.recorded_at)?;
        manual_adjustments
            .entry(usage.allowance_id.as_str())
            .and_modify(|existing| {
                if recorded_at > *existing {
                    *existing = recorded_at;
                }
            })
            .or_insert(recorded_at);
    }
    records
        .iter()
        .map(|record| {
            let override_name = record
                .overrides_allowance_id
                .as_deref()
                .and_then(|id| names.get(id).copied())
                .map(str::to_owned);
            let manual_balance =
                manual_adjustments
                    .get(record.id.as_str())
                    .is_some_and(|adjusted_at| {
                        record
                            .last_verified_at
                            .as_deref()
                            .and_then(|value| OffsetDateTime::parse(value, &Rfc3339).ok())
                            .is_none_or(|verified_at| *adjusted_at > verified_at)
                    });
            AllowanceSummary::from_record(record, override_name, manual_balance, now)
        })
        .collect()
}

trait AllowanceFields {
    fn name(&self) -> String;
    fn scope(&self) -> String;
    fn account_id(&self) -> Option<String>;
    fn overrides_allowance_id(&self) -> Option<String>;
    fn initial_amount(&self) -> Option<String>;
    fn consumed_amount(&self) -> Option<String>;
    fn remaining_amount(&self) -> Option<String>;
    fn unit(&self) -> String;
    fn reset_type(&self) -> String;
    fn reset_at(&self) -> Option<String>;
    fn expires_at(&self) -> Option<String>;
    fn aggregation_group(&self) -> Option<String>;
    fn aggregation_basis(&self) -> Option<String>;
    fn notes(&self) -> String;
}

impl AllowanceFields for AllowanceCreateInput {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn scope(&self) -> String {
        self.scope.clone()
    }
    fn account_id(&self) -> Option<String> {
        self.account_id.clone()
    }
    fn overrides_allowance_id(&self) -> Option<String> {
        self.overrides_allowance_id.clone()
    }
    fn initial_amount(&self) -> Option<String> {
        self.initial_amount.clone()
    }
    fn consumed_amount(&self) -> Option<String> {
        self.consumed_amount.clone()
    }
    fn remaining_amount(&self) -> Option<String> {
        self.remaining_amount.clone()
    }
    fn unit(&self) -> String {
        self.unit.clone()
    }
    fn reset_type(&self) -> String {
        self.reset_type.clone()
    }
    fn reset_at(&self) -> Option<String> {
        self.reset_at.clone()
    }
    fn expires_at(&self) -> Option<String> {
        self.expires_at.clone()
    }
    fn aggregation_group(&self) -> Option<String> {
        self.aggregation_group.clone()
    }
    fn aggregation_basis(&self) -> Option<String> {
        self.aggregation_basis.clone()
    }
    fn notes(&self) -> String {
        self.notes.clone()
    }
}

impl AllowanceFields for AllowanceUpdateInput {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn scope(&self) -> String {
        self.scope.clone()
    }
    fn account_id(&self) -> Option<String> {
        self.account_id.clone()
    }
    fn overrides_allowance_id(&self) -> Option<String> {
        self.overrides_allowance_id.clone()
    }
    fn initial_amount(&self) -> Option<String> {
        self.initial_amount.clone()
    }
    fn consumed_amount(&self) -> Option<String> {
        self.consumed_amount.clone()
    }
    fn remaining_amount(&self) -> Option<String> {
        self.remaining_amount.clone()
    }
    fn unit(&self) -> String {
        self.unit.clone()
    }
    fn reset_type(&self) -> String {
        self.reset_type.clone()
    }
    fn reset_at(&self) -> Option<String> {
        self.reset_at.clone()
    }
    fn expires_at(&self) -> Option<String> {
        self.expires_at.clone()
    }
    fn aggregation_group(&self) -> Option<String> {
        self.aggregation_group.clone()
    }
    fn aggregation_basis(&self) -> Option<String> {
        self.aggregation_basis.clone()
    }
    fn notes(&self) -> String {
        self.notes.clone()
    }
}

struct ValidatedAllowance {
    name: String,
    scope: AllowanceScope,
    account_id: Option<String>,
    overrides_allowance_id: Option<String>,
    initial_amount: Option<String>,
    consumed_amount: Option<String>,
    remaining_amount: Option<String>,
    unit: String,
    reset_type: ResetType,
    reset_at: Option<String>,
    expires_at: Option<String>,
    aggregation_group: Option<String>,
    aggregation_basis: Option<AggregationBasis>,
    notes: String,
}

impl AllowanceSummary {
    pub(crate) fn from_record(
        record: &AllowanceRecord,
        overrides_allowance_name: Option<String>,
        manual_balance: bool,
        now: OffsetDateTime,
    ) -> Result<Self, AppError> {
        let scope = AllowanceScope::parse(&record.scope).ok_or_else(invalid_stored_allowance)?;
        let base_status = AllowanceBaseStatus::parse(&record.allowance_status)
            .ok_or_else(invalid_stored_allowance)?;
        let reset_type =
            ResetType::parse(&record.reset_type).ok_or_else(invalid_stored_allowance)?;
        let expires = parse_optional_timestamp(record.expires_at.as_deref())
            .map_err(|_| invalid_stored_allowance())?;
        let anchor = parse_optional_timestamp(
            record
                .last_verified_at
                .as_deref()
                .or(Some(record.created_at.as_str())),
        )
        .map_err(|_| invalid_stored_allowance())?
        .ok_or_else(invalid_stored_allowance)?;
        let status = derive_allowance_status(
            &AllowanceTiming {
                base_status,
                expires_at: expires,
                anchor,
                reset_type,
                reset_at: record.reset_at.as_deref(),
            },
            now,
        );
        let expiring = is_expiring(expires, now);
        let aggregation_group = record.aggregation_group.clone();
        let aggregation_basis = record
            .aggregation_basis
            .as_deref()
            .map(|value| AggregationBasis::parse(value).ok_or_else(invalid_stored_allowance))
            .transpose()?;
        if aggregation_group.is_some() != aggregation_basis.is_some() {
            return Err(invalid_stored_allowance());
        }
        let verification_source = record
            .verification_source
            .as_deref()
            .map(|value| VerificationSource::parse(value).ok_or_else(invalid_stored_allowance))
            .transpose()?;
        Ok(Self {
            id: record.id.clone(),
            resource_id: record.resource_id.clone(),
            account_id: record.account_id.clone(),
            overrides_allowance_id: record.overrides_allowance_id.clone(),
            overrides_allowance_name,
            name: record.name.clone(),
            scope,
            initial_amount: record.initial_amount.clone(),
            consumed_amount: record.consumed_amount.clone(),
            remaining_amount: record.remaining_amount.clone(),
            unit: record.unit.clone(),
            reset_type,
            reset_at: record.reset_at.clone(),
            expires_at: record.expires_at.clone(),
            status,
            base_status,
            last_verified_at: record.last_verified_at.clone(),
            verification_source,
            balance_source: balance_source(status, manual_balance),
            aggregation_group,
            aggregation_basis,
            expiring,
            notes: record.notes.clone(),
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }

    pub fn capacity(&self) -> AllowanceCapacity {
        allowance_capacity(self.status, self.remaining_amount.is_some())
    }
}

impl ResourceAllowanceListSummary {
    pub fn from_summaries(allowances: &[AllowanceSummary]) -> Option<Self> {
        if allowances.is_empty() {
            return None;
        }
        let mut statuses: Vec<AllowanceStatus> = Vec::new();
        let mut expiring = false;
        for allowance in allowances {
            if !statuses.contains(&allowance.status) {
                statuses.push(allowance.status);
            }
            expiring |= allowance.expiring;
        }
        statuses.sort_by_key(|status| status.sort_key());
        Some(Self {
            shared_count: allowances
                .iter()
                .filter(|allowance| allowance.scope == AllowanceScope::ResourceShared)
                .count(),
            account_specific_count: allowances
                .iter()
                .filter(|allowance| allowance.scope == AllowanceScope::AccountSpecific)
                .count(),
            statuses,
            expiring,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AllowanceTiming<'a> {
    pub base_status: AllowanceBaseStatus,
    pub expires_at: Option<OffsetDateTime>,
    pub anchor: OffsetDateTime,
    pub reset_type: ResetType,
    pub reset_at: Option<&'a str>,
}

/// Expiry takes presentation precedence over a stored verification state. A reset
/// after the last verification (or since creation when never verified) makes the
/// current cycle Expected until the user explicitly checks it.
pub fn derive_allowance_status(
    timing: &AllowanceTiming<'_>,
    now: OffsetDateTime,
) -> AllowanceStatus {
    if timing.expires_at.is_some_and(|expires| expires <= now) {
        return AllowanceStatus::Expired;
    }
    if reset_occurred_since(timing.reset_type, timing.reset_at, timing.anchor, now) {
        return AllowanceStatus::Expected;
    }
    match timing.base_status {
        AllowanceBaseStatus::Verified => AllowanceStatus::Verified,
        AllowanceBaseStatus::Expected => AllowanceStatus::Expected,
        AllowanceBaseStatus::Stale => AllowanceStatus::Stale,
        AllowanceBaseStatus::Unknown => AllowanceStatus::Unknown,
    }
}

pub fn allowance_capacity(
    status: AllowanceStatus,
    has_remaining_amount: bool,
) -> AllowanceCapacity {
    match status {
        AllowanceStatus::Expired => AllowanceCapacity::Expired,
        AllowanceStatus::Stale => AllowanceCapacity::Stale,
        AllowanceStatus::Unknown => AllowanceCapacity::Unknown,
        AllowanceStatus::Verified => {
            if has_remaining_amount {
                AllowanceCapacity::Verified
            } else {
                AllowanceCapacity::Unknown
            }
        }
        AllowanceStatus::Expected => {
            if has_remaining_amount {
                AllowanceCapacity::Expected
            } else {
                AllowanceCapacity::Unknown
            }
        }
    }
}

/// A manual adjustment can only make a known balance Expected. It never upgrades
/// a balance to Verified.
pub fn balance_source(status: AllowanceStatus, manual_balance: bool) -> BalanceSource {
    match status {
        AllowanceStatus::Verified => BalanceSource::Verified,
        AllowanceStatus::Expected => {
            if manual_balance {
                BalanceSource::Manual
            } else {
                BalanceSource::Declared
            }
        }
        AllowanceStatus::Stale => BalanceSource::Stale,
        AllowanceStatus::Unknown => BalanceSource::Unknown,
        AllowanceStatus::Expired => BalanceSource::Expired,
    }
}

pub fn is_expiring(expires_at: Option<OffsetDateTime>, now: OffsetDateTime) -> bool {
    expires_at.is_some_and(|expires| {
        expires > now && expires <= now + Duration::days(EXPIRING_WINDOW_DAYS)
    })
}

/// Returns the allowance that is effective for one account. An override replaces
/// the shared allowance; it is never added to it. Removing the override returns
/// the shared record again.
pub fn effective_allowance_for_shared<'a>(
    shared: &'a AllowanceSummary,
    account_specific: &'a [AllowanceSummary],
) -> &'a AllowanceSummary {
    account_specific
        .iter()
        .find(|allowance| allowance.overrides_allowance_id.as_deref() == Some(shared.id.as_str()))
        .unwrap_or(shared)
}

pub fn reset_occurred_since(
    reset_type: ResetType,
    reset_at: Option<&str>,
    anchor: OffsetDateTime,
    now: OffsetDateTime,
) -> bool {
    let Some(reset_at) = reset_at else {
        return false;
    };
    if reset_type == ResetType::None {
        return false;
    }
    match reset_type {
        ResetType::None => false,
        ResetType::FixedDate | ResetType::CustomDate => parse_datetime_or_date(reset_at)
            .map(|boundary| boundary > anchor && boundary <= now)
            .unwrap_or(false),
        ResetType::RollingWindow => parse_rolling_days(reset_at)
            .map(|days| anchor + Duration::days(days) <= now)
            .unwrap_or(false),
        ResetType::Daily | ResetType::Weekly | ResetType::Monthly => {
            latest_reset_boundary(reset_type, reset_at, now)
                .map(|boundary| boundary > anchor)
                .unwrap_or(false)
        }
    }
}

fn latest_reset_boundary(
    reset_type: ResetType,
    reset_at: &str,
    now: OffsetDateTime,
) -> Option<OffsetDateTime> {
    match reset_type {
        ResetType::Daily => {
            let time = parse_time(reset_at)?;
            let today = now.date().with_time(time).assume_utc();
            if today <= now {
                Some(today)
            } else {
                now.date()
                    .previous_day()
                    .map(|date| date.with_time(time).assume_utc())
            }
        }
        ResetType::Weekly => {
            let (weekday, time) = parse_weekly(reset_at)?;
            let mut date = now.date();
            for _ in 0..=7 {
                if date.weekday() == weekday {
                    let candidate = date.with_time(time).assume_utc();
                    if candidate <= now {
                        return Some(candidate);
                    }
                }
                date = date.previous_day()?;
            }
            None
        }
        ResetType::Monthly => {
            let (day, time) = parse_monthly(reset_at)?;
            let mut year = now.date().year();
            let mut month = now.date().month();
            for _ in 0..=1 {
                let day = day.min(month.length(year));
                let candidate = Date::from_calendar_date(year, month, day)
                    .ok()?
                    .with_time(time)
                    .assume_utc();
                if candidate <= now {
                    return Some(candidate);
                }
                if month == Month::January {
                    month = Month::December;
                    year -= 1;
                } else {
                    month = month.previous();
                }
            }
            None
        }
        ResetType::None
        | ResetType::FixedDate
        | ResetType::CustomDate
        | ResetType::RollingWindow => None,
    }
}

fn normalize_reset_schedule(
    reset_type: ResetType,
    value: Option<&str>,
) -> Result<Option<String>, AppError> {
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if reset_type == ResetType::None {
        if value.is_some() {
            return Err(invalid_allowance(
                "a reset schedule is not allowed when reset type is none",
            ));
        }
        return Ok(None);
    }
    let value = value.ok_or_else(|| invalid_allowance("reset schedule is required"))?;
    let canonical = match reset_type {
        ResetType::None => unreachable!("handled above"),
        ResetType::Daily => parse_time(value)
            .ok_or_else(|| invalid_allowance("daily reset schedule must be HH:MM"))?
            .format(format_description!("[hour]:[minute]"))
            .map_err(|_| invalid_allowance("daily reset schedule is invalid"))?,
        ResetType::Weekly => {
            let (weekday, time) = parse_weekly(value)
                .ok_or_else(|| invalid_allowance("weekly reset schedule must be DAY HH:MM"))?;
            let time = time
                .format(format_description!("[hour]:[minute]"))
                .map_err(|_| invalid_allowance("weekly reset schedule is invalid"))?;
            format!("{} {time}", weekday_label(weekday))
        }
        ResetType::Monthly => {
            let (day, time) = parse_monthly(value)
                .ok_or_else(|| invalid_allowance("monthly reset schedule must be DAY HH:MM"))?;
            let time = time
                .format(format_description!("[hour]:[minute]"))
                .map_err(|_| invalid_allowance("monthly reset schedule is invalid"))?;
            format!("{day} {time}")
        }
        ResetType::FixedDate | ResetType::CustomDate => {
            let boundary = parse_datetime_or_date(value)
                .map_err(|_| invalid_allowance("fixed/custom reset schedule must be a date"))?;
            boundary
                .format(&Rfc3339)
                .map_err(|_| invalid_allowance("reset schedule is invalid"))?
        }
        ResetType::RollingWindow => {
            let days = parse_rolling_days(value).ok_or_else(|| {
                invalid_allowance("rolling window must be a number of days such as 30d")
            })?;
            format!("{days}d")
        }
    };
    Ok(Some(canonical))
}

fn normalize_expires_at(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let parsed = OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| invalid_allowance("expiry must be an ISO 8601 timestamp"))?
        .to_offset(UtcOffset::UTC);
    Ok(Some(parsed.format(&Rfc3339).map_err(|_| {
        invalid_allowance("expiry must be an ISO 8601 timestamp")
    })?))
}

fn parse_optional_timestamp(value: Option<&str>) -> Result<Option<OffsetDateTime>, AppError> {
    value
        .map(|value| {
            OffsetDateTime::parse(value, &Rfc3339)
                .map(|timestamp| timestamp.to_offset(UtcOffset::UTC))
                .map_err(|_| invalid_stored_allowance())
        })
        .transpose()
}

fn parse_stored_timestamp(value: &str) -> Result<OffsetDateTime, AppError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map(|timestamp| timestamp.to_offset(UtcOffset::UTC))
        .map_err(|_| invalid_stored_allowance())
}

fn parse_datetime_or_date(value: &str) -> Result<OffsetDateTime, AppError> {
    if let Ok(timestamp) = OffsetDateTime::parse(value, &Rfc3339) {
        return Ok(timestamp.to_offset(UtcOffset::UTC));
    }
    let date = Date::parse(value, format_description!("[year]-[month]-[day]"))
        .map_err(|_| invalid_allowance("date is invalid"))?;
    Ok(date.with_time(Time::MIDNIGHT).assume_utc())
}

fn parse_rolling_days(value: &str) -> Option<i64> {
    let value = value.trim().to_ascii_lowercase();
    let days = value.strip_suffix('d')?.parse::<i64>().ok()?;
    (1..=3650).contains(&days).then_some(days)
}

fn parse_time(value: &str) -> Option<Time> {
    let mut parts = value.trim().split(':');
    let hour = parts.next()?.parse::<u8>().ok()?;
    let minute = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() || hour > 23 || minute > 59 {
        return None;
    }
    Time::from_hms(hour, minute, 0).ok()
}

fn parse_weekly(value: &str) -> Option<(Weekday, Time)> {
    let mut parts = value.split_whitespace();
    let weekday = parse_weekday(parts.next()?)?;
    let time = parse_time(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some((weekday, time))
}

fn parse_monthly(value: &str) -> Option<(u8, Time)> {
    let mut parts = value.split_whitespace();
    let day = parts.next()?.parse::<u8>().ok()?;
    if !(1..=31).contains(&day) {
        return None;
    }
    let time = parse_time(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some((day, time))
}

fn parse_weekday(value: &str) -> Option<Weekday> {
    match value.trim().to_ascii_uppercase().as_str() {
        "MON" => Some(Weekday::Monday),
        "TUE" => Some(Weekday::Tuesday),
        "WED" => Some(Weekday::Wednesday),
        "THU" => Some(Weekday::Thursday),
        "FRI" => Some(Weekday::Friday),
        "SAT" => Some(Weekday::Saturday),
        "SUN" => Some(Weekday::Sunday),
        _ => None,
    }
}

fn weekday_label(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Monday => "MON",
        Weekday::Tuesday => "TUE",
        Weekday::Wednesday => "WED",
        Weekday::Thursday => "THU",
        Weekday::Friday => "FRI",
        Weekday::Saturday => "SAT",
        Weekday::Sunday => "SUN",
    }
}

fn validate_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_allowance(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn validate_optional_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_allowance(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn invalid_allowance(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn ensure_allowance_live(allowance: &AllowanceRecord) -> Result<(), AppError> {
    if allowance.trashed_at.is_some() {
        return Err(invalid_allowance(
            "allowance is in Trash; restore it before changing it",
        ));
    }
    Ok(())
}

fn invalid_allowance_status() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "allowance status must be expected, stale, or unknown; verified and expired are reserved",
    )
}

fn invalid_stored_allowance() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored allowance data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;
    use time::{Date, Month, Time};

    use super::{
        allowance_capacity, balance_source, derive_allowance_status,
        effective_allowance_for_shared, is_expiring, normalize_reset_schedule,
        parse_datetime_or_date, reset_occurred_since, AllowanceBaseStatus, AllowanceCapacity,
        AllowanceScope, AllowanceStatus, AllowanceSummary, AllowanceTiming, BalanceSource,
        ResetType,
    };

    #[test]
    fn expiry_takes_presentation_precedence_over_verification_and_reset() {
        let now = datetime!(2026-12-15 12:00:00 UTC);
        let timing = AllowanceTiming {
            base_status: AllowanceBaseStatus::Verified,
            expires_at: Some(datetime!(2026-12-14 00:00:00 UTC)),
            anchor: datetime!(2026-12-01 00:00:00 UTC),
            reset_type: ResetType::Daily,
            reset_at: Some("09:00"),
        };
        assert_eq!(
            derive_allowance_status(&timing, now),
            AllowanceStatus::Expired
        );
        let expiring = is_expiring(Some(datetime!(2026-12-22 12:00:00 UTC)), now);
        assert!(expiring);
        assert!(!is_expiring(Some(now), now));
        assert!(!is_expiring(Some(now + time::Duration::days(8)), now));
        assert!(!is_expiring(None, now));
    }

    #[test]
    fn a_passed_daily_weekly_monthly_reset_makes_the_current_cycle_expected() {
        let now = datetime!(2026-12-15 12:00:00 UTC);

        let daily = AllowanceTiming {
            base_status: AllowanceBaseStatus::Stale,
            expires_at: None,
            anchor: datetime!(2026-12-15 08:00:00 UTC),
            reset_type: ResetType::Daily,
            reset_at: Some("09:00"),
        };
        assert_eq!(
            derive_allowance_status(&daily, now),
            AllowanceStatus::Expected
        );

        let no_daily_reset = AllowanceTiming {
            anchor: datetime!(2026-12-15 10:00:00 UTC),
            ..daily
        };
        assert_eq!(
            derive_allowance_status(&no_daily_reset, now),
            AllowanceStatus::Stale
        );

        let weekly = AllowanceTiming {
            base_status: AllowanceBaseStatus::Unknown,
            expires_at: None,
            anchor: datetime!(2026-12-13 00:00:00 UTC),
            reset_type: ResetType::Weekly,
            reset_at: Some("MON 09:00"),
        };
        assert_eq!(
            derive_allowance_status(&weekly, now),
            AllowanceStatus::Expected
        );

        let monthly = AllowanceTiming {
            base_status: AllowanceBaseStatus::Expected,
            expires_at: None,
            anchor: datetime!(2026-11-20 00:00:00 UTC),
            reset_type: ResetType::Monthly,
            reset_at: Some("1 00:00"),
        };
        assert_eq!(
            derive_allowance_status(&monthly, now),
            AllowanceStatus::Expected
        );

        let monthly_no_reset = AllowanceTiming {
            base_status: AllowanceBaseStatus::Stale,
            anchor: datetime!(2026-12-02 00:00:00 UTC),
            ..monthly
        };
        assert_eq!(
            derive_allowance_status(&monthly_no_reset, now),
            AllowanceStatus::Stale
        );
    }

    #[test]
    fn fixed_rolling_and_custom_resets_evaluate_on_read_without_mutation() {
        let now = datetime!(2026-12-15 12:00:00 UTC);
        assert!(reset_occurred_since(
            ResetType::FixedDate,
            Some("2026-12-10T00:00:00Z"),
            datetime!(2026-12-01 00:00:00 UTC),
            now
        ));
        assert!(!reset_occurred_since(
            ResetType::FixedDate,
            Some("2026-12-10T00:00:00Z"),
            datetime!(2026-12-11 00:00:00 UTC),
            now
        ));
        assert!(reset_occurred_since(
            ResetType::RollingWindow,
            Some("7d"),
            datetime!(2026-12-01 00:00:00 UTC),
            now
        ));
        assert!(!reset_occurred_since(
            ResetType::RollingWindow,
            Some("7d"),
            datetime!(2026-12-10 00:00:00 UTC),
            now
        ));
        assert!(reset_occurred_since(
            ResetType::CustomDate,
            Some("2026-12-15"),
            datetime!(2026-12-01 00:00:00 UTC),
            now
        ));
        assert!(!reset_occurred_since(
            ResetType::None,
            None,
            datetime!(2026-01-01 00:00:00 UTC),
            now
        ));
    }

    #[test]
    fn monthly_resets_clamp_to_the_last_day_of_short_months() {
        let now = datetime!(2026-02-15 12:00:00 UTC);
        assert!(!reset_occurred_since(
            ResetType::Monthly,
            Some("31 00:00"),
            datetime!(2026-02-01 00:00:00 UTC),
            now
        ));
        assert!(reset_occurred_since(
            ResetType::Monthly,
            Some("31 00:00"),
            datetime!(2026-01-15 00:00:00 UTC),
            now
        ));
        let date = Date::from_calendar_date(2026, Month::February, 28).expect("date");
        assert_eq!(date.with_time(Time::MIDNIGHT).assume_utc().day(), 28);
    }

    #[test]
    fn unknown_and_zero_capacity_remain_distinct() {
        let unknown = AllowanceSummary {
            id: "unknown".to_owned(),
            resource_id: "resource".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            overrides_allowance_name: None,
            name: "Unknown".to_owned(),
            scope: AllowanceScope::ResourceShared,
            initial_amount: None,
            consumed_amount: None,
            remaining_amount: None,
            unit: "credits".to_owned(),
            reset_type: ResetType::None,
            reset_at: None,
            expires_at: None,
            status: AllowanceStatus::Expected,
            base_status: AllowanceBaseStatus::Expected,
            last_verified_at: None,
            verification_source: None,
            balance_source: BalanceSource::Declared,
            aggregation_group: None,
            aggregation_basis: None,
            expiring: false,
            notes: String::new(),
            created_at: "2026-12-01T00:00:00Z".to_owned(),
            updated_at: "2026-12-01T00:00:00Z".to_owned(),
        };
        assert_eq!(unknown.capacity(), AllowanceCapacity::Unknown);
        assert_eq!(unknown.balance_source, BalanceSource::Declared);

        let zero = AllowanceSummary {
            remaining_amount: Some("0".to_owned()),
            ..unknown.clone()
        };
        assert_eq!(zero.capacity(), AllowanceCapacity::Expected);
        assert_ne!(zero.remaining_amount, None);
    }

    #[test]
    fn reset_schedules_are_canonical_and_invalid_shapes_are_rejected() {
        let fixed =
            normalize_reset_schedule(ResetType::FixedDate, Some("2026-12-31")).expect("fixed");
        assert_eq!(fixed.as_deref(), Some("2026-12-31T00:00:00Z"));
        assert_eq!(
            normalize_reset_schedule(ResetType::Daily, Some("9:05")).expect("daily"),
            Some("09:05".to_owned())
        );
        assert_eq!(
            normalize_reset_schedule(ResetType::Weekly, Some("mon 09:00")).expect("weekly"),
            Some("MON 09:00".to_owned())
        );
        assert_eq!(
            normalize_reset_schedule(ResetType::Monthly, Some("1 09:00")).expect("monthly"),
            Some("1 09:00".to_owned())
        );
        assert_eq!(
            normalize_reset_schedule(ResetType::RollingWindow, Some("030D")).expect("rolling"),
            Some("30d".to_owned())
        );
        assert_eq!(
            normalize_reset_schedule(ResetType::None, None).expect("none"),
            None
        );
        for (reset_type, value) in [
            (ResetType::None, Some("09:00")),
            (ResetType::Daily, None),
            (ResetType::Daily, Some("24:00")),
            (ResetType::Weekly, Some("MONDAY 09:00")),
            (ResetType::Monthly, Some("32 09:00")),
            (ResetType::RollingWindow, Some("0d")),
            (ResetType::FixedDate, Some("not-a-date")),
        ] {
            assert!(
                normalize_reset_schedule(reset_type, value).is_err(),
                "{reset_type:?} {value:?} was accepted"
            );
        }
        assert!(parse_datetime_or_date("2024-02-29").is_ok());
    }

    #[test]
    fn an_override_replaces_the_shared_allowance_and_is_never_added() {
        let shared = summary("shared", AllowanceScope::ResourceShared, None);
        let mut override_allowance = summary("override", AllowanceScope::AccountSpecific, None);
        override_allowance.overrides_allowance_id = Some(shared.id.clone());
        let account_specific = vec![override_allowance.clone()];

        let effective = effective_allowance_for_shared(&shared, &account_specific);
        assert_eq!(effective.id, override_allowance.id);
        assert_eq!(account_specific.len(), 1);

        let removed_override: Vec<AllowanceSummary> = Vec::new();
        assert_eq!(
            effective_allowance_for_shared(&shared, &removed_override).id,
            shared.id
        );
    }

    fn summary(id: &str, scope: AllowanceScope, remaining: Option<&str>) -> AllowanceSummary {
        AllowanceSummary {
            id: id.to_owned(),
            resource_id: "resource".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            overrides_allowance_name: None,
            name: id.to_owned(),
            scope,
            initial_amount: None,
            consumed_amount: None,
            remaining_amount: remaining.map(str::to_owned),
            unit: "credits".to_owned(),
            reset_type: ResetType::None,
            reset_at: None,
            expires_at: None,
            status: AllowanceStatus::Expected,
            base_status: AllowanceBaseStatus::Expected,
            last_verified_at: None,
            verification_source: None,
            balance_source: BalanceSource::Declared,
            aggregation_group: None,
            aggregation_basis: None,
            expiring: false,
            notes: String::new(),
            created_at: "2026-12-01T00:00:00Z".to_owned(),
            updated_at: "2026-12-01T00:00:00Z".to_owned(),
        }
    }

    #[test]
    fn capacity_requires_a_known_remaining_amount_for_verified_or_expected() {
        assert_eq!(
            allowance_capacity(AllowanceStatus::Expired, true),
            AllowanceCapacity::Expired
        );
        assert_eq!(
            allowance_capacity(AllowanceStatus::Stale, true),
            AllowanceCapacity::Stale
        );
        assert_eq!(
            allowance_capacity(AllowanceStatus::Unknown, true),
            AllowanceCapacity::Unknown
        );
        assert_eq!(
            allowance_capacity(AllowanceStatus::Verified, false),
            AllowanceCapacity::Unknown
        );
        assert_eq!(
            allowance_capacity(AllowanceStatus::Expected, false),
            AllowanceCapacity::Unknown
        );
        assert_eq!(
            allowance_capacity(AllowanceStatus::Verified, true),
            AllowanceCapacity::Verified
        );
        assert_eq!(
            allowance_capacity(AllowanceStatus::Expected, true),
            AllowanceCapacity::Expected
        );
    }

    #[test]
    fn balance_provenance_never_upgrades_a_manual_value_to_verified() {
        assert_eq!(
            balance_source(AllowanceStatus::Verified, true),
            BalanceSource::Verified
        );
        assert_eq!(
            balance_source(AllowanceStatus::Verified, false),
            BalanceSource::Verified
        );
        assert_eq!(
            balance_source(AllowanceStatus::Expected, true),
            BalanceSource::Manual
        );
        assert_eq!(
            balance_source(AllowanceStatus::Expected, false),
            BalanceSource::Declared
        );
        assert_eq!(
            balance_source(AllowanceStatus::Stale, false),
            BalanceSource::Stale
        );
        assert_eq!(
            balance_source(AllowanceStatus::Unknown, false),
            BalanceSource::Unknown
        );
        assert_eq!(
            balance_source(AllowanceStatus::Expired, true),
            BalanceSource::Expired
        );
    }
}
