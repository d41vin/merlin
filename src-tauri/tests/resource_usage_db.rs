use std::path::Path;

use merlin::commands::resources::{
    create_resource, create_resource_account, create_resource_allowance, get_resource,
    record_resource_usage, update_resource_allowance, verify_resource_allowance,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::allowances::{
    AllowanceBaseStatus, AllowanceCreateInput, AllowanceScope, AllowanceStatus, AllowanceSummary,
    AllowanceUpdateInput, BalanceSource, VerificationSource,
};
use merlin::services::resource_accounts::ResourceAccountCreateInput;
use merlin::services::resources::{ResourceCreateInput, ResourceHistoryEventType, ResourceSummary};
use merlin::services::usage::{AllowanceVerifyInput, UsageRecordCreateInput, UsageSource};
use refinery::Target;
use rusqlite::{params, Connection};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

fn open_database(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open database")
}

fn migration_count(database: &AppDatabase) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations")
}

fn resource(database: &AppDatabase, name: &str, category: &str) -> ResourceSummary {
    create_resource(
        database,
        &ResourceCreateInput {
            name: name.to_owned(),
            description: String::new(),
            category: category.to_owned(),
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

fn account_allowance(
    name: &str,
    account_id: &str,
    overrides: Option<&str>,
) -> AllowanceCreateInput {
    AllowanceCreateInput {
        scope: "account_specific".to_owned(),
        account_id: Some(account_id.to_owned()),
        overrides_allowance_id: overrides.map(str::to_owned),
        ..allowance_input(name)
    }
}

fn usage_input(amount: &str, stated_remaining: Option<&str>) -> UsageRecordCreateInput {
    UsageRecordCreateInput {
        amount: amount.to_owned(),
        recorded_at: None,
        stated_remaining_amount: stated_remaining.map(str::to_owned),
        notes: String::new(),
    }
}

fn allowance_update(allowance: &AllowanceSummary) -> AllowanceUpdateInput {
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
fn v20_adds_usage_records_and_verification_metadata_without_losing_v19_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V19 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(19))
            .run(&mut connection)
            .expect("apply migrations through V19");
        connection
            .execute_batch(
                "INSERT INTO resources (\
                    id, name, name_normalized, description, category, ownership_status, \
                    product_info, source_url, claimed_at, archived_at, archive_reason, \
                    status_before_archive, created_at, updated_at\
                 ) VALUES ('11111111-1111-4111-8111-111111111111', 'Preserved', 'preserved', \
                    '', 'ai_coding', 'owned', '', NULL, NULL, NULL, NULL, NULL, \
                    '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z');\
                 INSERT INTO resource_history_events (\
                    id, resource_id, event_type, summary, metadata_json, occurred_at\
                 ) VALUES ('22222222-2222-4222-8222-222222222222', \
                    '11111111-1111-4111-8111-111111111111', 'resource_created', \
                    'Resource created', '{}', '2026-12-01T00:00:00Z');",
            )
            .expect("seed V19 fixture");
    }

    let database = open_database(directory.path());
    assert_eq!(migration_count(&database), 20, "history must not duplicate");
    let detail = get_resource(&database, "11111111-1111-4111-8111-111111111111")
        .expect("preserved resource");
    assert_eq!(detail.resource.name, "Preserved");
    assert_eq!(detail.history.len(), 1);
    assert_eq!(detail.history[0].summary, "Resource created");
    assert!(detail.usage_records.is_empty());
    assert!(detail.allowance_aggregates.is_empty());

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    let usage_table: String = connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'usage_records'",
            [],
            |row| row.get(0),
        )
        .expect("usage_records table");
    assert_eq!(usage_table, "usage_records");
    let verification_source: i64 = connection
        .query_row(
            "SELECT count(*) FROM pragma_table_info('allowances') \
             WHERE name = 'verification_source'",
            [],
            |row| row.get(0),
        )
        .expect("verification_source column");
    assert_eq!(verification_source, 1);
    connection
        .execute(
            "INSERT INTO resource_history_events (\
                id, resource_id, event_type, summary, metadata_json, occurred_at\
             ) VALUES ('33333333-3333-4333-8333-333333333333', \
                '11111111-1111-4111-8111-111111111111', 'usage_recorded', \
                'Manual usage recorded', '{}', '2026-12-02T00:00:00Z')",
            [],
        )
        .expect("usage history event is accepted");
    connection
        .execute(
            "INSERT INTO resource_history_events (\
                id, resource_id, event_type, summary, metadata_json, occurred_at\
             ) VALUES ('44444444-4444-4444-8444-444444444444', \
                '11111111-1111-4111-8111-111111111111', 'allowance_verified', \
                'Allowance verified', '{}', '2026-12-02T00:00:00Z')",
            [],
        )
        .expect("verification history event is accepted");
    assert!(connection
        .execute(
            "INSERT INTO resource_history_events (\
                id, resource_id, event_type, summary, metadata_json, occurred_at\
             ) VALUES ('55555555-5555-4555-8555-555555555555', \
                '11111111-1111-4111-8111-111111111111', 'synthetic_event', \
                'Synthetic', '{}', '2026-12-02T00:00:00Z')",
            [],
        )
        .is_err());
}

