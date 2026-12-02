use std::path::Path;

use merlin::commands::resources::{
    create_resource, create_resource_account, create_resource_allowance, get_resource,
    list_resources, set_resource_allowance_status, update_resource_allowance,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::allowances::{
    allowance_capacity, effective_allowance_for_shared, AllowanceBaseStatus, AllowanceCapacity,
    AllowanceCreateInput, AllowanceScope, AllowanceStatus, AllowanceStatusFilter,
    AllowanceUpdateInput,
};
use merlin::services::resource_accounts::ResourceAccountCreateInput;
use merlin::services::resources::{ResourceCreateInput, ResourceListFilters, ResourceSummary};
use rusqlite::{params, Connection};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

fn open_database(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open database")
}

fn resource(database: &AppDatabase, name: &str) -> ResourceSummary {
    create_resource(
        database,
        &ResourceCreateInput {
            name: name.to_owned(),
            description: String::new(),
            category: "llm_api".to_owned(),
            ownership: "owned".to_owned(),
            product_info: String::new(),
            source_url: None,
        },
    )
    .expect("create resource")
    .resource
}

fn account(database: &AppDatabase, resource_id: &str, label: &str) -> String {
    create_resource_account(
        database,
        resource_id,
        &ResourceAccountCreateInput {
            label: label.to_owned(),
            email: None,
            notes: String::new(),
            status: "active".to_owned(),
        },
    )
    .expect("create account")
    .id
}

fn allowance_input(name: &str) -> AllowanceCreateInput {
    AllowanceCreateInput {
        name: name.to_owned(),
        scope: "resource_shared".to_owned(),
        account_id: None,
        overrides_allowance_id: None,
        initial_amount: Some("100".to_owned()),
        consumed_amount: Some("10".to_owned()),
        remaining_amount: Some("90".to_owned()),
        unit: "credits".to_owned(),
        reset_type: "none".to_owned(),
        reset_at: None,
        expires_at: None,
        status: "expected".to_owned(),
        aggregation_group: None,
        aggregation_basis: None,
        notes: String::new(),
    }
}

fn account_allowance(name: &str, account_id: &str) -> AllowanceCreateInput {
    AllowanceCreateInput {
        name: name.to_owned(),
        scope: "account_specific".to_owned(),
        account_id: Some(account_id.to_owned()),
        ..allowance_input(name)
    }
}

fn allowance_update(
    allowance: &merlin::services::allowances::AllowanceSummary,
) -> AllowanceUpdateInput {
    AllowanceUpdateInput {
        name: allowance.name.clone(),
        scope: allowance.scope.as_str().to_owned(),
        account_id: allowance.account_id.clone(),
        overrides_allowance_id: allowance.overrides_allowance_id.clone(),
        initial_amount: allowance.initial_amount.clone(),
        consumed_amount: allowance.consumed_amount.clone(),
        remaining_amount: allowance.remaining_amount.clone(),
        unit: allowance.unit.clone(),
        reset_type: allowance.reset_type.as_str().to_owned(),
        reset_at: allowance.reset_at.clone(),
        expires_at: allowance.expires_at.clone(),
        aggregation_group: allowance.aggregation_group.clone(),
        aggregation_basis: allowance
            .aggregation_basis
            .map(|basis| basis.as_str().to_owned()),
        notes: allowance.notes.clone(),
    }
}

#[test]
fn v19_enforces_scope_override_account_and_amount_invariants() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let first = resource(&database, "First");
    let second = resource(&database, "Second");
    let first_account = account(&database, &first.id, "First account");
    let second_account = account(&database, &second.id, "Second account");

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");

    let insert = |id: &str,
                  resource_id: &str,
                  account_id: Option<&str>,
                  overrides: Option<&str>,
                  scope: &str,
                  remaining: &str| {
        connection.execute(
            "INSERT INTO allowances (\
                id, resource_id, account_id, overrides_allowance_id, name, scope, initial_amount, \
                consumed_amount, remaining_amount, unit, reset_type, reset_at, expires_at, \
                allowance_status, last_verified_at, aggregation_group, aggregation_basis, notes, \
                created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, 'Fixture', ?5, '100', '0', ?6, 'credits', 'none', \
                NULL, NULL, 'expected', NULL, NULL, NULL, '', \
                '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
            params![id, resource_id, account_id, overrides, scope, remaining],
        )
    };

    assert!(
        insert(
            "11111111-1111-4111-8111-111111111111",
            &first.id,
            Some(&first_account),
            None,
            "resource_shared",
            "1",
        )
        .is_err(),
        "a shared allowance cannot have an account"
    );
    assert!(
        insert(
            "22222222-2222-4222-8222-222222222222",
            &first.id,
            None,
            None,
            "account_specific",
            "1",
        )
        .is_err(),
        "an account-specific allowance requires an account"
    );
    assert!(
        insert(
            "33333333-3333-4333-8333-333333333333",
            &first.id,
            Some(&first_account),
            Some("44444444-4444-4444-8444-444444444444"),
            "resource_shared",
            "1",
        )
        .is_err(),
        "a shared allowance cannot override another allowance"
    );
    assert!(
        insert(
            "44444444-4444-4444-8444-444444444444",
            &first.id,
            None,
            None,
            "resource_shared",
            "1e3",
        )
        .is_err(),
        "malformed amounts are rejected by the schema"
    );

    insert(
        "55555555-5555-4555-8555-555555555555",
        &first.id,
        None,
        None,
        "resource_shared",
        "1",
    )
    .expect("valid shared allowance");
    insert(
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        &second.id,
        None,
        None,
        "resource_shared",
        "1",
    )
    .expect("valid second-resource shared allowance");
    assert!(
        insert(
            "66666666-6666-4666-8666-666666666666",
            &first.id,
            Some(&second_account),
            None,
            "account_specific",
            "1",
        )
        .is_err(),
        "the account must belong to the same resource"
    );
    assert!(
        insert(
            "77777777-7777-4777-8777-777777777777",
            &first.id,
            Some(&first_account),
            Some("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"),
            "account_specific",
            "1",
        )
        .is_err(),
        "an override cannot target a shared allowance from another resource"
    );
    assert!(
        insert(
            "88888888-8888-4888-8888-888888888888",
            &second.id,
            Some(&second_account),
            Some("55555555-5555-4555-8555-555555555555"),
            "account_specific",
            "1",
        )
        .is_err(),
        "an override target must be on the same resource"
    );
    insert(
        "99999999-9999-4999-8999-999999999999",
        &first.id,
        Some(&first_account),
        Some("55555555-5555-4555-8555-555555555555"),
        "account_specific",
        "1",
    )
    .expect("valid override");
}

