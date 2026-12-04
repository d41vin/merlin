use std::fs;
use std::path::{Path, PathBuf};

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::resource_accounts::{
    ResourceAccountCreateInput, ResourceAccountService, ResourceAccountSummary,
};
use merlin::services::resource_attachments::{
    ResourceAttachmentImportOutcome, ResourceAttachmentOwnerType, ResourceAttachmentService,
    ResourceAttachmentState,
};
use merlin::services::resources::{ResourceCreateInput, ResourceService, ResourceSummary};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const SYNTHETIC_SECRET: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz012345";
const SYNTHETIC_PASSWORD: &str = "hunter2hunter2";

fn create_resource(database: &AppDatabase, name: &str) -> ResourceSummary {
    ResourceService::new(database)
        .create(&ResourceCreateInput {
            name: name.to_owned(),
            description: String::new(),
            category: "llm_api".to_owned(),
            ownership: "owned".to_owned(),
            product_info: String::new(),
            source_url: None,
        })
        .expect("create resource")
        .resource
}

fn create_account(
    database: &AppDatabase,
    resource_id: &str,
    label: &str,
) -> ResourceAccountSummary {
    ResourceAccountService::new(database)
        .create(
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

fn write_source(directory: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = directory.join(name);
    fs::write(&path, bytes).expect("write attachment source");
    path
}

fn resource_payload_directory(database: &AppDatabase, resource_id: &str) -> PathBuf {
    database
        .data_directory()
        .join("resource-store")
        .join(resource_id)
        .join("attachments")
}

fn payload_files(database: &AppDatabase, resource_id: &str) -> Vec<PathBuf> {
    let directory = resource_payload_directory(database, resource_id);
    if !directory.is_dir() {
        return Vec::new();
    }
    fs::read_dir(directory)
        .expect("read attachment directory")
        .map(|entry| entry.expect("attachment entry").path())
        .filter(|path| path.is_file())
        .collect()
}

fn import_ok(
    service: &ResourceAttachmentService<'_>,
    resource_id: &str,
    account_id: Option<&str>,
    source: &Path,
    display_name: Option<&str>,
) -> String {
    match service
        .import(
            resource_id,
            account_id,
            source.to_str().expect("source path"),
            display_name,
            true,
        )
        .expect("import resource attachment")
    {
        ResourceAttachmentImportOutcome::Imported { attachment, .. } => attachment.id,
        ResourceAttachmentImportOutcome::Refused { findings, reasons } => {
            panic!("unexpected refusal: {findings:?} {reasons:?}")
        }
    }
}

fn database_text_dump(database: &AppDatabase) -> String {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let mut dump = String::new();
    for table in [
        "attachments",
        "attachment_owner_references",
        "attachment_security_events",
    ] {
        let mut statement = connection
            .prepare(&format!("SELECT * FROM {table}"))
            .expect("prepare table dump");
        let column_count = statement.column_count();
        let mut rows = statement.query([]).expect("query table dump");
        while let Some(row) = rows.next().expect("table row") {
            for index in 0..column_count {
                if let Ok(value) = row.get::<_, String>(index) {
                    dump.push_str(&value);
                }
                if let Ok(value) = row.get::<_, i64>(index) {
                    dump.push_str(&value.to_string());
                }
            }
        }
    }
    dump
}

fn file_bytes(path: &Path) -> Vec<u8> {
    if path.is_file() {
        fs::read(path).expect("read file")
    } else {
        Vec::new()
    }
}

fn assert_secret_absent(everywhere: &[u8]) {
    let text = String::from_utf8_lossy(everywhere);
    assert!(!text.contains(SYNTHETIC_SECRET));
    assert!(!text.contains(SYNTHETIC_PASSWORD));
}

#[test]
fn v24_database_upgrades_to_v25_preserving_project_attachments() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V24 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(24))
            .run(&mut connection)
            .expect("apply migrations through V24");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES ('project-v25', 'Project', '', 'active', '2026-12-01T00:00:00Z', \
                         '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert project");
        connection
            .execute(
                "INSERT INTO attachments (\
                    id, project_id, classification, display_name, storage_reference, \
                    content_hash, size_bytes, media_type, encryption_format, encryption_context, \
                    status, created_at, removed_at\
                 ) VALUES ('attachment-v25', 'project-v25', 'private', 'Evidence', \
                    'attachments/payload.mlatt', 'abcd', 12, 'image/png', 'mlattch1', \
                    'attachment-payload:v1:payload', 'available', '2026-12-01T00:00:00Z', NULL)",
                [],
            )
            .expect("insert attachment");
        connection
            .execute(
                "INSERT INTO attachment_references (\
                    id, project_id, attachment_id, document_path, created_at\
                 ) VALUES ('reference-v25', 'project-v25', 'attachment-v25', 'guide.md', \
                    '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert reference");
        connection
            .execute(
                "INSERT INTO attachment_derivatives (\
                    id, project_id, attachment_id, derivative_kind, storage_reference, \
                    content_hash, size_bytes, media_type, encryption_format, encryption_context, \
                    created_at\
                 ) VALUES ('derivative-v25', 'project-v25', 'attachment-v25', 'preview', \
                    'previews/preview.mlatt', 'abcd', 4, 'image/png', 'mlattch1', \
                    'attachment-derivative:v1:preview', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert derivative");
        connection
            .execute(
                "INSERT INTO attachment_security_events (\
                    id, project_id, attachment_id, event_kind, categories, detail, created_at\
                 ) VALUES ('event-v25', 'project-v25', NULL, 'import_refused', 'api_key', \
                    'import_refused', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert security event");
    }

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("upgrade database");
    drop(database);

    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 25);
    let (owner_type, owner_id, classification, storage_reference): (
        String,
        String,
        String,
        String,
    ) = connection
        .query_row(
            "SELECT owner_type, owner_id, classification, storage_reference \
                 FROM attachments WHERE id = 'attachment-v25'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("migrated attachment");
    assert_eq!(owner_type, "project");
    assert_eq!(owner_id, "project-v25");
    assert_eq!(classification, "private");
    assert_eq!(storage_reference, "attachments/payload.mlatt");
    let references: i64 = connection
        .query_row(
            "SELECT count(*) FROM attachment_references WHERE attachment_id = 'attachment-v25'",
            [],
            |row| row.get(0),
        )
        .expect("references");
    assert_eq!(references, 1);
    let derivatives: i64 = connection
        .query_row(
            "SELECT count(*) FROM attachment_derivatives WHERE attachment_id = 'attachment-v25'",
            [],
            |row| row.get(0),
        )
        .expect("derivatives");
    assert_eq!(derivatives, 1);
    let owner_references: i64 = connection
        .query_row(
            "SELECT count(*) FROM attachment_owner_references WHERE attachment_id = 'attachment-v25'",
            [],
            |row| row.get(0),
        )
        .expect("owner references");
    assert_eq!(owner_references, 1);
    let (event_owner_type, event_owner_id): (String, String) = connection
        .query_row(
            "SELECT owner_type, owner_id FROM attachment_security_events WHERE id = 'event-v25'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("security event");
    assert_eq!(event_owner_type, "project");
    assert_eq!(event_owner_id, "project-v25");
}

#[test]
fn resource_and_account_attachments_encrypt_round_trip_and_survive_restart() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "OpenAI API");
    let account = create_account(&database, &resource.id, "Primary account");
    let plaintext = b"\x89PNG\r\n\x1a\nRESOURCE-ATTACHMENT-PLAINTEXT-MARKER";
    let source = write_source(directory.path(), "evidence.png", plaintext);
    let service = ResourceAttachmentService::new(&database);

    let attachment_id = import_ok(
        &service,
        &resource.id,
        None,
        &source,
        Some("Provider evidence"),
    );
    let payloads = payload_files(&database, &resource.id);
    assert_eq!(payloads.len(), 1);
    let stored = fs::read(&payloads[0]).expect("read managed payload");
    assert!(stored.starts_with(b"MLATTCH1"));
    assert!(
        !stored
            .windows(plaintext.len())
            .any(|window| window == plaintext),
        "plaintext attachment bytes must not exist in the managed payload"
    );
    let content = service
        .read(&resource.id, None, &attachment_id)
        .expect("read resource attachment");
    assert_eq!(content.bytes, plaintext);
    assert_eq!(content.media_type, "image/png");

    let account_bytes = b"account evidence bytes";
    let account_source = write_source(directory.path(), "account.txt", account_bytes);
    let account_attachment_id = import_ok(
        &service,
        &resource.id,
        Some(&account.id),
        &account_source,
        Some("Account evidence"),
    );
    let account_list = service
        .list(&resource.id, Some(&account.id))
        .expect("list account attachments");
    assert_eq!(account_list.len(), 1);
    assert!(account_list[0].owned_here);
    assert_eq!(
        account_list[0].references[0].owner_type,
        ResourceAttachmentOwnerType::Account
    );
    assert_eq!(
        service
            .read(&resource.id, Some(&account.id), &account_attachment_id)
            .expect("read account attachment")
            .bytes,
        account_bytes
    );
    assert!(service
        .list(&resource.id, None)
        .expect("list resource attachments")
        .iter()
        .all(|attachment| attachment.id != account_attachment_id));

    drop(database);
    let reopened = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened_service = ResourceAttachmentService::new(&reopened);
    assert_eq!(
        reopened_service
            .read(&resource.id, None, &attachment_id)
            .expect("read resource attachment after restart")
            .bytes,
        plaintext
    );
    assert_eq!(
        reopened_service
            .read(&resource.id, Some(&account.id), &account_attachment_id)
            .expect("read account attachment after restart")
            .bytes,
        account_bytes
    );
    let listed = reopened_service
        .list(&resource.id, None)
        .expect("list after restart");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].state, ResourceAttachmentState::Available);
    assert!(listed[0].encrypted);
}

