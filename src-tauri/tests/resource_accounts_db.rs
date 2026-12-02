use std::path::Path;

use merlin::commands::resources::{
    create_resource, create_resource_account, create_resource_allowance, get_resource,
    set_resource_account_status, update_resource_account,
};
use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::allowances::{AllowanceCreateInput, AllowanceStatus};
use merlin::services::resource_accounts::{
    AccountStatus, ResourceAccountCreateInput, ResourceAccountService, ResourceAccountUpdateInput,
};
use merlin::services::resources::{ResourceCreateInput, ResourceSummary};
use refinery::Target;
use rusqlite::{params, Connection};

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

fn resource(database: &AppDatabase, name: &str) -> ResourceSummary {
    create_resource(
        database,
        &ResourceCreateInput {
            name: name.to_owned(),
            description: String::new(),
            category: "ai_coding".to_owned(),
            ownership: "owned".to_owned(),
            product_info: String::new(),
            source_url: None,
        },
    )
    .expect("create resource")
    .resource
}

fn account_input(label: &str, status: &str) -> ResourceAccountCreateInput {
    ResourceAccountCreateInput {
        label: label.to_owned(),
        email: None,
        notes: String::new(),
        status: status.to_owned(),
    }
}

fn allowance_input(name: &str, account_id: Option<&str>) -> AllowanceCreateInput {
    AllowanceCreateInput {
        name: name.to_owned(),
        scope: if account_id.is_some() {
            "account_specific".to_owned()
        } else {
            "resource_shared".to_owned()
        },
        account_id: account_id.map(str::to_owned),
        overrides_allowance_id: None,
        initial_amount: Some("100".to_owned()),
        consumed_amount: Some("10".to_owned()),
        remaining_amount: Some("90".to_owned()),
        unit: "requests".to_owned(),
        reset_type: "none".to_owned(),
        reset_at: None,
        expires_at: None,
        status: "expected".to_owned(),
        aggregation_group: None,
        aggregation_basis: None,
        notes: String::new(),
    }
}

#[test]
fn v18_database_upgrades_to_v19_and_preserves_resources_and_history() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V18 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(18))
            .run(&mut connection)
            .expect("apply migrations through V18");
        connection
            .execute(
                "INSERT INTO resources (\
                    id, name, name_normalized, description, category, ownership_status, \
                    product_info, source_url, claimed_at, archived_at, archive_reason, \
                    status_before_archive, created_at, updated_at\
                 ) VALUES ('11111111-1111-4111-8111-111111111111', 'Preserved', 'preserved', \
                    '', 'ai_coding', 'owned', '', NULL, NULL, NULL, NULL, NULL, \
                    '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert resource");
        connection
            .execute(
                "INSERT INTO resource_history_events (\
                    id, resource_id, event_type, summary, metadata_json, occurred_at\
                 ) VALUES ('22222222-2222-4222-8222-222222222222', \
                    '11111111-1111-4111-8111-111111111111', 'resource_created', \
                    'Resource created', '{}', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert history event");
    }

    let database = open_database(directory.path());
    assert_eq!(migration_count(&database), 19, "history must not duplicate");
    let detail = get_resource(&database, "11111111-1111-4111-8111-111111111111")
        .expect("preserved resource");
    assert_eq!(detail.resource.name, "Preserved");
    assert_eq!(detail.history.len(), 1);
    assert_eq!(detail.history[0].summary, "Resource created");

    create_resource_account(
        &database,
        "11111111-1111-4111-8111-111111111111",
        &account_input("Migrated account", "active"),
    )
    .expect("account history event must be accepted");

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    for table in ["resource_accounts", "allowances"] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("table existence");
        assert_eq!(count, 1, "{table} must exist");
    }
    let events: Vec<String> = {
        let mut statement = connection
            .prepare(
                "SELECT event_type FROM resource_history_events \
                 WHERE resource_id = '11111111-1111-4111-8111-111111111111' \
                 ORDER BY occurred_at, rowid",
            )
            .expect("prepare history query");
        statement
            .query_map([], |row| row.get(0))
            .expect("query history")
            .collect::<Result<Vec<_>, _>>()
            .expect("read history")
    };
    assert_eq!(events, ["resource_created", "account_created"]);
}