#[test]
fn manual_usage_round_trips_survives_restart_and_never_becomes_verified() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (resource_id, allowance_id) = {
        let database = open_database(directory.path());
        let resource = resource(&database, "Usage resource", "llm_api");
        let allowance =
            create_resource_allowance(&database, &resource.id, &allowance_input("Monthly quota"))
                .expect("allowance");
        let usage = record_resource_usage(
            &database,
            &resource.id,
            &allowance.id,
            &UsageRecordCreateInput {
                amount: "5".to_owned(),
                recorded_at: Some("2026-12-02T10:00:00Z".to_owned()),
                stated_remaining_amount: Some("70".to_owned()),
                notes: "Prompt tokens".to_owned(),
            },
        )
        .expect("manual usage");
        assert_eq!(usage.source, UsageSource::Manual);
        assert_eq!(usage.amount, "5");
        assert_eq!(usage.unit, "credits");
        assert_eq!(usage.stated_remaining_amount.as_deref(), Some("70"));
        assert_eq!(usage.recorded_at, "2026-12-02T10:00:00Z");
        assert_eq!(usage.notes, "Prompt tokens");
        (resource.id, allowance.id)
    };

    {
        let database = open_database(directory.path());
        let detail = get_resource(&database, &resource_id).expect("detail after restart");
        let allowance = &detail.shared_allowances[0];
        assert_eq!(allowance.id, allowance_id);
        assert_eq!(allowance.remaining_amount.as_deref(), Some("70"));
        assert_eq!(allowance.status, AllowanceStatus::Expected);
        assert_eq!(allowance.base_status, AllowanceBaseStatus::Expected);
        assert_eq!(allowance.last_verified_at, None);
        assert_eq!(allowance.verification_source, None);
        assert_eq!(allowance.balance_source, BalanceSource::Manual);
        assert_eq!(detail.usage_records.len(), 1);
        assert_eq!(detail.usage_records[0].source, UsageSource::Manual);
        assert!(detail
            .history
            .iter()
            .any(|event| event.event_type == ResourceHistoryEventType::UsageRecorded));

        let verified = verify_resource_allowance(
            &database,
            &resource_id,
            &allowance_id,
            &AllowanceVerifyInput {
                verified_at: Some(
                    (OffsetDateTime::now_utc() - Duration::hours(1))
                        .format(&Rfc3339)
                        .expect("format verification time"),
                ),
                initial_amount: Some("100".to_owned()),
                consumed_amount: Some("35".to_owned()),
                remaining_amount: Some("65".to_owned()),
            },
        )
        .expect("explicit verification");
        assert_eq!(verified.status, AllowanceStatus::Verified);
        assert_eq!(verified.base_status, AllowanceBaseStatus::Verified);
        assert!(verified.last_verified_at.is_some());
        assert_eq!(verified.verification_source, Some(VerificationSource::User));
        assert_eq!(verified.balance_source, BalanceSource::Verified);
        assert_eq!(verified.remaining_amount.as_deref(), Some("65"));
        assert_eq!(verified.consumed_amount.as_deref(), Some("35"));

        let before = verified.last_verified_at.clone();
        record_resource_usage(
            &database,
            &resource_id,
            &allowance_id,
            &usage_input("3", None),
        )
        .expect("usage without a stated balance");
        let after = get_resource(&database, &resource_id)
            .expect("detail")
            .shared_allowances
            .remove(0);
        assert_eq!(after.status, AllowanceStatus::Verified);
        assert_eq!(after.last_verified_at, before);
        assert_eq!(after.remaining_amount.as_deref(), Some("65"));
        assert_eq!(after.balance_source, BalanceSource::Verified);

        record_resource_usage(
            &database,
            &resource_id,
            &allowance_id,
            &usage_input("2", Some("63")),
        )
        .expect("manual balance adjustment");
        let adjusted = get_resource(&database, &resource_id)
            .expect("detail")
            .shared_allowances
            .remove(0);
        assert_eq!(
            adjusted.status,
            AllowanceStatus::Expected,
            "a manual balance adjustment is never provider-verified"
        );
        assert_eq!(adjusted.base_status, AllowanceBaseStatus::Expected);
        assert_eq!(adjusted.last_verified_at, before);
        assert_eq!(adjusted.verification_source, Some(VerificationSource::User));
        assert_eq!(adjusted.remaining_amount.as_deref(), Some("63"));
        assert_eq!(adjusted.balance_source, BalanceSource::Manual);
        assert_eq!(
            get_resource(&database, &resource_id)
                .expect("detail")
                .usage_records
                .len(),
            3
        );

        assert_eq!(
            verify_resource_allowance(
                &database,
                &resource_id,
                &allowance_id,
                &AllowanceVerifyInput {
                    verified_at: Some(
                        (OffsetDateTime::now_utc() - Duration::days(2))
                            .format(&Rfc3339)
                            .expect("format older verification time"),
                    ),
                    remaining_amount: Some("60".to_owned()),
                    ..AllowanceVerifyInput::default()
                },
            )
            .expect_err("verification cannot move backwards")
            .code,
            AppErrorCode::InvalidResource
        );
        for invalid in ["-1", "1e3", "1.2345678", ""] {
            assert_eq!(
                record_resource_usage(
                    &database,
                    &resource_id,
                    &allowance_id,
                    &usage_input(invalid, None),
                )
                .expect_err("invalid amount")
                .code,
                AppErrorCode::InvalidResource
            );
        }
        assert_eq!(
            record_resource_usage(
                &database,
                &resource_id,
                &allowance_id,
                &UsageRecordCreateInput {
                    amount: "1".to_owned(),
                    recorded_at: Some("not-a-time".to_owned()),
                    stated_remaining_amount: None,
                    notes: String::new(),
                },
            )
            .expect_err("invalid recorded time")
            .code,
            AppErrorCode::InvalidResource
        );
    }

    let database = open_database(directory.path());
    let detail = get_resource(&database, &resource_id).expect("detail after second restart");
    assert_eq!(detail.usage_records.len(), 3);
    assert_eq!(detail.usage_records[0].source, UsageSource::Manual);
    assert_eq!(
        detail.shared_allowances[0].balance_source,
        BalanceSource::Manual
    );
}