#[test]
fn shared_references_are_metadata_links_and_removing_one_keeps_the_payload() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let first = create_resource(&database, "First resource");
    let second = create_resource(&database, "Second resource");
    let account = create_account(&database, &second.id, "Second account");
    let bytes = b"shared reference payload";
    let source = write_source(directory.path(), "shared.txt", bytes);
    let service = ResourceAttachmentService::new(&database);

    let attachment_id = import_ok(&service, &first.id, None, &source, Some("Shared"));
    assert_eq!(payload_files(&database, &first.id).len(), 1);
    assert!(service
        .list(&second.id, None)
        .expect("second resource list")
        .is_empty());

    let added = service
        .add_reference(&second.id, None, &attachment_id)
        .expect("reference from second resource");
    assert!(added.changed);
    assert_eq!(added.reference_count, 2);
    let duplicate = service
        .add_reference(&second.id, None, &attachment_id)
        .expect("repeat reference");
    assert!(!duplicate.changed);
    assert_eq!(duplicate.reference_count, 2);
    let account_added = service
        .add_reference(&second.id, Some(&account.id), &attachment_id)
        .expect("reference from account");
    assert_eq!(account_added.reference_count, 3);

    let listed = service
        .list(&second.id, None)
        .expect("second resource list");
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].owned_here);
    assert_eq!(listed[0].reference_count, 3);
    assert_eq!(listed[0].references.len(), 3);
    assert!(listed[0]
        .references
        .iter()
        .any(|reference| reference.owner_type == ResourceAttachmentOwnerType::Account));
    let candidates = service
        .share_candidates(&second.id, None)
        .expect("share candidates");
    assert!(candidates
        .iter()
        .all(|candidate| candidate.id != attachment_id));

    let removed_origin = service
        .remove_reference(&first.id, None, &attachment_id)
        .expect("remove origin reference while another record references it");
    assert!(removed_origin.changed);
    assert_eq!(removed_origin.reference_count, 2);
    assert!(service
        .list(&first.id, None)
        .expect("origin list")
        .is_empty());
    assert_eq!(payload_files(&database, &first.id).len(), 1);
    assert_eq!(
        service
            .read(&second.id, None, &attachment_id)
            .expect("second resource still reads the payload")
            .bytes,
        bytes
    );
    assert_eq!(
        service
            .read(&second.id, Some(&account.id), &attachment_id)
            .expect("account still reads the payload")
            .bytes,
        bytes
    );

    let removed_second = service
        .remove_reference(&second.id, None, &attachment_id)
        .expect("remove the second resource reference");
    assert!(removed_second.changed);
    assert_eq!(removed_second.reference_count, 1);
    let last_error = service
        .remove_reference(&second.id, Some(&account.id), &attachment_id)
        .expect_err("the last reference cannot be removed in this milestone");
    assert_eq!(last_error.code, AppErrorCode::Attachment);
    assert_eq!(payload_files(&database, &first.id).len(), 1);
}