#[test]
fn shared_and_override_allowances_round_trip_without_copying_or_adding_balances() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (resource_id, shared_id, override_id) = {
        let database = open_database(directory.path());
        let resource = resource(&database, "Allowance resource");
        let account_id = account(&database, &resource.id, "Primary");
        let shared =
            create_resource_allowance(&database, &resource.id, &allowance_input("Monthly quota"))
                .expect("shared allowance");
        let extra = create_resource_allowance(
            &database,
            &resource.id,
            &account_allowance("Additional credits", &account_id),
        )
        .expect("additional account allowance");
        let override_allowance = create_resource_allowance(
            &database,
            &resource.id,
            &AllowanceCreateInput {
                scope: "account_specific".to_owned(),
                account_id: Some(account_id.clone()),
                overrides_allowance_id: Some(shared.id.clone()),
                remaining_amount: Some("0".to_owned()),
                status: "expected".to_owned(),
                ..allowance_input("Promotional credits")
            },
        )
        .expect("override");
        assert_eq!(
            override_allowance.overrides_allowance_name.as_deref(),
            Some("Monthly quota")
        );

        let detail = get_resource(&database, &resource.id).expect("detail");
        assert_eq!(detail.shared_allowances.len(), 1);
        assert_eq!(detail.account_allowances.len(), 2);
        assert!(detail
            .account_allowances
            .iter()
            .all(|allowance| allowance.id != shared.id));
        let effective = effective_allowance_for_shared(&shared, &detail.account_allowances);
        assert_eq!(effective.id, override_allowance.id);
        assert_ne!(effective.id, shared.id);
        assert_eq!(
            detail
                .resource
                .allowance_summary
                .as_ref()
                .expect("allowance summary")
                .shared_count,
            1
        );
        assert_eq!(
            detail
                .resource
                .allowance_summary
                .as_ref()
                .expect("allowance summary")
                .account_specific_count,
            2
        );
        assert_eq!(extra.scope, AllowanceScope::AccountSpecific);
        (resource.id, shared.id, override_allowance.id)
    };

    {
        let database = open_database(directory.path());
        let detail = get_resource(&database, &resource_id).expect("detail after restart");
        let shared = detail
            .shared_allowances
            .iter()
            .find(|allowance| allowance.id == shared_id)
            .expect("shared remains");
        let override_allowance = detail
            .account_allowances
            .iter()
            .find(|allowance| allowance.id == override_id)
            .expect("override remains");
        assert_eq!(
            override_allowance.overrides_allowance_name.as_deref(),
            Some(shared.name.as_str())
        );
        assert_eq!(override_allowance.remaining_amount.as_deref(), Some("0"));

        let mut update = allowance_update(override_allowance);
        update.overrides_allowance_id = None;
        update_resource_allowance(&database, &resource_id, &override_id, &update)
            .expect("remove override");
        let detail = get_resource(&database, &resource_id).expect("detail after override removal");
        let effective = effective_allowance_for_shared(
            &detail.shared_allowances[0],
            &detail.account_allowances,
        );
        assert_eq!(
            effective.id, shared_id,
            "removing the override restores the shared view"
        );
        assert_eq!(
            effective.remaining_amount.as_deref(),
            Some("90"),
            "the shared record is never modified by the override"
        );
    }
}

