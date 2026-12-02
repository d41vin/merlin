use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::services::allowances::{
    AggregationBasis, AllowanceScope, AllowanceStatus, AllowanceSummary,
};
use crate::services::amount::FixedAmount;

/// Display-only aggregation. A completed aggregate never persists a merged
/// balance and every source allowance remains authoritative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowanceAggregate {
    pub group: String,
    pub unit: String,
    pub scope: AllowanceScope,
    pub account_id: Option<String>,
    pub account_label: Option<String>,
    pub basis: AggregationBasis,
    pub complete: bool,
    pub total_remaining: Option<String>,
    pub included: Vec<AllowanceAggregateMember>,
    pub excluded: Vec<AllowanceAggregateExclusion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowanceAggregateMember {
    pub allowance_id: String,
    pub name: String,
    pub remaining_amount: Option<String>,
    pub status: AllowanceStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowanceAggregateExclusion {
    pub allowance_id: String,
    pub name: String,
    pub reason: AggregateExclusionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregateExclusionReason {
    DifferentResource,
    DifferentUnit,
    DifferentScope,
    DifferentAccount,
    DifferentBasis,
    Unknown,
    Stale,
    Expired,
    MissingAmount,
    AmountOverflow,
}

impl AggregateExclusionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DifferentResource => "different_resource",
            Self::DifferentUnit => "different_unit",
            Self::DifferentScope => "different_scope",
            Self::DifferentAccount => "different_account",
            Self::DifferentBasis => "different_basis",
            Self::Unknown => "unknown",
            Self::Stale => "stale",
            Self::Expired => "expired",
            Self::MissingAmount => "missing_amount",
            Self::AmountOverflow => "amount_overflow",
        }
    }
}

/// Groups allowances by their declared aggregation group. A group is aggregated
/// only when every member shares the same resource, unit, scope/account, and
/// basis, and every member has a known non-expired balance. Any exclusion makes
/// the display incomplete and suppresses a definitive total.
pub fn build_aggregates(
    resource_id: &str,
    allowances: &[AllowanceSummary],
    account_labels: &HashMap<String, String>,
) -> Vec<AllowanceAggregate> {
    let mut groups: BTreeMap<&str, Vec<&AllowanceSummary>> = BTreeMap::new();
    for allowance in allowances {
        if let Some(group) = allowance.aggregation_group.as_deref() {
            groups.entry(group).or_default().push(allowance);
        }
    }

    let mut aggregates = Vec::new();
    for (group, members) in groups {
        if members.len() < 2 {
            continue;
        }
        let reference = members[0];
        let Some(reference_basis) = reference.aggregation_basis else {
            continue;
        };
        let mut included = Vec::new();
        let mut excluded = Vec::new();
        let mut total: Option<FixedAmount> = Some(FixedAmount::parse("0").expect("zero amount"));
        for allowance in &members {
            if let Some(reason) = exclusion_reason(resource_id, reference, allowance) {
                excluded.push(AllowanceAggregateExclusion {
                    allowance_id: allowance.id.clone(),
                    name: allowance.name.clone(),
                    reason,
                });
                continue;
            }
            let remaining = allowance
                .remaining_amount
                .as_deref()
                .and_then(|value| FixedAmount::parse(value).ok());
            let Some(remaining) = remaining else {
                excluded.push(AllowanceAggregateExclusion {
                    allowance_id: allowance.id.clone(),
                    name: allowance.name.clone(),
                    reason: AggregateExclusionReason::MissingAmount,
                });
                continue;
            };
            let Some(current) = total else {
                excluded.push(AllowanceAggregateExclusion {
                    allowance_id: allowance.id.clone(),
                    name: allowance.name.clone(),
                    reason: AggregateExclusionReason::AmountOverflow,
                });
                continue;
            };
            match current.checked_add(remaining) {
                Some(sum) => {
                    total = Some(sum);
                    included.push(AllowanceAggregateMember {
                        allowance_id: allowance.id.clone(),
                        name: allowance.name.clone(),
                        remaining_amount: allowance.remaining_amount.clone(),
                        status: allowance.status,
                    });
                }
                None => {
                    total = None;
                    excluded.push(AllowanceAggregateExclusion {
                        allowance_id: allowance.id.clone(),
                        name: allowance.name.clone(),
                        reason: AggregateExclusionReason::AmountOverflow,
                    });
                }
            }
        }
        let complete = excluded.is_empty() && included.len() >= 2;
        aggregates.push(AllowanceAggregate {
            group: group.to_owned(),
            unit: reference.unit.clone(),
            scope: reference.scope,
            account_id: reference.account_id.clone(),
            account_label: reference
                .account_id
                .as_deref()
                .and_then(|account_id| account_labels.get(account_id).cloned()),
            basis: reference_basis,
            complete,
            total_remaining: if complete {
                total.map(FixedAmount::canonical_text)
            } else {
                None
            },
            included,
            excluded,
        });
    }
    aggregates
}