#[test]
fn import_requires_redaction_and_refuses_synthetic_secrets_without_a_trace() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "Secret refusal resource");
    let source = directory.path().join("evidence.txt");
    fs::write(
        &source,
        format!("api key: {SYNTHETIC_SECRET}\npassword: {SYNTHETIC_PASSWORD}\n"),
    )
    .expect("write source");
    let service = ResourceAttachmentService::new(&database);
    let source_path = source.to_str().expect("source path");

    let confirmation_error = service
        .import(&resource.id, None, source_path, None, false)
        .expect_err("redaction must be confirmed");
    assert_eq!(confirmation_error.code, AppErrorCode::SensitiveData);
    assert!(!confirmation_error.message.contains(SYNTHETIC_SECRET));
    assert!(payload_files(&database, &resource.id).is_empty());

    let outcome = service
        .import(&resource.id, None, source_path, Some("Evidence"), true)
        .expect("detection outcome");
    let ResourceAttachmentImportOutcome::Refused { findings, reasons } = outcome else {
        panic!("a detected secret must be refused");
    };
    assert_eq!(findings.len(), 2);
    assert!(reasons.iter().any(|reason| reason.contains("API key")));
    assert!(reasons.iter().any(|reason| reason.contains("password")));
    assert!(!reasons.join(" ").contains(SYNTHETIC_SECRET));
    assert!(!reasons.join(" ").contains(SYNTHETIC_PASSWORD));
    assert!(payload_files(&database, &resource.id).is_empty());
    assert!(service
        .list(&resource.id, None)
        .expect("list attachments")
        .is_empty());

    let audit: (String, String, String, String) = {
        let connection = Connection::open(database.file_path()).expect("inspect audit");
        connection
            .query_row(
                "SELECT owner_type, owner_id, event_kind, categories \
                 FROM attachment_security_events",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("audit row")
    };
    assert_eq!(audit.0, "resource");
    assert_eq!(audit.1, resource.id);
    assert_eq!(audit.2, "import_refused");
    assert_eq!(audit.3, "api_key,password");

    let dump = database_text_dump(&database).into_bytes();
    assert_secret_absent(&dump);
    assert_secret_absent(&file_bytes(database.file_path()));
    let wal_path = PathBuf::from(format!("{}-wal", database.file_path().display()));
    assert_secret_absent(&file_bytes(&wal_path));
}