#[test]
fn foreign_malformed_and_scope_invalid_identifiers_are_rejected() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let first = resource(&database, "First");
    let second = resource(&database, "Second");
    let first_account = account(&database, &first.id, "First account");
    let second_account = account(&database, &second.id, "Second account");
    let foreign_shared =
        create_resource_allowance(&database, &second.id, &allowance_input("Foreign shared"))
            .expect("foreign shared");
    let local_shared =
        create_resource_allowance(&database, &first.id, &allowance_input("Local shared"))
            .expect("local shared");
    let local_account_allowance = create_resource_allowance(
        &database,
        &first.id,
        &account_allowance("Local account allowance", &first_account),
    )
    .expect("local account allowance");

    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                account_id: Some(second_account.clone()),
                ..account_allowance("Foreign account", &second_account)
            },
        )
        .expect_err("foreign account")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                overrides_allowance_id: Some(foreign_shared.id.clone()),
                ..account_allowance("Foreign override", &first_account)
            },
        )
        .expect_err("foreign override")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                overrides_allowance_id: Some(local_account_allowance.id.clone()),
                ..account_allowance("Invalid target", &first_account)
            },
        )
        .expect_err("override target is not shared")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                scope: "resource_shared".to_owned(),
                account_id: Some(first_account.clone()),
                ..allowance_input("Shared with account")
            },
        )
        .expect_err("shared with account")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                scope: "account_specific".to_owned(),
                account_id: None,
                ..allowance_input("Missing account")
            },
        )
        .expect_err("account-specific without account")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                overrides_allowance_id: Some(local_shared.id.clone()),
                ..allowance_input("Shared override")
            },
        )
        .expect_err("shared override")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        create_resource_allowance(
            &database,
            &first.id,
            &AllowanceCreateInput {
                account_id: Some("not-a-uuid".to_owned()),
                ..account_allowance("Malformed account", "not-a-uuid")
            },
        )
        .expect_err("malformed account id")
        .code,
        AppErrorCode::InvalidResource
    );

    let update = allowance_update(&local_shared);
    assert_eq!(
        update_resource_allowance(&database, &first.id, "not-a-uuid", &update)
            .expect_err("malformed allowance id")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        set_resource_allowance_status(&database, &first.id, "not-a-uuid", "stale")
            .expect_err("malformed status id")
            .code,
        AppErrorCode::InvalidResource
    );
}

#[test]
fn unknown_versus_zero_and_base_status_write_rules_are_enforced() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = resource(&database, "Amounts");

    let unknown = create_resource_allowance(
        &database,
        &resource.id,
        &AllowanceCreateInput {
            initial_amount: None,
            consumed_amount: None,
            remaining_amount: None,
            ..allowance_input("Unknown")
        },
    )
    .expect("unknown allowance");
    assert_eq!(unknown.remaining_amount, None);
    assert_eq!(unknown.capacity(), AllowanceCapacity::Unknown);

    let zero = create_resource_allowance(
        &database,
        &resource.id,
        &AllowanceCreateInput {
            remaining_amount: Some("0".to_owned()),
            ..allowance_input("Zero")
        },
    )
    .expect("zero allowance");
    assert_eq!(zero.remaining_amount.as_deref(), Some("0"));
    assert_eq!(zero.capacity(), AllowanceCapacity::Expected);
    assert_ne!(unknown.remaining_amount, zero.remaining_amount);

    for invalid in ["-1", "1e3", "1.2345678", "abc"] {
        assert_eq!(
            create_resource_allowance(
                &database,
                &resource.id,
                &AllowanceCreateInput {
                    remaining_amount: Some(invalid.to_owned()),
                    ..allowance_input("Invalid amount")
                },
            )
            .expect_err("invalid amount")
            .code,
            AppErrorCode::InvalidResource
        );
    }
    for status in ["verified", "expired"] {
        assert_eq!(
            create_resource_allowance(
                &database,
                &resource.id,
                &AllowanceCreateInput {
                    status: status.to_owned(),
                    ..allowance_input("Reserved status")
                },
            )
            .expect_err("reserved status")
            .code,
            AppErrorCode::InvalidResource
        );
    }
    for status in ["verified", "expired"] {
        assert_eq!(
            set_resource_allowance_status(&database, &resource.id, &zero.id, status)
                .expect_err("reserved status")
                .code,
            AppErrorCode::InvalidResource
        );
    }
    let stale =
        set_resource_allowance_status(&database, &resource.id, &zero.id, "stale").expect("stale");
    assert_eq!(stale.base_status, AllowanceBaseStatus::Stale);
    assert_eq!(stale.status, AllowanceStatus::Stale);
}