fn exclusion_reason(
    resource_id: &str,
    reference: &AllowanceSummary,
    allowance: &AllowanceSummary,
) -> Option<AggregateExclusionReason> {
    if allowance.resource_id != resource_id || allowance.resource_id != reference.resource_id {
        return Some(AggregateExclusionReason::DifferentResource);
    }
    if allowance.aggregation_basis != reference.aggregation_basis {
        return Some(AggregateExclusionReason::DifferentBasis);
    }
    if allowance.unit != reference.unit {
        return Some(AggregateExclusionReason::DifferentUnit);
    }
    if allowance.scope != reference.scope {
        return Some(AggregateExclusionReason::DifferentScope);
    }
    if allowance.account_id != reference.account_id {
        return Some(AggregateExclusionReason::DifferentAccount);
    }
    match allowance.status {
        AllowanceStatus::Unknown => Some(AggregateExclusionReason::Unknown),
        AllowanceStatus::Stale => Some(AggregateExclusionReason::Stale),
        AllowanceStatus::Expired => Some(AggregateExclusionReason::Expired),
        AllowanceStatus::Verified | AllowanceStatus::Expected => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{build_aggregates, AggregateExclusionReason};
    use crate::services::allowances::{
        AggregationBasis, AllowanceBaseStatus, AllowanceScope, AllowanceStatus, AllowanceSummary,
        BalanceSource, ResetType,
    };

    fn allowance(id: &str, remaining: &str) -> AllowanceSummary {
        AllowanceSummary {
            id: id.to_owned(),
            resource_id: "resource".to_owned(),
            account_id: None,
            overrides_allowance_id: None,
            overrides_allowance_name: None,
            name: id.to_owned(),
            scope: AllowanceScope::ResourceShared,
            initial_amount: Some("100".to_owned()),
            consumed_amount: None,
            remaining_amount: Some(remaining.to_owned()),
            unit: "credits".to_owned(),
            reset_type: ResetType::None,
            reset_at: None,
            expires_at: None,
            status: AllowanceStatus::Expected,
            base_status: AllowanceBaseStatus::Expected,
            last_verified_at: None,
            verification_source: None,
            balance_source: BalanceSource::Declared,
            aggregation_group: Some("pool".to_owned()),
            aggregation_basis: Some(AggregationBasis::ProviderConfirmed),
            expiring: false,
            notes: String::new(),
            created_at: "2026-12-01T00:00:00Z".to_owned(),
            updated_at: "2026-12-01T00:00:00Z".to_owned(),
        }
    }

    fn aggregate_for(members: &[AllowanceSummary]) -> Vec<super::AllowanceAggregate> {
        build_aggregates("resource", members, &HashMap::new())
    }

    #[test]
    fn additive_same_scope_unit_and_basis_members_are_totaled_with_provenance() {
        let aggregates = aggregate_for(&[allowance("a", "10"), allowance("b", "5.5")]);
        assert_eq!(aggregates.len(), 1);
        let aggregate = &aggregates[0];
        assert!(aggregate.complete);
        assert_eq!(aggregate.group, "pool");
        assert_eq!(aggregate.unit, "credits");
        assert_eq!(aggregate.scope, AllowanceScope::ResourceShared);
        assert_eq!(aggregate.basis, AggregationBasis::ProviderConfirmed);
        assert_eq!(aggregate.total_remaining.as_deref(), Some("15.5"));
        assert_eq!(aggregate.included.len(), 2);
        assert!(aggregate.excluded.is_empty());

        let mut manually_declared = allowance("c", "1");
        manually_declared.aggregation_basis = Some(AggregationBasis::ManuallyDeclared);
        let aggregate = &build_aggregates(
            "resource",
            &[manually_declared.clone(), {
                let mut other = manually_declared.clone();
                other.id = "d".to_owned();
                other.name = "d".to_owned();
                other
            }],
            &HashMap::new(),
        )[0];
        assert_eq!(aggregate.basis, AggregationBasis::ManuallyDeclared);
        assert!(aggregate.complete);
    }

    #[test]
    fn zero_is_a_real_aggregate_value_and_not_an_unknown() {
        let aggregate = &aggregate_for(&[allowance("a", "0"), allowance("b", "0")])[0];
        assert!(aggregate.complete);
        assert_eq!(aggregate.total_remaining.as_deref(), Some("0"));
    }

    #[test]
    fn an_override_is_never_aggregated_with_the_shared_allowance_it_replaces() {
        let shared = allowance("shared", "90");
        let mut override_allowance = allowance("override", "30");
        override_allowance.scope = AllowanceScope::AccountSpecific;
        override_allowance.account_id = Some("account".to_owned());
        override_allowance.overrides_allowance_id = Some(shared.id.clone());
        let aggregate = &aggregate_for(&[shared, override_allowance])[0];
        assert!(!aggregate.complete);
        assert_eq!(aggregate.total_remaining, None);
        assert_eq!(aggregate.included.len(), 1);
        assert_eq!(aggregate.excluded.len(), 1);
        assert_eq!(
            aggregate.excluded[0].reason,
            AggregateExclusionReason::DifferentScope
        );
        assert!(aggregate
            .included
            .iter()
            .all(|member| member.allowance_id != "override"));
    }

    #[test]
    fn different_units_scope_account_and_basis_are_ineligible() {
        let mutators: [fn(&mut AllowanceSummary); 3] = [
            |other| other.unit = "requests".to_owned(),
            |other| {
                other.scope = AllowanceScope::AccountSpecific;
                other.account_id = Some("account".to_owned());
            },
            |other| {
                other.aggregation_basis = Some(AggregationBasis::ManuallyDeclared);
            },
        ];
        for mutate in mutators {
            let second = {
                let mut value = allowance("b", "5");
                mutate(&mut value);
                value
            };
            let aggregate = &aggregate_for(&[allowance("a", "10"), second])[0];
            assert!(!aggregate.complete);
            assert_eq!(aggregate.total_remaining, None);
            assert_eq!(aggregate.excluded.len(), 1);
        }

        let mut first = allowance("a", "10");
        first.account_id = Some("first-account".to_owned());
        first.scope = AllowanceScope::AccountSpecific;
        let mut second = allowance("b", "5");
        second.account_id = Some("second-account".to_owned());
        second.scope = AllowanceScope::AccountSpecific;
        let aggregate = &aggregate_for(&[first, second])[0];
        assert!(!aggregate.complete);
        assert_eq!(
            aggregate.excluded[0].reason,
            AggregateExclusionReason::DifferentAccount
        );
    }

    #[test]
    fn unknown_stale_expired_missing_and_cross_resource_members_are_excluded() {
        for (status, reason) in [
            (AllowanceStatus::Unknown, AggregateExclusionReason::Unknown),
            (AllowanceStatus::Stale, AggregateExclusionReason::Stale),
            (AllowanceStatus::Expired, AggregateExclusionReason::Expired),
        ] {
            let member = {
                let mut value = allowance("b", "5");
                value.status = status;
                value
            };
            let aggregate = &aggregate_for(&[allowance("a", "10"), member])[0];
            assert!(!aggregate.complete, "{status:?}");
            assert_eq!(aggregate.total_remaining, None, "{status:?}");
            assert_eq!(aggregate.excluded[0].reason, reason, "{status:?}");
        }

        let missing = {
            let mut value = allowance("b", "5");
            value.remaining_amount = None;
            value
        };
        let aggregate = &aggregate_for(&[allowance("a", "10"), missing])[0];
        assert!(!aggregate.complete);
        assert_eq!(
            aggregate.excluded[0].reason,
            AggregateExclusionReason::MissingAmount
        );

        let foreign = {
            let mut value = allowance("foreign", "5");
            value.resource_id = "other-resource".to_owned();
            value
        };
        let aggregate = &aggregate_for(&[allowance("a", "10"), foreign])[0];
        assert!(!aggregate.complete);
        assert_eq!(
            aggregate.excluded[0].reason,
            AggregateExclusionReason::DifferentResource
        );
    }

    #[test]
    fn a_single_member_group_is_not_displayed_as_an_aggregate() {
        assert!(aggregate_for(&[allowance("a", "10")]).is_empty());
        let mut ungrouped = allowance("b", "10");
        ungrouped.aggregation_group = None;
        ungrouped.aggregation_basis = None;
        assert!(aggregate_for(&[allowance("a", "10"), ungrouped]).is_empty());
    }

    #[test]
    fn account_labels_are_exposed_for_account_scoped_aggregates() {
        let mut first = allowance("a", "10");
        first.scope = AllowanceScope::AccountSpecific;
        first.account_id = Some("account".to_owned());
        let mut second = allowance("b", "5");
        second.scope = AllowanceScope::AccountSpecific;
        second.account_id = Some("account".to_owned());
        let labels = HashMap::from([("account".to_owned(), "Primary".to_owned())]);
        let aggregates = build_aggregates("resource", &[first, second], &labels);
        assert_eq!(aggregates[0].account_label.as_deref(), Some("Primary"));
        assert!(aggregates[0].complete);
    }
}