#[test]
fn quarantine_blocks_preview_reference_and_export_and_purge_removes_active_copy() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "Quarantine resource");
    let other = create_resource(&database, "Other resource");
    let bytes = b"harmless evidence bytes";
    let source = write_source(directory.path(), "notes.txt", bytes);
    let service = ResourceAttachmentService::new(&database);
    let attachment_id = import_ok(&service, &resource.id, None, &source, Some("Notes"));
    assert_eq!(
        service
            .read(&resource.id, None, &attachment_id)
            .expect("preview before quarantine")
            .bytes,
        bytes
    );

    let quarantined = service
        .quarantine(&resource.id, None, &attachment_id)
        .expect("quarantine attachment");
    assert_eq!(
        quarantined.attachment.quarantine_state,
        merlin::services::docs_attachments::AttachmentQuarantineState::Quarantined
    );
    assert!(!quarantined.attachment.previewable);
    let export_directory = directory.path().join("exports");
    fs::create_dir(&export_directory).expect("export directory");
    for error in [
        service
            .read(&resource.id, None, &attachment_id)
            .expect_err("quarantined preview is blocked"),
        service
            .export(
                &resource.id,
                None,
                &attachment_id,
                export_directory.to_str().expect("export path"),
            )
            .expect_err("quarantined export is blocked"),
        service
            .add_reference(&other.id, None, &attachment_id)
            .expect_err("quarantined reference is blocked"),
    ] {
        assert_eq!(error.code, AppErrorCode::SensitiveData);
    }
    assert_eq!(
        fs::read_dir(&export_directory)
            .expect("list export directory")
            .count(),
        0,
        "no plaintext or staging material is left behind"
    );

    drop(database);
    let reopened = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened_service = ResourceAttachmentService::new(&reopened);
    assert_eq!(
        reopened_service
            .read(&resource.id, None, &attachment_id)
            .expect_err("quarantine persists")
            .code,
        AppErrorCode::SensitiveData
    );
    let purge = reopened_service
        .purge(&resource.id, None, &attachment_id)
        .expect("purge active managed copy");
    assert_eq!(purge.affected_attachments, 1);
    assert!(purge.payload_removed);
    assert!(purge.external_locations.is_empty());
    assert!(payload_files(&reopened, &resource.id).is_empty());
    let listed = reopened_service
        .list(&resource.id, None)
        .expect("list after purge");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].state, ResourceAttachmentState::Removed);
    assert_eq!(
        reopened_service
            .read(&resource.id, None, &attachment_id)
            .expect_err("purged attachment cannot be read")
            .code,
        AppErrorCode::Attachment
    );
}