#[test]
fn reset_and_expiry_presentation_are_re_evaluated_after_usage_and_verification() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let reset_resource = resource(&database, "Reset", "llm_api");

    let reset = create_resource_allowance(
        &database,
        &reset_resource.id,
        &AllowanceCreateInput {
            reset_type: "daily".to_owned(),
            reset_at: Some("00:00".to_owned()),
            ..allowance_input("Daily allowance")
        },
    )
    .expect("reset allowance");
    let two_days_ago = (OffsetDateTime::now_utc() - Duration::days(2))
        .format(&Rfc3339)
        .expect("format time");
    let verified = verify_resource_allowance(
        &database,
        &reset_resource.id,
        &reset.id,
        &AllowanceVerifyInput {
            verified_at: Some(two_days_ago.clone()),
            remaining_amount: Some("90".to_owned()),
            ..AllowanceVerifyInput::default()
        },
    )
    .expect("verification before the reset");
    assert_eq!(verified.status, AllowanceStatus::Expected);
    assert_eq!(verified.base_status, AllowanceBaseStatus::Verified);
    assert_eq!(verified.last_verified_at, Some(two_days_ago));
    assert_eq!(verified.balance_source, BalanceSource::Declared);

    let expired_resource = resource(&database, "Expired", "ai_coding");
    let expired = create_resource_allowance(
        &database,
        &expired_resource.id,
        &AllowanceCreateInput {
            expires_at: Some("2020-01-01T00:00:00Z".to_owned()),
            ..allowance_input("Expired allowance")
        },
    )
    .expect("expired allowance");
    let verified = verify_resource_allowance(
        &database,
        &expired_resource.id,
        &expired.id,
        &AllowanceVerifyInput {
            verified_at: Some("2026-12-02T00:00:00Z".to_owned()),
            remaining_amount: Some("0".to_owned()),
            ..AllowanceVerifyInput::default()
        },
    )
    .expect("expiry can still be verified");
    assert_eq!(verified.status, AllowanceStatus::Expired);
    assert_eq!(verified.base_status, AllowanceBaseStatus::Verified);
    assert_eq!(verified.balance_source, BalanceSource::Expired);
    assert_eq!(verified.remaining_amount.as_deref(), Some("0"));
}

