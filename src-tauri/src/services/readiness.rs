use crate::services::allowances::AllowanceCapacity;
use crate::services::resource_accounts::AccountStatus;
use crate::services::resources::{OwnershipStatus, ReadinessState};

/// Availability of declared access routes. P4-M1/P4-M2 had no resource launch
/// actions and could not evaluate this input; P4-M10 evaluates the stored typed
/// actions, so no unevaluated variant remains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessRouteState {
    None,
    Disabled,
    Enabled,
}

impl AccessRouteState {
    /// Maps stored launch-action counts to the declared route state. An enabled
    /// action is a declared route; actions that all exist but are disabled are a
    /// blocked route, and a resource with no action has no declared route yet.
    pub fn from_action_counts(action_count: u32, enabled_count: u32) -> Self {
        if enabled_count > 0 {
            Self::Enabled
        } else if action_count > 0 {
            Self::Disabled
        } else {
            Self::None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountReadiness {
    pub status: AccountStatus,
    pub capacities: Vec<AllowanceCapacity>,
}

impl AccountReadiness {
    pub fn new(status: AccountStatus, capacities: Vec<AllowanceCapacity>) -> Self {
        Self { status, capacities }
    }

    fn has_known_capacity(&self) -> bool {
        self.capacities.iter().any(|capacity| {
            matches!(
                capacity,
                AllowanceCapacity::Verified | AllowanceCapacity::Expected
            )
        })
    }

    fn has_unknown_capacity(&self) -> bool {
        self.capacities.iter().any(|capacity| {
            matches!(
                capacity,
                AllowanceCapacity::Unknown | AllowanceCapacity::Stale
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessInput<'a> {
    pub ownership: OwnershipStatus,
    pub access_routes: AccessRouteState,
    /// True when this resource requires a capacity-bearing allowance. A resource
    /// with no allowance requirement is ready once an enabled route exists.
    pub allowance_required: bool,
    pub shared_capacity: AllowanceCapacity,
    pub accounts: &'a [AccountReadiness],
}

/// Pure readiness derivation. It never stores a result and never upgrades
/// Unknown or Stale data to Available.
pub fn derive_readiness(input: &ReadinessInput<'_>) -> ReadinessState {
    match input.ownership {
        OwnershipStatus::Potential | OwnershipStatus::Archived => ReadinessState::Unavailable,
        OwnershipStatus::Owned => match input.access_routes {
            AccessRouteState::None => ReadinessState::Unknown,
            AccessRouteState::Disabled => ReadinessState::Unavailable,
            AccessRouteState::Enabled => {
                if !input.allowance_required {
                    return ReadinessState::Available;
                }
                let shared_known = matches!(
                    input.shared_capacity,
                    AllowanceCapacity::Verified | AllowanceCapacity::Expected
                );
                let active_known = input.accounts.iter().any(|account| {
                    account.status.can_establish_readiness() && account.has_known_capacity()
                });
                if shared_known || active_known {
                    return ReadinessState::Available;
                }
                let shared_unknown = matches!(
                    input.shared_capacity,
                    AllowanceCapacity::Unknown | AllowanceCapacity::Stale
                );
                let active_unknown = input.accounts.iter().any(|account| {
                    account.status.can_establish_readiness() && account.has_unknown_capacity()
                });
                if shared_unknown || active_unknown {
                    ReadinessState::Unknown
                } else {
                    ReadinessState::Unavailable
                }
            }
        },
    }
}

/// Combines multiple allowances into one resource-level capacity. Any known
/// Verified/Expected capacity wins; Unknown/Stale data prevents a definitive
/// Unavailable conclusion; Missing is the only truly absent state.
pub fn combined_capacity(capacities: &[AllowanceCapacity]) -> AllowanceCapacity {
    if capacities.contains(&AllowanceCapacity::Verified) {
        return AllowanceCapacity::Verified;
    }
    if capacities.contains(&AllowanceCapacity::Expected) {
        return AllowanceCapacity::Expected;
    }
    if capacities.contains(&AllowanceCapacity::Unknown) {
        return AllowanceCapacity::Unknown;
    }
    if capacities.contains(&AllowanceCapacity::Stale) {
        return AllowanceCapacity::Stale;
    }
    if capacities.contains(&AllowanceCapacity::Expired) {
        return AllowanceCapacity::Expired;
    }
    AllowanceCapacity::Missing
}

#[cfg(test)]
mod tests {
    use super::{derive_readiness, AccessRouteState, AccountReadiness, ReadinessInput};
    use crate::services::allowances::AllowanceCapacity;
    use crate::services::resource_accounts::AccountStatus;
    use crate::services::resources::{OwnershipStatus, ReadinessState};

    fn input<'a>(
        ownership: OwnershipStatus,
        access_routes: AccessRouteState,
        allowance_required: bool,
        shared_capacity: AllowanceCapacity,
        accounts: &'a [AccountReadiness],
    ) -> ReadinessInput<'a> {
        ReadinessInput {
            ownership,
            access_routes,
            allowance_required,
            shared_capacity,
            accounts,
        }
    }

    #[test]
    fn potential_and_archived_ownership_are_never_available() {
        let accounts = [AccountReadiness::new(
            AccountStatus::Active,
            vec![AllowanceCapacity::Verified],
        )];
        for ownership in [OwnershipStatus::Potential, OwnershipStatus::Archived] {
            for routes in [
                AccessRouteState::None,
                AccessRouteState::Disabled,
                AccessRouteState::Enabled,
            ] {
                assert_eq!(
                    derive_readiness(&input(
                        ownership,
                        routes,
                        false,
                        AllowanceCapacity::Verified,
                        &accounts
                    )),
                    ReadinessState::Unavailable
                );
            }
        }
    }

    #[test]
    fn owned_without_a_declared_route_is_unknown() {
        assert_eq!(
            derive_readiness(&input(
                OwnershipStatus::Owned,
                AccessRouteState::None,
                false,
                AllowanceCapacity::Missing,
                &[]
            )),
            ReadinessState::Unknown
        );
        assert_eq!(
            derive_readiness(&input(
                OwnershipStatus::Owned,
                AccessRouteState::Disabled,
                false,
                AllowanceCapacity::Missing,
                &[]
            )),
            ReadinessState::Unavailable
        );
    }

    #[test]
    fn an_enabled_route_without_an_allowance_requirement_is_available() {
        assert_eq!(
            derive_readiness(&input(
                OwnershipStatus::Owned,
                AccessRouteState::Enabled,
                false,
                AllowanceCapacity::Missing,
                &[]
            )),
            ReadinessState::Available
        );
    }

    #[test]
    fn shared_verified_or_expected_capacity_is_available() {
        for capacity in [AllowanceCapacity::Verified, AllowanceCapacity::Expected] {
            assert_eq!(
                derive_readiness(&input(
                    OwnershipStatus::Owned,
                    AccessRouteState::Enabled,
                    true,
                    capacity,
                    &[]
                )),
                ReadinessState::Available
            );
        }
    }

    #[test]
    fn shared_unknown_stale_or_expired_is_never_available() {
        for (capacity, expected) in [
            (AllowanceCapacity::Unknown, ReadinessState::Unknown),
            (AllowanceCapacity::Stale, ReadinessState::Unknown),
            (AllowanceCapacity::Expired, ReadinessState::Unavailable),
            (AllowanceCapacity::Missing, ReadinessState::Unavailable),
        ] {
            assert_eq!(
                derive_readiness(&input(
                    OwnershipStatus::Owned,
                    AccessRouteState::Enabled,
                    true,
                    capacity,
                    &[]
                )),
                expected
            );
        }
    }

    #[test]
    fn only_active_accounts_can_establish_an_account_route() {
        let cases = [
            (AccountStatus::Active, ReadinessState::Available),
            (AccountStatus::Idle, ReadinessState::Unavailable),
            (AccountStatus::Unassigned, ReadinessState::Unavailable),
            (AccountStatus::Archived, ReadinessState::Unavailable),
        ];
        for (status, expected) in cases {
            let accounts = [AccountReadiness::new(
                status,
                vec![AllowanceCapacity::Expected],
            )];
            assert_eq!(
                derive_readiness(&input(
                    OwnershipStatus::Owned,
                    AccessRouteState::Enabled,
                    true,
                    AllowanceCapacity::Missing,
                    &accounts
                )),
                expected,
                "{status:?}"
            );
        }
    }

    #[test]
    fn unknown_or_stale_active_account_data_surfaces_unknown() {
        for capacity in [AllowanceCapacity::Unknown, AllowanceCapacity::Stale] {
            let accounts = [AccountReadiness::new(AccountStatus::Active, vec![capacity])];
            assert_eq!(
                derive_readiness(&input(
                    OwnershipStatus::Owned,
                    AccessRouteState::Enabled,
                    true,
                    AllowanceCapacity::Missing,
                    &accounts
                )),
                ReadinessState::Unknown
            );
        }
    }

    #[test]
    fn an_active_account_restores_availability_when_the_shared_allowance_is_expired() {
        let accounts = [AccountReadiness::new(
            AccountStatus::Active,
            vec![AllowanceCapacity::Expected],
        )];
        assert_eq!(
            derive_readiness(&input(
                OwnershipStatus::Owned,
                AccessRouteState::Enabled,
                true,
                AllowanceCapacity::Expired,
                &accounts
            )),
            ReadinessState::Available
        );
    }

    #[test]
    fn an_override_is_evaluated_as_the_account_effective_capacity_only() {
        // The override is expired, so that account contributes nothing. Another
        // Active account still has Expected capacity.
        let accounts = [
            AccountReadiness::new(AccountStatus::Active, vec![AllowanceCapacity::Expired]),
            AccountReadiness::new(AccountStatus::Active, vec![AllowanceCapacity::Expected]),
        ];
        assert_eq!(
            derive_readiness(&input(
                OwnershipStatus::Owned,
                AccessRouteState::Enabled,
                true,
                AllowanceCapacity::Expired,
                &accounts
            )),
            ReadinessState::Available
        );
        let blocked = [AccountReadiness::new(
            AccountStatus::Active,
            vec![AllowanceCapacity::Expired],
        )];
        assert_eq!(
            derive_readiness(&input(
                OwnershipStatus::Owned,
                AccessRouteState::Enabled,
                true,
                AllowanceCapacity::Expired,
                &blocked
            )),
            ReadinessState::Unavailable
        );
    }

    #[test]
    fn action_counts_map_to_distinct_route_states() {
        assert_eq!(
            AccessRouteState::from_action_counts(0, 0),
            AccessRouteState::None
        );
        assert_eq!(
            AccessRouteState::from_action_counts(2, 0),
            AccessRouteState::Disabled
        );
        assert_eq!(
            AccessRouteState::from_action_counts(2, 1),
            AccessRouteState::Enabled
        );
        assert_eq!(
            AccessRouteState::from_action_counts(1, 1),
            AccessRouteState::Enabled
        );
    }

    #[test]
    fn combined_capacity_prefers_known_over_unknown_stale_and_expired() {
        assert_eq!(
            combine_for_tests(&[AllowanceCapacity::Expired, AllowanceCapacity::Expected]),
            AllowanceCapacity::Expected
        );
        assert_eq!(
            combine_for_tests(&[AllowanceCapacity::Expired, AllowanceCapacity::Unknown]),
            AllowanceCapacity::Unknown
        );
        assert_eq!(
            combine_for_tests(&[AllowanceCapacity::Expired, AllowanceCapacity::Stale]),
            AllowanceCapacity::Stale
        );
        assert_eq!(
            combine_for_tests(&[AllowanceCapacity::Expired]),
            AllowanceCapacity::Expired
        );
        assert_eq!(combine_for_tests(&[]), AllowanceCapacity::Missing);
    }

    fn combine_for_tests(capacities: &[AllowanceCapacity]) -> AllowanceCapacity {
        super::combined_capacity(capacities)
    }
}
