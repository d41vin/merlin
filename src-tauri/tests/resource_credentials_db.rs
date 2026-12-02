use std::path::Path;
use std::sync::{Arc, Mutex};

use merlin::commands::api_keys::{
    archive_api_key, create_api_key, hide_api_key, list_api_keys, reveal_api_key,
    update_api_key_label,
};
use merlin::commands::resources::{
    create_resource, create_resource_account, get_resource, set_resource_account_status,
};
use merlin::db::AppDatabase;
use merlin::error::{AppError, AppErrorCode};
use merlin::security::clipboard::ClipboardWriter;
use merlin::security::credentials::{delete_production_secret, CredentialReference};
use merlin::services::api_keys::{
    ApiKeyCreateInput, ApiKeyService, ApiKeySummary, ApiKeyUpdateLabelInput,
};
use merlin::services::resource_accounts::{ResourceAccountCreateInput, ResourceAccountSummary};
use merlin::services::resources::{ResourceCreateInput, ResourceSummary};
use refinery::Target;
use rusqlite::{params, Connection};
use uuid::Uuid;
use zeroize::Zeroizing;

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

struct CredentialCleanup<'a> {
    database: &'a AppDatabase,
}

impl Drop for CredentialCleanup<'_> {
    fn drop(&mut self) {
        let Ok(connection) = Connection::open(self.database.file_path()) else {
            return;
        };
        let Ok(mut statement) = connection.prepare("SELECT credential_reference FROM api_keys")
        else {
            return;
        };
        let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else {
            return;
        };
        for reference in rows.flatten() {
            if let Ok(reference) = CredentialReference::parse_production(&reference) {
                let _ = delete_production_secret(&reference);
            }
        }
    }
}

#[derive(Default)]
struct RecordingClipboard {
    values: Mutex<Vec<String>>,
}

impl ClipboardWriter for RecordingClipboard {
    fn write_secret(&self, secret: &str) -> Result<(), AppError> {
        self.values
            .lock()
            .map_err(|_| AppError {
                code: AppErrorCode::Clipboard,
                message: "fake clipboard lock failed".to_owned(),
            })?
            .push(secret.to_owned());
        Ok(())
    }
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
            category: "llm_api".to_owned(),
            ownership: "owned".to_owned(),
            product_info: String::new(),
            source_url: None,
        },
    )
    .expect("create resource")
    .resource
}

fn account(database: &AppDatabase, resource_id: &str, label: &str) -> ResourceAccountSummary {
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
}

fn key_input(label: &str, mask: Option<&str>, secret: &str) -> ApiKeyCreateInput {
    ApiKeyCreateInput {
        label: label.to_owned(),
        masked_identifier: mask.map(str::to_owned),
        secret: Zeroizing::new(secret.to_owned()),
    }
}