#[test]
fn editing_a_verified_balance_downgrades_it_to_expected_without_advancing_verification() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = resource(&database, "Edited verification", "llm_api");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Verified allowance"),
    )
    .expect("allowance");
    let verified = verify_resource_allowance(
        &database,
        &resource.id,
        &allowance.id,
        &AllowanceVerifyInput {
            verified_at: Some(
                (OffsetDateTime::now_utc() - Duration::hours(1))
                    .format(&Rfc3339)
                    .expect("format verification time"),
            ),
            remaining_amount: Some("65".to_owned()),
            ..AllowanceVerifyInput::default()
        },
    )
    .expect("verification");
    let recorded_verification = verified.last_verified_at.clone();

    let mut update = allowance_update(&verified);
    update.remaining_amount = Some("60".to_owned());
    update_resource_allowance(&database, &resource.id, &allowance.id, &update)
        .expect("edit verified balance");

    let detail = get_resource(&database, &resource.id).expect("detail");
    let edited = &detail.shared_allowances[0];
    assert_eq!(edited.remaining_amount.as_deref(), Some("60"));
    assert_eq!(edited.status, AllowanceStatus::Expected);
    assert_eq!(edited.base_status, AllowanceBaseStatus::Expected);
    assert_eq!(edited.last_verified_at, recorded_verification);
    assert_eq!(edited.balance_source, BalanceSource::Declared);
    assert!(detail.history.iter().any(|event| {
        event.event_type == ResourceHistoryEventType::AllowanceUpdated
            && event.summary.contains("changed balance is now Expected")
    }));
}

#[test]
fn shared_and_override_allowances_are_never_aggregated_together() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let aggregate_resource = resource(&database, "Aggregation", "llm_api");
    let account_id = account(&database, &aggregate_resource.id, "Primary");
    let shared = create_resource_allowance(
        &database,
        &aggregate_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("pool".to_owned()),
            aggregation_basis: Some("provider_confirmed".to_owned()),
            ..allowance_input("Shared credits")
        },
    )
    .expect("shared");
    let override_allowance = create_resource_allowance(
        &database,
        &aggregate_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("pool".to_owned()),
            aggregation_basis: Some("provider_confirmed".to_owned()),
            remaining_amount: Some("30".to_owned()),
            ..account_allowance("Override credits", &account_id, Some(&shared.id))
        },
    )
    .expect("override");
    create_resource_allowance(
        &database,
        &aggregate_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("pool".to_owned()),
            aggregation_basis: Some("provider_confirmed".to_owned()),
            remaining_amount: Some("10".to_owned()),
            ..allowance_input("Additive shared credits")
        },
    )
    .expect("second shared");

    let detail = get_resource(&database, &aggregate_resource.id).expect("detail");
    assert_eq!(detail.allowance_aggregates.len(), 1);
    let aggregate = &detail.allowance_aggregates[0];
    assert_eq!(aggregate.group, "pool");
    assert_eq!(aggregate.unit, "credits");
    assert_eq!(aggregate.scope, AllowanceScope::ResourceShared);
    assert!(!aggregate.complete);
    assert_eq!(aggregate.total_remaining, None);
    assert_eq!(aggregate.excluded.len(), 1);
    assert_eq!(aggregate.excluded[0].allowance_id, override_allowance.id);
    assert_eq!(
        aggregate.excluded[0].reason,
        merlin::services::aggregation::AggregateExclusionReason::DifferentScope
    );
    assert!(aggregate
        .included
        .iter()
        .all(|member| member.allowance_id != override_allowance.id));

    let clean_resource = resource(&database, "Clean pool", "llm_api");
    create_resource_allowance(
        &database,
        &clean_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("clean".to_owned()),
            aggregation_basis: Some("manually_declared".to_owned()),
            remaining_amount: Some("12.5".to_owned()),
            ..allowance_input("First clean")
        },
    )
    .expect("first clean");
    create_resource_allowance(
        &database,
        &clean_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("clean".to_owned()),
            aggregation_basis: Some("manually_declared".to_owned()),
            remaining_amount: Some("7.5".to_owned()),
            ..allowance_input("Second clean")
        },
    )
    .expect("second clean");
    let clean = get_resource(&database, &clean_resource.id).expect("clean detail");
    let aggregate = &clean.allowance_aggregates[0];
    assert!(aggregate.complete);
    assert_eq!(aggregate.total_remaining.as_deref(), Some("20"));
    assert_eq!(
        aggregate.basis,
        merlin::services::allowances::AggregationBasis::ManuallyDeclared
    );

    let other_resource = resource(&database, "Different category", "ai_coding");
    create_resource_allowance(
        &database,
        &other_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("clean".to_owned()),
            aggregation_basis: Some("manually_declared".to_owned()),
            remaining_amount: Some("1000".to_owned()),
            ..allowance_input("Foreign member")
        },
    )
    .expect("foreign member");
    create_resource_allowance(
        &database,
        &other_resource.id,
        &AllowanceCreateInput {
            aggregation_group: Some("clean".to_owned()),
            aggregation_basis: Some("manually_declared".to_owned()),
            remaining_amount: Some("2000".to_owned()),
            ..allowance_input("Foreign member two")
        },
    )
    .expect("foreign member two");
    let clean = get_resource(&database, &clean_resource.id).expect("clean detail");
    assert_eq!(
        clean.allowance_aggregates[0].total_remaining.as_deref(),
        Some("20"),
        "aggregation never crosses resources or categories"
    );
    let other = get_resource(&database, &other_resource.id).expect("other detail");
    assert_eq!(
        other.allowance_aggregates[0].total_remaining.as_deref(),
        Some("3000"),
        "the other category aggregates only its own allowances"
    );
}