#[test]
fn expiry_and_reset_cycles_are_derived_and_never_mutate_stored_base_status() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = resource(&database, "Timing");

    let expired = create_resource_allowance(
        &database,
        &resource.id,
        &AllowanceCreateInput {
            expires_at: Some("2020-01-01T00:00:00Z".to_owned()),
            ..allowance_input("Expired")
        },
    )
    .expect("expired allowance");
    assert_eq!(expired.status, AllowanceStatus::Expired);
    assert_eq!(expired.base_status, AllowanceBaseStatus::Expected);
    assert_eq!(
        allowance_capacity(expired.status, true),
        AllowanceCapacity::Expired
    );

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute(
            "UPDATE allowances SET allowance_status = 'verified', \
                last_verified_at = '2020-01-02T00:00:00Z' WHERE id = ?1",
            params![expired.id],
        )
        .expect("simulate prior verification");
    drop(connection);

    let detail = get_resource(&database, &resource.id).expect("detail");
    let stored = detail
        .shared_allowances
        .iter()
        .find(|allowance| allowance.id == expired.id)
        .expect("expired allowance remains");
    assert_eq!(
        stored.status,
        AllowanceStatus::Expired,
        "expiry takes precedence over prior verification"
    );
    assert_eq!(stored.base_status, AllowanceBaseStatus::Verified);

    let reset = create_resource_allowance(
        &database,
        &resource.id,
        &AllowanceCreateInput {
            reset_type: "daily".to_owned(),
            reset_at: Some("00:00".to_owned()),
            status: "stale".to_owned(),
            ..allowance_input("Daily reset")
        },
    )
    .expect("reset allowance");
    assert_eq!(reset.status, AllowanceStatus::Stale);

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    let two_days_ago = (OffsetDateTime::now_utc() - Duration::days(2))
        .format(&Rfc3339)
        .expect("format timestamp");
    connection
        .execute(
            "UPDATE allowances SET created_at = ?2, last_verified_at = NULL, \
                allowance_status = 'stale' WHERE id = ?1",
            params![reset.id, two_days_ago],
        )
        .expect("anchor previous cycle");
    drop(connection);

    let detail = get_resource(&database, &resource.id).expect("detail");
    let stored = detail
        .shared_allowances
        .iter()
        .find(|allowance| allowance.id == reset.id)
        .expect("reset allowance remains");
    assert_eq!(
        stored.status,
        AllowanceStatus::Expected,
        "a passed reset makes the current cycle Expected"
    );
    assert_eq!(stored.base_status, AllowanceBaseStatus::Stale);

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    let stored_base: String = connection
        .query_row(
            "SELECT allowance_status FROM allowances WHERE id = ?1",
            params![reset.id],
            |row| row.get(0),
        )
        .expect("read stored base");
    assert_eq!(
        stored_base, "stale",
        "derived reset state is never written back"
    );
}

#[test]
fn list_filters_use_derived_allowance_status_and_expiring() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let expected_resource = resource(&database, "Expected resource");
    let expired_resource = resource(&database, "Expired resource");
    let stale_resource = resource(&database, "Stale resource");

    create_resource_allowance(
        &database,
        &expected_resource.id,
        &AllowanceCreateInput {
            expires_at: Some(
                (OffsetDateTime::now_utc() + Duration::days(2))
                    .format(&Rfc3339)
                    .expect("format expiry"),
            ),
            ..allowance_input("Expiring")
        },
    )
    .expect("expiring allowance");
    create_resource_allowance(
        &database,
        &expired_resource.id,
        &AllowanceCreateInput {
            expires_at: Some("2020-01-01T00:00:00Z".to_owned()),
            ..allowance_input("Expired")
        },
    )
    .expect("expired allowance");
    create_resource_allowance(
        &database,
        &stale_resource.id,
        &AllowanceCreateInput {
            status: "stale".to_owned(),
            ..allowance_input("Stale")
        },
    )
    .expect("stale allowance");

    let names = |filter| {
        list_resources(
            &database,
            &ResourceListFilters {
                allowance_status: Some(filter),
                ..ResourceListFilters::default()
            },
        )
        .expect("list")
        .iter()
        .map(|resource| resource.name.clone())
        .collect::<Vec<_>>()
    };
    assert_eq!(
        names(AllowanceStatusFilter::Expiring),
        ["Expected resource"]
    );
    assert_eq!(names(AllowanceStatusFilter::Expired), ["Expired resource"]);
    assert_eq!(names(AllowanceStatusFilter::Stale), ["Stale resource"]);
    assert!(names(AllowanceStatusFilter::Unknown).is_empty());
}