#[test]
fn missing_and_tampered_payloads_fail_closed_without_plaintext_export() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "Failure resource");
    let source = write_source(directory.path(), "report.txt", b"report bytes");
    let service = ResourceAttachmentService::new(&database);
    let missing_id = import_ok(&service, &resource.id, None, &source, Some("Report"));
    let missing_payload = payload_files(&database, &resource.id)
        .pop()
        .expect("missing payload");
    fs::remove_file(&missing_payload).expect("simulate missing payload");
    assert_eq!(
        service
            .list(&resource.id, None)
            .expect("list missing payload")[0]
            .state,
        ResourceAttachmentState::Missing
    );
    let export_directory = directory.path().join("missing-exports");
    fs::create_dir(&export_directory).expect("export directory");
    assert_eq!(
        service
            .read(&resource.id, None, &missing_id)
            .expect_err("missing payload cannot be read")
            .code,
        AppErrorCode::Attachment
    );
    assert_eq!(
        service
            .export(
                &resource.id,
                None,
                &missing_id,
                export_directory.to_str().expect("export path"),
            )
            .expect_err("missing payload cannot be exported")
            .code,
        AppErrorCode::Attachment
    );
    assert_eq!(
        fs::read_dir(&export_directory)
            .expect("list export directory")
            .count(),
        0
    );

    let tampered_source = write_source(directory.path(), "tampered.txt", b"tampered bytes");
    let tampered_id = import_ok(
        &service,
        &resource.id,
        None,
        &tampered_source,
        Some("Tampered"),
    );
    let payload = payload_files(&database, &resource.id)
        .into_iter()
        .find(|path| path != &missing_payload)
        .expect("tampered payload");
    let mut bytes = fs::read(&payload).expect("read payload");
    let last = bytes.len() - 1;
    bytes[last] ^= 0x7f;
    fs::write(&payload, bytes).expect("tamper payload");
    assert_eq!(
        service
            .read(&resource.id, None, &tampered_id)
            .expect_err("tampered payload does not decrypt")
            .code,
        AppErrorCode::Crypto
    );
    let tampered_export_directory = directory.path().join("tampered-exports");
    fs::create_dir(&tampered_export_directory).expect("export directory");
    assert_eq!(
        service
            .export(
                &resource.id,
                None,
                &tampered_id,
                tampered_export_directory.to_str().expect("export path"),
            )
            .expect_err("tampered payload cannot export")
            .code,
        AppErrorCode::Crypto
    );
    assert_eq!(
        fs::read_dir(&tampered_export_directory)
            .expect("list export directory")
            .count(),
        0
    );
}