#[test]
fn accounts_round_trip_independently_across_restart() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let (resource_id, account_id) = {
        let database = open_database(directory.path());
        let resource = resource(&database, "Account resource");
        let first = create_resource_account(
            &database,
            &resource.id,
            &ResourceAccountCreateInput {
                label: "  Primary  ".to_owned(),
                email: Some("primary@example.com".to_owned()),
                notes: "Personal account".to_owned(),
                status: "active".to_owned(),
            },
        )
        .expect("create account");
        assert_eq!(first.label, "Primary");
        assert_eq!(first.email.as_deref(), Some("primary@example.com"));
        assert_eq!(first.status, AccountStatus::Active);

        let second = create_resource_account(
            &database,
            &resource.id,
            &account_input("No email", "unassigned"),
        )
        .expect("create second account");
        assert_eq!(second.email, None);
        assert_eq!(second.status, AccountStatus::Unassigned);

        let detail = get_resource(&database, &resource.id).expect("detail");
        assert_eq!(detail.accounts.len(), 2);

        let updated = update_resource_account(
            &database,
            &resource.id,
            &first.id,
            &ResourceAccountUpdateInput {
                label: "Primary renamed".to_owned(),
                email: None,
                notes: "Email cleared".to_owned(),
            },
        )
        .expect("update account");
        assert_eq!(updated.label, "Primary renamed");
        assert_eq!(updated.email, None);

        let idle = set_resource_account_status(&database, &resource.id, &first.id, "idle")
            .expect("set idle");
        assert_eq!(idle.status, AccountStatus::Idle);
        (resource.id, first.id)
    };

    let database = open_database(directory.path());
    let detail = get_resource(&database, &resource_id).expect("detail after restart");
    let account = detail
        .accounts
        .iter()
        .find(|account| account.id == account_id)
        .expect("account exists");
    assert_eq!(account.label, "Primary renamed");
    assert_eq!(account.email, None);
    assert_eq!(account.notes, "Email cleared");
    assert_eq!(account.status, AccountStatus::Idle);
}

#[test]
fn malformed_and_foreign_account_identifiers_are_rejected() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let first = resource(&database, "First resource");
    let second = resource(&database, "Second resource");
    let account =
        create_resource_account(&database, &first.id, &account_input("Account", "active"))
            .expect("create account");

    for malformed in ["", "not-a-uuid", "1111", "22222222-2222-4222-8222"] {
        assert_eq!(
            get_resource(&database, malformed)
                .expect_err("malformed resource id")
                .code,
            AppErrorCode::InvalidResource
        );
    }
    assert_eq!(
        update_resource_account(
            &database,
            &second.id,
            &account.id,
            &ResourceAccountUpdateInput {
                label: "Foreign".to_owned(),
                email: None,
                notes: String::new(),
            },
        )
        .expect_err("foreign account update")
        .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        set_resource_account_status(&database, &second.id, &account.id, "idle")
            .expect_err("foreign account status")
            .code,
        AppErrorCode::InvalidResource
    );
    assert_eq!(
        ResourceAccountService::new(&database)
            .update(
                &first.id,
                "not-a-uuid",
                &ResourceAccountUpdateInput {
                    label: "Bad id".to_owned(),
                    email: None,
                    notes: String::new(),
                },
            )
            .expect_err("malformed account id")
            .code,
        AppErrorCode::InvalidResource
    );
}

#[test]
fn account_status_never_changes_allowance_status_or_balance() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = resource(&database, "Status independence");
    let account =
        create_resource_account(&database, &resource.id, &account_input("Account", "active"))
            .expect("create account");
    let allowance = create_resource_allowance(
        &database,
        &resource.id,
        &allowance_input("Account quota", Some(&account.id)),
    )
    .expect("create allowance");

    set_resource_account_status(&database, &resource.id, &account.id, "archived")
        .expect("archive account status");
    let detail = get_resource(&database, &resource.id).expect("detail");
    let stored = detail
        .account_allowances
        .iter()
        .find(|item| item.id == allowance.id)
        .expect("allowance remains");
    assert_eq!(stored.status, AllowanceStatus::Expected);
    assert_eq!(stored.base_status.as_str(), "expected");
    assert_eq!(stored.remaining_amount.as_deref(), Some("90"));
    assert_eq!(
        detail.accounts[0].status,
        AccountStatus::Archived,
        "account status and allowance status are independent"
    );
}

#[test]
fn optional_email_and_account_validation_reject_malformed_values() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let resource = resource(&database, "Validation");

    for email in ["not-an-email", "a@b", "user name@example.com"] {
        assert_eq!(
            create_resource_account(
                &database,
                &resource.id,
                &ResourceAccountCreateInput {
                    label: "Bad email".to_owned(),
                    email: Some(email.to_owned()),
                    notes: String::new(),
                    status: "active".to_owned(),
                },
            )
            .expect_err("invalid email")
            .code,
            AppErrorCode::InvalidResource
        );
    }
    for status in ["enabled", "verified", ""] {
        assert_eq!(
            create_resource_account(
                &database,
                &resource.id,
                &account_input("Bad status", status)
            )
            .expect_err("invalid status")
            .code,
            AppErrorCode::InvalidResource
        );
    }
    assert!(get_resource(&database, &resource.id)
        .expect("detail")
        .accounts
        .is_empty());
}