fn stored_reference(database: &AppDatabase, key_id: &str) -> String {
    let connection = Connection::open(database.file_path()).expect("inspection connection");
    connection
        .query_row(
            "SELECT credential_reference FROM api_keys WHERE id = ?1",
            params![key_id],
            |row| row.get(0),
        )
        .expect("stored credential reference")
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn data_directory_bytes(database: &AppDatabase) -> Vec<Vec<u8>> {
    std::fs::read_dir(database.data_directory())
        .expect("data directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| std::fs::read(entry.path()).expect("read data artifact"))
        .collect()
}

#[test]
fn v21_migration_adds_api_key_metadata_and_preserves_existing_resources() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    let resource_id = "11111111-1111-4111-8111-111111111111";
    let account_id = "22222222-2222-4222-8222-222222222222";
    {
        let mut connection = Connection::open(&database_path).expect("open V20 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(20))
            .run(&mut connection)
            .expect("apply migrations through V20");
        connection
            .execute(
                "INSERT INTO resources (\
                    id, name, name_normalized, description, category, ownership_status, \
                    product_info, source_url, claimed_at, archived_at, archive_reason, \
                    status_before_archive, created_at, updated_at\
                 ) VALUES (?1, 'Preserved', 'preserved', '', 'llm_api', 'owned', '', NULL, \
                    NULL, NULL, NULL, NULL, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                params![resource_id],
            )
            .expect("insert resource");
        connection
            .execute(
                "INSERT INTO resource_accounts (\
                    id, resource_id, label, email, notes, account_status, created_at, updated_at\
                 ) VALUES (?1, ?2, 'Primary', NULL, '', 'active', \
                    '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                params![account_id, resource_id],
            )
            .expect("insert account");
        connection
            .execute(
                "INSERT INTO resource_history_events (\
                    id, resource_id, event_type, summary, metadata_json, occurred_at\
                 ) VALUES ('33333333-3333-4333-8333-333333333333', ?1, 'resource_created', \
                    'Resource created', '{}', '2026-12-01T00:00:00Z')",
                params![resource_id],
            )
            .expect("insert history event");
    }

    let database = open_database(directory.path());
    assert_eq!(
        migration_count(&database),
        21,
        "migration tip must be V21 without duplicate history"
    );

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let table_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'api_keys'",
            [],
            |row| row.get(0),
        )
        .expect("api_keys table existence");
    assert_eq!(table_count, 1, "V21 must create api_keys");

    let reference = format!("merlin:credential:{}", Uuid::new_v4());
    connection
        .execute(
            "INSERT INTO api_keys (\
                id, resource_id, account_id, label, credential_reference, masked_identifier, \
                last_used_at, archived_at, created_at, updated_at\
             ) VALUES ('44444444-4444-4444-8444-444444444444', ?1, ?2, 'Preserved key', ?3, \
                'sk-...abcd', NULL, NULL, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
            params![resource_id, account_id, reference],
        )
        .expect("insert API key metadata");

    let detail = get_resource(&database, resource_id).expect("preserved resource detail");
    assert_eq!(detail.resource.name, "Preserved");
    assert_eq!(
        detail.history.len(),
        1,
        "migration must not duplicate history"
    );
    assert_eq!(detail.api_keys.len(), 1);
    assert_eq!(detail.api_keys[0].label, "Preserved key");
    assert_eq!(
        detail.api_keys[0].masked_identifier.as_deref(),
        Some("sk-...abcd")
    );
    assert_eq!(detail.api_keys[0].last_used_at, None);
    CredentialReference::parse_production(&stored_reference(&database, &detail.api_keys[0].id))
        .expect("stored reference is valid and non-secret");

    // Foreign account rows are rejected at the database boundary.
    connection
        .execute(
            "INSERT INTO resources (\
                id, name, name_normalized, description, category, ownership_status, \
                product_info, source_url, claimed_at, archived_at, archive_reason, \
                status_before_archive, created_at, updated_at\
             ) VALUES ('55555555-5555-4555-8555-555555555555', 'Foreign', 'foreign', '', \
                'llm_api', 'owned', '', NULL, NULL, NULL, NULL, NULL, \
                '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
            [],
        )
        .expect("insert foreign resource");
    connection
        .execute(
            "INSERT INTO resource_accounts (\
                id, resource_id, label, email, notes, account_status, created_at, updated_at\
             ) VALUES ('66666666-6666-4666-8666-666666666666', \
                '55555555-5555-4555-8555-555555555555', 'Foreign', NULL, '', 'active', \
                '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
            [],
        )
        .expect("insert foreign account");
    assert!(
        connection
            .execute(
                "INSERT INTO api_keys (\
                    id, resource_id, account_id, label, credential_reference, masked_identifier, \
                    last_used_at, archived_at, created_at, updated_at\
                 ) VALUES ('77777777-7777-4777-8777-777777777777', ?1, \
                    '66666666-6666-4666-8666-666666666666', 'Mismatched', ?2, NULL, NULL, NULL, \
                    '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                params![resource_id, format!("merlin:credential:{}", Uuid::new_v4())],
            )
            .is_err(),
        "account from another resource must be rejected"
    );
    assert!(
        connection
            .execute(
                "INSERT INTO api_keys (\
                    id, resource_id, account_id, label, credential_reference, masked_identifier, \
                    last_used_at, archived_at, created_at, updated_at\
                 ) VALUES ('88888888-8888-4888-8888-888888888888', ?1, ?2, 'Bad reference', \
                    'merlin-preflight:credential:00000000-0000-4000-8000-000000000000', NULL, \
                    NULL, NULL, '2026-12-01T00:00:00Z', '2026-12-01T00:00:00Z')",
                params![resource_id, account_id],
            )
            .is_err(),
        "preflight references must not be stored as production API keys"
    );
}

#[cfg(windows)]
#[test]
fn api_key_crud_reveal_copy_archive_and_account_archival() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let _cleanup = CredentialCleanup {
        database: &database,
    };
    let resource = resource(&database, "Credential resource");
    let first_account = account(&database, &resource.id, "Primary");
    let second_account = account(&database, &resource.id, "Secondary");
    let notes_path = database.data_directory().join("notes.md");
    std::fs::write(&notes_path, "# Notes\n").expect("write markdown fixture");

    let first_secret = format!("synthetic-key-{}-not-a-real-credential", Uuid::new_v4());
    let second_secret = format!("synthetic-key-{}-not-a-real-credential", Uuid::new_v4());
    let first = create_api_key(
        &database,
        &resource.id,
        &first_account.id,
        &key_input("Primary key", Some("sk-...abcd"), &first_secret),
    )
    .expect("create first key");
    let second = create_api_key(
        &database,
        &resource.id,
        &second_account.id,
        &key_input("Secondary key", None, &second_secret),
    )
    .expect("create second key");
    assert_eq!(first.label, "Primary key");
    assert_eq!(first.masked_identifier.as_deref(), Some("sk-...abcd"));
    assert_eq!(first.last_used_at, None);

    let first_reference = stored_reference(&database, &first.id);
    let first_reference =
        CredentialReference::parse_production(&first_reference).expect("production reference");

    let listed = list_api_keys(&database, &resource.id, &first_account.id).expect("list keys");
    assert_eq!(listed.len(), 1);
    let detail = get_resource(&database, &resource.id).expect("detail");
    assert_eq!(detail.api_keys.len(), 2);
    assert!(detail.api_keys.iter().all(|key| key.last_used_at.is_none()));

    let detail_json = serde_json::to_string(&detail).expect("serialize detail");
    assert!(!detail_json.contains(&first_secret));
    assert!(!detail_json.contains(&second_secret));
    assert!(!detail_json.contains("credentialReference"));

    let revealed = reveal_api_key(&database, &resource.id, &first_account.id, &first.id)
        .expect("reveal active key");
    assert_eq!(revealed.secret(), first_secret);
    assert!(!format!("{revealed:?}").contains(&first_secret));

    let hidden =
        hide_api_key(&database, &resource.id, &first_account.id, &first.id).expect("hide key");
    assert_eq!(hidden.id, first.id);
    assert!(!serde_json::to_string(&hidden)
        .expect("serialize hidden summary")
        .contains(&first_secret));

    let clipboard = Arc::new(RecordingClipboard::default());
    let service = ApiKeyService::with_clipboard(&database, clipboard.clone());
    service
        .copy(&resource.id, &first_account.id, &first.id)
        .expect("copy key");
    {
        let values = clipboard.values.lock().expect("clipboard values");
        assert_eq!(values.len(), 1);
        assert_eq!(values[0], first_secret);
    }

    let renamed = update_api_key_label(
        &database,
        &resource.id,
        &first_account.id,
        &first.id,
        &ApiKeyUpdateLabelInput {
            label: "Renamed key".to_owned(),
        },
    )
    .expect("rename key");
    assert_eq!(renamed.label, "Renamed key");
    assert_eq!(renamed.created_at, first.created_at);

    let archived = archive_api_key(&database, &resource.id, &first_account.id, &first.id)
        .expect("archive key");
    assert!(archived.archived_at.is_some());
    assert_eq!(archived.label, "Renamed key");
    assert_eq!(
        reveal_api_key(&database, &resource.id, &first_account.id, &first.id)
            .expect_err("archived key reveal")
            .code,
        AppErrorCode::InvalidApiKey
    );
    let archived_again = archive_api_key(&database, &resource.id, &first_account.id, &first.id)
        .expect("archive is idempotent");
    assert_eq!(archived_again.archived_at, archived.archived_at);

    // Archiving metadata never deletes the Credential Manager entry.
    assert_eq!(
        merlin::security::credentials::get_production_secret(&first_reference)
            .expect("archiving must not delete the secret")
            .as_str(),
        first_secret
    );

    set_resource_account_status(&database, &resource.id, &second_account.id, "archived")
        .expect("archive second account");
    let listed = list_api_keys(&database, &resource.id, &second_account.id)
        .expect("archived account keys remain readable");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, second.id);
    assert_eq!(
        create_api_key(
            &database,
            &resource.id,
            &second_account.id,
            &key_input("Blocked key", None, "synthetic-blocked-secret"),
        )
        .expect_err("archived account must reject new keys")
        .code,
        AppErrorCode::InvalidApiKey
    );
    assert_eq!(
        reveal_api_key(&database, &resource.id, &second_account.id, &second.id)
            .expect_err("archived account reveal")
            .code,
        AppErrorCode::InvalidApiKey
    );

    // Foreign account identifiers are rejected before any credential write.
    let foreign_account = "99999999-9999-4999-8999-999999999999".to_owned();
    assert_eq!(
        create_api_key(
            &database,
            &resource.id,
            &foreign_account,
            &key_input("Foreign key", None, "synthetic-foreign-secret"),
        )
        .expect_err("foreign account")
        .code,
        AppErrorCode::InvalidResource
    );

    let detail = get_resource(&database, &resource.id).expect("final detail");
    assert!(detail.api_keys.iter().all(|key| key.last_used_at.is_none()));
    let mut stored: Vec<String> = detail
        .api_keys
        .iter()
        .map(|key| key.label.clone())
        .collect();
    stored.sort();
    assert_eq!(stored, ["Renamed key", "Secondary key"]);
    assert_eq!(
        std::fs::read_to_string(&notes_path).expect("read markdown fixture"),
        "# Notes\n"
    );
}