#[test]
fn path_traversal_storage_reference_cannot_escape_the_resource_store() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "Traversal resource");
    let outside = database.data_directory().join("outside.mlatt");
    fs::write(&outside, b"outside bytes that must survive").expect("write outside file");
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute(
                "INSERT INTO attachments (\
                    id, owner_type, owner_id, classification, display_name, storage_reference, \
                    content_hash, size_bytes, media_type, encryption_format, encryption_context, \
                    status, created_at\
                 ) VALUES ('traversal-attachment', 'resource', ?1, 'private', 'Traversal', \
                    '../../../outside.mlatt', 'abcd', 12, 'text/plain', 'mlattch1', \
                    'attachment-payload:v1:traversal', 'available', '2026-12-01T00:00:00Z')",
                params![resource.id],
            )
            .expect("insert traversal attachment");
        connection
            .execute(
                "INSERT INTO attachment_owner_references (\
                    id, attachment_id, owner_type, owner_id, created_at\
                 ) VALUES ('traversal-reference', 'traversal-attachment', 'resource', ?1, \
                    '2026-12-01T00:00:00Z')",
                params![resource.id],
            )
            .expect("insert owner reference");
    }
    let service = ResourceAttachmentService::new(&database);
    for error in [
        service
            .read(&resource.id, None, "traversal-attachment")
            .expect_err("path traversal is rejected"),
        service
            .export(
                &resource.id,
                None,
                "traversal-attachment",
                directory.path().to_str().expect("export path"),
            )
            .expect_err("path traversal export is rejected"),
    ] {
        assert!(
            matches!(
                error.code,
                AppErrorCode::PathOutsideRoot | AppErrorCode::Attachment
            ),
            "unexpected traversal error: {error:?}"
        );
    }
    service
        .quarantine(&resource.id, None, "traversal-attachment")
        .expect("quarantine traversal record without reading it");
    let purge = service
        .purge(&resource.id, None, "traversal-attachment")
        .expect("purge refuses to follow the traversal path");
    assert!(!purge.payload_removed);
    assert!(
        outside.is_file(),
        "purge must never delete a file outside the resource store"
    );
    assert_eq!(
        fs::read(&outside).expect("read outside"),
        b"outside bytes that must survive"
    );
}

#[test]
fn simulated_directory_failure_leaves_no_partial_attachment_or_database_row() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "Write failure resource");
    let store = database
        .data_directory()
        .join("resource-store")
        .join(&resource.id);
    fs::create_dir_all(&store).expect("create resource store");
    fs::write(store.join("attachments"), b"block the attachment directory")
        .expect("block attachment directory");
    let source = write_source(directory.path(), "failure.txt", b"failure bytes");
    let service = ResourceAttachmentService::new(&database);

    let error = service
        .import(
            &resource.id,
            None,
            source.to_str().expect("source path"),
            None,
            true,
        )
        .expect_err("a blocked directory must fail the import");
    assert!(
        matches!(
            error.code,
            AppErrorCode::PathOutsideRoot | AppErrorCode::Io | AppErrorCode::Attachment
        ),
        "unexpected write failure: {error:?}"
    );
    assert!(service
        .list(&resource.id, None)
        .expect("list attachments")
        .is_empty());
    assert_eq!(
        fs::read(store.join("attachments")).expect("read blocker"),
        b"block the attachment directory"
    );

    let connection = Connection::open(database.file_path()).expect("inspect database");
    let count: i64 = connection
        .query_row("SELECT count(*) FROM attachments", [], |row| row.get(0))
        .expect("attachment count");
    assert_eq!(count, 0);
}

#[test]
fn owner_resolution_rejects_unknown_accounts_and_cross_resource_owner_use() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let resource = create_resource(&database, "Owner resource");
    let other = create_resource(&database, "Other owner resource");
    let account = create_account(&database, &resource.id, "Owner account");
    let source = write_source(directory.path(), "owner.txt", b"owner bytes");
    let service = ResourceAttachmentService::new(&database);
    let attachment_id = import_ok(
        &service,
        &resource.id,
        Some(&account.id),
        &source,
        Some("Owner evidence"),
    );

    let unknown_account = service
        .list(&resource.id, Some("00000000-0000-0000-0000-000000000000"))
        .expect_err("unknown account is rejected");
    assert_eq!(unknown_account.code, AppErrorCode::Attachment);
    let wrong_resource = service
        .read(&other.id, None, &attachment_id)
        .expect_err("another resource has no implicit access");
    assert_eq!(wrong_resource.code, AppErrorCode::Attachment);
    let wrong_account = service
        .read(&other.id, Some(&account.id), &attachment_id)
        .expect_err("an account id must belong to the requested resource");
    assert_eq!(wrong_account.code, AppErrorCode::Attachment);
}