#[test]
fn usage_and_verification_validate_foreign_identifiers_units_and_archive_state() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let first = resource(&database, "First", "llm_api");
    let second = resource(&database, "Second", "ai_coding");
    let foreign = create_resource_allowance(&database, &second.id, &allowance_input("Foreign"))
        .expect("foreign allowance");
    let local = create_resource_allowance(&database, &first.id, &allowance_input("Local"))
        .expect("local allowance");

    for (allowance_id, resource_id) in [
        (&foreign.id, &first.id),
        (&local.id, &second.id),
        (&local.id, &"not-a-uuid".to_owned()),
        (&"not-a-uuid".to_owned(), &first.id),
    ] {
        assert_eq!(
            record_resource_usage(
                &database,
                resource_id,
                allowance_id,
                &usage_input("1", None),
            )
            .expect_err("foreign or malformed usage")
            .code,
            AppErrorCode::InvalidResource
        );
        assert_eq!(
            verify_resource_allowance(
                &database,
                resource_id,
                allowance_id,
                &AllowanceVerifyInput {
                    remaining_amount: Some("1".to_owned()),
                    ..AllowanceVerifyInput::default()
                },
            )
            .expect_err("foreign or malformed verification")
            .code,
            AppErrorCode::InvalidResource
        );
    }

    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .execute_batch("PRAGMA foreign_keys = ON;")
        .expect("enable foreign keys");
    assert!(
        connection
            .execute(
                "INSERT INTO usage_records (\
                    id, resource_id, allowance_id, amount, unit, stated_remaining_amount, \
                    recorded_at, source, notes, created_at\
                 ) VALUES ('66666666-6666-4666-8666-666666666666', ?1, ?2, '1', 'requests', \
                    NULL, '2026-12-02T00:00:00Z', 'manual', '', '2026-12-02T00:00:00Z')",
                params![first.id, local.id],
            )
            .is_err(),
        "a usage unit must match the allowance unit"
    );
    let usage = record_resource_usage(
        &database,
        &first.id,
        &local.id,
        &usage_input("1", Some("80")),
    )
    .expect("valid usage");
    assert!(connection
        .execute(
            "UPDATE usage_records SET amount = '2' WHERE id = ?1",
            params![usage.id],
        )
        .is_err());
    assert!(connection
        .execute(
            "UPDATE allowances SET verification_source = 'provider' WHERE id = ?1",
            params![local.id],
        )
        .is_err());
    drop(connection);

    let connection = Connection::open(database.file_path()).expect("archive connection");
    connection
        .execute(
            "UPDATE resources SET ownership_status = 'archived' WHERE id = ?1",
            params![first.id],
        )
        .expect("archive fixture");
    drop(connection);
    assert_eq!(
        record_resource_usage(&database, &first.id, &local.id, &usage_input("1", None))
            .expect_err("archived resources are read-only")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        verify_resource_allowance(
            &database,
            &first.id,
            &local.id,
            &AllowanceVerifyInput {
                remaining_amount: Some("1".to_owned()),
                ..AllowanceVerifyInput::default()
            },
        )
        .expect_err("archived resources are read-only")
        .code,
        AppErrorCode::InvalidResource
    );
}