#[cfg(windows)]
#[test]
fn synthetic_key_is_absent_from_sqlite_wal_history_errors_and_markdown() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let _cleanup = CredentialCleanup {
        database: &database,
    };
    let resource = resource(&database, "Secret scan resource");
    let account = account(&database, &resource.id, "Primary");
    let secret = format!("synthetic-secret-{}-do-not-store", Uuid::new_v4());
    let key = create_api_key(
        &database,
        &resource.id,
        &account.id,
        &key_input("Scan key", Some("sk-...wxyz"), &secret),
    )
    .expect("create key");

    let reference = stored_reference(&database, &key.id);
    CredentialReference::parse_production(&reference).expect("validated non-secret reference");

    for bytes in data_directory_bytes(&database) {
        assert!(
            !contains_bytes(&bytes, secret.as_bytes()),
            "synthetic secret found in a SQLite artifact"
        );
    }
    let database_bytes = std::fs::read(database.file_path()).expect("read database");
    let mut reference_persisted = contains_bytes(&database_bytes, reference.as_bytes());
    let mut wal_path = database.file_path().as_os_str().to_os_string();
    wal_path.push("-wal");
    let wal_path = std::path::PathBuf::from(wal_path);
    if wal_path.exists() {
        let wal_bytes = std::fs::read(&wal_path).expect("read WAL");
        reference_persisted |= contains_bytes(&wal_bytes, reference.as_bytes());
        assert!(!contains_bytes(&wal_bytes, secret.as_bytes()));
    }
    assert!(
        reference_persisted,
        "non-secret reference was not persisted"
    );

    let connection = Connection::open(database.file_path()).expect("inspect history");
    let mut statement = connection
        .prepare("SELECT event_type, summary, metadata_json FROM resource_history_events")
        .expect("history query");
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .expect("history rows");
    let mut history_count = 0;
    for row in rows {
        let (event_type, summary, metadata_json) = row.expect("history row");
        history_count += 1;
        assert!(!event_type.contains(&secret));
        assert!(!summary.contains(&secret));
        assert!(!metadata_json.contains(&secret));
    }
    assert_eq!(history_count, 3);
    drop(statement);
    drop(connection);

    let leaked_secret = format!("synthetic-label-secret-{}", Uuid::new_v4());
    let label_error = create_api_key(
        &database,
        &resource.id,
        &account.id,
        &key_input(&format!("Key {leaked_secret}"), None, &leaked_secret),
    )
    .expect_err("secret-bearing label");
    assert_eq!(label_error.code, AppErrorCode::InvalidApiKey);
    assert!(!label_error.message.contains(&leaked_secret));

    let secret_error = create_api_key(
        &database,
        &resource.id,
        &account.id,
        &key_input("Blank secret", None, "   "),
    )
    .expect_err("blank secret");
    assert_eq!(secret_error.code, AppErrorCode::InvalidApiKey);
    assert!(!secret_error.message.contains(&secret));

    // Explicit test cleanup proves the failure path is content-free. The application
    // never deletes credentials on read, archive, or failure.
    let reference = CredentialReference::parse_production(&stored_reference(&database, &key.id))
        .expect("production reference");
    delete_production_secret(&reference).expect("delete synthetic credential");
    let reveal_error = reveal_api_key(&database, &resource.id, &account.id, &key.id)
        .expect_err("missing credential");
    assert_eq!(reveal_error.code, AppErrorCode::CredentialNotFound);
    assert!(!reveal_error.message.contains(&secret));

    let notes_path = database.data_directory().join("notes.md");
    assert!(
        !notes_path.exists(),
        "API key actions must not create Markdown artifacts"
    );
}

#[cfg(windows)]
#[test]
fn api_key_summary_serialization_never_carries_the_secret() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database = open_database(directory.path());
    let _cleanup = CredentialCleanup {
        database: &database,
    };
    let resource = resource(&database, "Serialization resource");
    let account = account(&database, &resource.id, "Primary");
    let secret = format!("synthetic-serialization-{}", Uuid::new_v4());
    let key = create_api_key(
        &database,
        &resource.id,
        &account.id,
        &key_input("Serialization key", None, &secret),
    )
    .expect("create key");

    let summaries: Vec<ApiKeySummary> =
        list_api_keys(&database, &resource.id, &account.id).expect("list");
    let json = serde_json::to_string(&summaries).expect("serialize list");
    assert!(!json.contains(&secret));
    assert!(!json.contains("credentialReference"));
    assert!(json.contains("\"lastUsedAt\":null"));
    assert_eq!(summaries[0].id, key.id);
}
