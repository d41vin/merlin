use std::fs;
use std::path::{Path, PathBuf};

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::filesystem::hash::sha256_bytes;
use merlin::services::resource_accounts::{
    ResourceAccountCreateInput, ResourceAccountService, ResourceAccountSummary,
};
use merlin::services::resource_attachments::{
    ResourceAttachmentImportOutcome, ResourceAttachmentReplaceOutcome, ResourceAttachmentService,
    ResourceAttachmentState, MAX_ATTACHMENT_REVISIONS,
};
use merlin::services::resource_lifecycle::ResourceLifecycleService;
use merlin::services::resources::{ResourceCreateInput, ResourceService, ResourceSummary};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const SYNTHETIC_SECRET: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz012345";
const PLAINTEXT_MARKER: &str = "MANAGED-PLAINTEXT-MARKER-42";

fn open(directory: &Path) -> AppDatabase {
    AppDatabase::open_in_data_dir(directory).expect("open application database")
}

fn migration_count(database: &AppDatabase) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations")
}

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

fn replace_ok(
    service: &ResourceAttachmentService<'_>,
    resource_id: &str,
    account_id: Option<&str>,
    attachment_id: &str,
    source: &Path,
) -> bool {
    match service
        .replace(
            resource_id,
            account_id,
            attachment_id,
            source.to_str().expect("source path"),
            true,
        )
        .expect("replace resource attachment")
    {
        ResourceAttachmentReplaceOutcome::Replaced {
            revision_created, ..
        } => revision_created,
        ResourceAttachmentReplaceOutcome::Refused { findings, reasons } => {
            panic!("unexpected replacement refusal: {findings:?} {reasons:?}")
        }
    }
}

fn resource_store_root(database: &AppDatabase, resource_id: &str) -> PathBuf {
    database
        .data_directory()
        .join("resource-store")
        .join(resource_id)
}

fn collect_files(root: &Path, found: &mut Vec<PathBuf>) {
    if !root.is_dir() {
        return;
    }
    for entry in fs::read_dir(root).expect("read store directory") {
        let path = entry.expect("store directory entry").path();
        if path.is_dir() {
            collect_files(&path, found);
        } else if path.is_file() {
            found.push(path);
        }
    }
}

fn store_files(database: &AppDatabase, resource_id: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(&resource_store_root(database, resource_id), &mut files);
    files
}

fn assert_encrypted_store(database: &AppDatabase, resource_id: &str, markers: &[&[u8]]) {
    let files = store_files(database, resource_id);
    assert!(!files.is_empty());
    for path in files {
        let bytes = fs::read(&path).expect("read managed file");
        assert!(
            bytes.starts_with(b"MLATTCH1"),
            "{} is not an MLATTCH1 envelope",
            path.display()
        );
        for marker in markers {
            assert!(
                !bytes.windows(marker.len()).any(|window| window == *marker),
                "plaintext marker found in {}",
                path.display()
            );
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
        "attachment_revisions",
        "attachment_trash",
        "attachment_exports",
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

fn backdate_trash(database: &AppDatabase, trash_id: &str, days: i64) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let trashed_at = (time::OffsetDateTime::now_utc() - time::Duration::days(days))
        .format(&time::format_description::well_known::Rfc3339)
        .expect("format timestamp");
    connection
        .execute(
            "UPDATE attachment_trash SET trashed_at = ?2 WHERE id = ?1",
            params![trash_id, trashed_at],
        )
        .expect("backdate trash");
}

fn backdate_resource_archive(database: &AppDatabase, resource_id: &str) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let archived_at = (time::OffsetDateTime::now_utc() - time::Duration::days(31))
        .format(&time::format_description::well_known::Rfc3339)
        .expect("format timestamp");
    connection
        .execute(
            "UPDATE resources SET archived_at = ?2 WHERE id = ?1",
            params![resource_id, archived_at],
        )
        .expect("backdate resource archive");
}

fn backdate_account_archive(database: &AppDatabase, account_id: &str) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let archived_at = (time::OffsetDateTime::now_utc() - time::Duration::days(31))
        .format(&time::format_description::well_known::Rfc3339)
        .expect("format timestamp");
    connection
        .execute(
            "UPDATE resource_accounts SET archived_at = ?2 WHERE id = ?1",
            params![account_id, archived_at],
        )
        .expect("backdate account archive");
}

fn revision_rows(database: &AppDatabase, attachment_id: &str) -> Vec<(String, String)> {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let mut statement = connection
        .prepare(
            "SELECT content_hash, storage_reference FROM attachment_revisions \
             WHERE attachment_id = ?1 ORDER BY created_at DESC, id DESC",
        )
        .expect("prepare revision query");
    let rows = statement
        .query_map(params![attachment_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("query revisions");
    rows.map(|row| row.expect("revision row")).collect()
}

fn attachment_status(database: &AppDatabase, attachment_id: &str) -> (String, Option<String>) {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    connection
        .query_row(
            "SELECT status, purged_at FROM attachments WHERE id = ?1",
            params![attachment_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("attachment status")
}

#[test]
fn v25_database_upgrades_to_v26_with_new_metadata_tables() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V25 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(25))
            .run(&mut connection)
            .expect("apply migrations through V25");
        connection
            .execute(
                "INSERT INTO attachments (\
                    id, owner_type, owner_id, classification, display_name, storage_reference, \
                    content_hash, size_bytes, media_type, encryption_format, encryption_context, \
                    status, created_at\
                 ) VALUES ('attachment-v26', 'resource', \
                    '00000000-0000-0000-0000-000000000001', 'private', 'Evidence', \
                    'attachments/payload.mlatt', 'abcd', 12, 'image/png', 'mlattch1', \
                    'attachment-payload:v1:payload', 'available', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert V25 attachment");
        connection
            .execute(
                "INSERT INTO attachment_owner_references (\
                    id, attachment_id, owner_type, owner_id, created_at\
                 ) VALUES ('reference-v26', 'attachment-v26', 'resource', \
                    '00000000-0000-0000-0000-000000000001', '2026-12-01T00:00:00Z')",
                [],
            )
            .expect("insert V25 owner reference");
    }

    let database = open(directory.path());
    assert_eq!(migration_count(&database), 26);
    let connection = Connection::open(database.file_path()).expect("inspect upgraded database");
    let attachment_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM attachments WHERE id = 'attachment-v26'",
            [],
            |row| row.get(0),
        )
        .expect("attachment count");
    assert_eq!(attachment_count, 1);
    for table in [
        "attachment_revisions",
        "attachment_trash",
        "attachment_exports",
    ] {
        let count: i64 = connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .expect("new table query");
        assert_eq!(count, 0, "{table} must start empty");
    }
}

#[test]
fn replace_creates_deduplicated_bounded_encrypted_revisions_and_survives_restart() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Revision resource");
    let service = ResourceAttachmentService::new(&database);
    let first = format!("first-{PLAINTEXT_MARKER}");
    let source = write_source(directory.path(), "first.txt", first.as_bytes());
    let attachment_id = import_ok(&service, &resource.id, None, &source, Some("Evidence"));

    let second = b"second-version-bytes".to_vec();
    let second_source = write_source(directory.path(), "second.txt", &second);
    assert!(replace_ok(
        &service,
        &resource.id,
        None,
        &attachment_id,
        &second_source
    ));
    assert_eq!(revision_rows(&database, &attachment_id).len(), 1);
    assert_eq!(
        revision_rows(&database, &attachment_id)[0].0,
        sha256_bytes(first.as_bytes())
    );
    assert_eq!(store_files(&database, &resource.id).len(), 2);
    assert_encrypted_store(
        &database,
        &resource.id,
        &[PLAINTEXT_MARKER.as_bytes(), b"second-version-bytes"],
    );

    let third = b"third-version-bytes".to_vec();
    let third_source = write_source(directory.path(), "third.txt", &third);
    replace_ok(&service, &resource.id, None, &attachment_id, &third_source);
    let second_source_again = write_source(directory.path(), "second-again.txt", &second);
    assert!(replace_ok(
        &service,
        &resource.id,
        None,
        &attachment_id,
        &second_source_again
    ));
    let first_source_again = write_source(directory.path(), "first-again.txt", first.as_bytes());
    assert!(!replace_ok(
        &service,
        &resource.id,
        None,
        &attachment_id,
        &first_source_again
    ));
    let hashes: Vec<String> = revision_rows(&database, &attachment_id)
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(
        hashes.len(),
        3,
        "revisions must be content-hash deduplicated"
    );
    let unique: std::collections::HashSet<_> = hashes.iter().collect();
    assert_eq!(unique.len(), 3);

    let refused_source = write_source(
        directory.path(),
        "secret.txt",
        format!("api key: {SYNTHETIC_SECRET}").as_bytes(),
    );
    match service
        .replace(
            &resource.id,
            None,
            &attachment_id,
            refused_source.to_str().expect("source path"),
            true,
        )
        .expect("replacement detection outcome")
    {
        ResourceAttachmentReplaceOutcome::Refused { reasons, .. } => {
            assert!(!reasons.join(" ").contains(SYNTHETIC_SECRET));
        }
        ResourceAttachmentReplaceOutcome::Replaced { .. } => {
            panic!("a synthetic secret replacement must be refused")
        }
    }
    assert_eq!(revision_rows(&database, &attachment_id).len(), 3);

    for index in 0..40 {
        let bytes = format!("bounded-version-{index}-{PLAINTEXT_MARKER}");
        let source = write_source(
            directory.path(),
            &format!("bounded-{index}.txt"),
            bytes.as_bytes(),
        );
        replace_ok(&service, &resource.id, None, &attachment_id, &source);
    }
    assert_eq!(
        revision_rows(&database, &attachment_id).len(),
        MAX_ATTACHMENT_REVISIONS
    );
    assert_eq!(
        store_files(&database, &resource.id)
            .iter()
            .filter(|path| path.parent().expect("parent").ends_with("revisions"))
            .count(),
        MAX_ATTACHMENT_REVISIONS
    );
    let dropped = database_text_dump(&database);
    assert!(!dropped.contains(SYNTHETIC_SECRET));
    assert!(!dropped.contains(PLAINTEXT_MARKER));

    drop(database);
    let reopened = open(directory.path());
    let reopened_service = ResourceAttachmentService::new(&reopened);
    assert_eq!(
        reopened_service
            .read(&resource.id, None, &attachment_id)
            .expect("read active attachment after restart")
            .bytes,
        format!("bounded-version-39-{PLAINTEXT_MARKER}").as_bytes()
    );
    assert_eq!(
        reopened_service
            .list_revisions(&resource.id, None, &attachment_id)
            .expect("list revisions after restart")
            .len(),
        MAX_ATTACHMENT_REVISIONS
    );
    assert_encrypted_store(&reopened, &resource.id, &[PLAINTEXT_MARKER.as_bytes()]);
}

#[test]
fn revision_restore_swaps_active_content_and_keeps_encrypted_history() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Restore resource");
    let service = ResourceAttachmentService::new(&database);
    let first = format!("restore-first-{PLAINTEXT_MARKER}");
    let second = b"restore-second-bytes".to_vec();
    let first_source = write_source(directory.path(), "first.txt", first.as_bytes());
    let second_source = write_source(directory.path(), "second.txt", &second);
    let attachment_id = import_ok(
        &service,
        &resource.id,
        None,
        &first_source,
        Some("Evidence"),
    );
    replace_ok(&service, &resource.id, None, &attachment_id, &second_source);

    let revisions = service
        .list_revisions(&resource.id, None, &attachment_id)
        .expect("list revisions");
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].content_hash, sha256_bytes(first.as_bytes()));
    let restored = service
        .restore_revision(&resource.id, None, &attachment_id, &revisions[0].id)
        .expect("restore revision");
    assert_eq!(
        restored.attachment.content_hash,
        sha256_bytes(first.as_bytes())
    );
    assert_eq!(
        service
            .read(&resource.id, None, &attachment_id)
            .expect("read restored active content")
            .bytes,
        first.as_bytes()
    );
    let history = service
        .list_revisions(&resource.id, None, &attachment_id)
        .expect("list history after restore");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].content_hash, sha256_bytes(&second));
    assert_encrypted_store(
        &database,
        &resource.id,
        &[PLAINTEXT_MARKER.as_bytes(), b"restore-second-bytes"],
    );
}

#[test]
fn trash_restore_and_purge_enforce_the_thirty_day_window_without_background_deletion() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Trash resource");
    let service = ResourceAttachmentService::new(&database);
    let first = format!("trash-first-{PLAINTEXT_MARKER}");
    let second = b"trash-second-bytes".to_vec();
    let first_source = write_source(directory.path(), "first.txt", first.as_bytes());
    let second_source = write_source(directory.path(), "second.txt", &second);
    let attachment_id = import_ok(
        &service,
        &resource.id,
        None,
        &first_source,
        Some("Evidence"),
    );
    replace_ok(&service, &resource.id, None, &attachment_id, &second_source);

    let trashed = service
        .trash(&resource.id, None, &attachment_id, true)
        .expect("move attachment to Trash");
    assert!(!trashed.purge_after.is_empty());
    assert!(service
        .list(&resource.id, None)
        .expect("active list after trash")
        .is_empty());
    let trash_entries = service.list_trash(&resource.id).expect("list Trash");
    assert_eq!(trash_entries.len(), 1);
    assert!(trash_entries[0].restore_eligible);
    assert!(!trash_entries[0].purge_eligible);
    assert_eq!(trash_entries[0].revision_count, 1);
    assert_eq!(store_files(&database, &resource.id).len(), 2);
    assert_encrypted_store(
        &database,
        &resource.id,
        &[PLAINTEXT_MARKER.as_bytes(), b"trash-second-bytes"],
    );

    drop(database);
    let reopened = open(directory.path());
    let reopened_service = ResourceAttachmentService::new(&reopened);
    assert_eq!(
        reopened_service
            .list_trash(&resource.id)
            .expect("Trash after restart")
            .len(),
        1
    );
    assert_eq!(
        reopened_service
            .purge_trash(&trashed.trash_id, false)
            .expect_err("confirmation is required")
            .code,
        AppErrorCode::Attachment
    );
    assert_eq!(
        reopened_service
            .purge_trash(&trashed.trash_id, true)
            .expect_err("the recovery window has not elapsed")
            .code,
        AppErrorCode::Attachment
    );
    let restored = reopened_service
        .restore_trash(&trashed.trash_id)
        .expect("restore within the window");
    assert_eq!(
        restored.attachment.state,
        ResourceAttachmentState::Available
    );
    assert_eq!(
        reopened_service
            .read(&resource.id, None, &attachment_id)
            .expect("read after restore")
            .bytes,
        second
    );
    assert!(reopened_service
        .list_trash(&resource.id)
        .expect("empty Trash")
        .is_empty());

    let second_trash = reopened_service
        .trash(&resource.id, None, &attachment_id, true)
        .expect("trash again");
    backdate_trash(&reopened, &second_trash.trash_id, 31);
    let older = reopened_service
        .list_trash(&resource.id)
        .expect("list old Trash");
    assert!(older[0].purge_eligible);
    assert!(!older[0].restore_eligible);
    assert_eq!(
        store_files(&reopened, &resource.id).len(),
        2,
        "a past-window entry remains until an explicit purge"
    );
    assert_eq!(
        reopened_service
            .restore_trash(&second_trash.trash_id)
            .expect_err("restore is refused after the window")
            .code,
        AppErrorCode::Attachment
    );
    let purge = reopened_service
        .purge_trash(&second_trash.trash_id, true)
        .expect("purge after the window");
    assert!(purge.payload_removed);
    assert_eq!(purge.revisions_removed, 1);
    assert_eq!(purge.trash_entries_removed, 1);
    assert!(store_files(&reopened, &resource.id).is_empty());
    assert!(reopened_service
        .list_trash(&resource.id)
        .expect("Trash after purge")
        .is_empty());
    let (status, purged_at) = attachment_status(&reopened, &attachment_id);
    assert_eq!(status, "removed");
    assert!(purged_at.is_some());
}

#[test]
fn export_records_completed_copies_and_purge_removes_pending_staging_only() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Export resource");
    let service = ResourceAttachmentService::new(&database);
    let exported_bytes = format!("exported-{PLAINTEXT_MARKER}").into_bytes();
    let revision_bytes = b"export-revision-bytes".to_vec();
    let source = write_source(directory.path(), "export.txt", &exported_bytes);
    let revision_source = write_source(directory.path(), "revision.txt", &revision_bytes);
    let attachment_id = import_ok(&service, &resource.id, None, &source, Some("Exported"));
    replace_ok(
        &service,
        &resource.id,
        None,
        &attachment_id,
        &revision_source,
    );

    let export_directory = directory.path().join("completed-exports");
    fs::create_dir(&export_directory).expect("create export directory");
    let export = service
        .export(
            &resource.id,
            None,
            &attachment_id,
            export_directory.to_str().expect("export path"),
        )
        .expect("export completed copy");
    assert_eq!(
        fs::read(&export.export_path).expect("exported file"),
        revision_bytes
    );

    let staging_directory = directory.path().join("pending-staging");
    fs::create_dir(&staging_directory).expect("create staging directory");
    let staging_path =
        staging_directory.join(format!(".merlin-export-{}.part", uuid::Uuid::new_v4()));
    fs::write(&staging_path, format!("pending-{PLAINTEXT_MARKER}")).expect("write staging");
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute(
                "INSERT INTO attachment_exports (\
                    id, attachment_id, status, staging_path, export_path, content_hash, created_at\
                 ) VALUES ('pending-export', ?1, 'pending', ?2, ?3, 'abcd', \
                    '2026-12-05T00:00:00Z')",
                params![
                    attachment_id,
                    staging_path.to_string_lossy(),
                    export_directory
                        .join("pending-never-completed.txt")
                        .to_string_lossy()
                ],
            )
            .expect("insert pending export row");
    }

    service
        .quarantine(&resource.id, None, &attachment_id)
        .expect("quarantine attachment");
    let purge = service
        .purge(&resource.id, None, &attachment_id)
        .expect("purge every managed class");
    assert!(purge.payload_removed);
    assert_eq!(purge.revisions_removed, 1);
    assert_eq!(purge.pending_exports_removed, 1);
    assert_eq!(purge.external_locations, vec![export.export_path.clone()]);
    assert!(
        !staging_path.exists(),
        "pending staging plaintext must be removed"
    );
    assert_eq!(
        fs::read(&export.export_path).expect("completed export remains untouched"),
        revision_bytes,
        "a completed external export is reported, never recalled or modified"
    );
    assert!(store_files(&database, &resource.id).is_empty());
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let export_rows: i64 = connection
        .query_row("SELECT count(*) FROM attachment_exports", [], |row| {
            row.get(0)
        })
        .expect("export row count");
    assert_eq!(export_rows, 0);
}

#[test]
fn failed_export_completion_removes_the_partial_plaintext_copy() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Failed export resource");
    let service = ResourceAttachmentService::new(&database);
    let source = write_source(directory.path(), "export.txt", b"completion failure bytes");
    let attachment_id = import_ok(&service, &resource.id, None, &source, Some("Export"));
    let export_directory = directory.path().join("failed-exports");
    fs::create_dir(&export_directory).expect("create export directory");
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute(
                "CREATE TRIGGER fail_export_completion BEFORE UPDATE ON attachment_exports \
                 WHEN NEW.status = 'completed' \
                 BEGIN SELECT RAISE(ABORT, 'simulated export completion failure'); END",
                [],
            )
            .expect("install export completion trigger");
    }
    let error = service
        .export(
            &resource.id,
            None,
            &attachment_id,
            export_directory.to_str().expect("export path"),
        )
        .expect_err("completion metadata failure must fail the export");
    assert!(!error.message.contains("completion failure bytes"));
    assert_eq!(
        fs::read_dir(&export_directory)
            .expect("list export directory")
            .count(),
        0,
        "a failed completion must remove the published plaintext copy and staging file"
    );
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let exports: i64 = connection
        .query_row("SELECT count(*) FROM attachment_exports", [], |row| {
            row.get(0)
        })
        .expect("export count");
    assert_eq!(exports, 0);
    connection
        .execute("DROP TRIGGER fail_export_completion", [])
        .expect("drop trigger");
    drop(connection);
    let export = service
        .export(
            &resource.id,
            None,
            &attachment_id,
            export_directory.to_str().expect("export path"),
        )
        .expect("export succeeds after metadata is available");
    assert_eq!(
        fs::read(&export.export_path).expect("read export"),
        b"completion failure bytes"
    );
}

#[test]
fn direct_purge_includes_sibling_row_revisions_and_exports() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Sibling purge resource");
    let service = ResourceAttachmentService::new(&database);
    let first = b"sibling-first-bytes".to_vec();
    let second = b"sibling-second-bytes".to_vec();
    let first_source = write_source(directory.path(), "first.txt", &first);
    let second_source = write_source(directory.path(), "second.txt", &second);
    let first_row = import_ok(&service, &resource.id, None, &first_source, Some("First"));
    replace_ok(&service, &resource.id, None, &first_row, &second_source);
    let second_row = match service
        .import(
            &resource.id,
            None,
            second_source.to_str().expect("source path"),
            Some("Deduplicated"),
            true,
        )
        .expect("deduplicated import")
    {
        ResourceAttachmentImportOutcome::Imported {
            attachment,
            deduplicated,
        } => {
            assert!(deduplicated);
            attachment.id
        }
        ResourceAttachmentImportOutcome::Refused { .. } => panic!("unexpected refusal"),
    };
    let export_directory = directory.path().join("sibling-exports");
    fs::create_dir(&export_directory).expect("create export directory");
    let export = service
        .export(
            &resource.id,
            None,
            &first_row,
            export_directory.to_str().expect("export path"),
        )
        .expect("export from the first row");

    service
        .quarantine(&resource.id, None, &second_row)
        .expect("quarantine the deduplicated row");
    let purge = service
        .purge(&resource.id, None, &second_row)
        .expect("purge the shared payload");
    assert_eq!(purge.affected_attachments, 2);
    assert_eq!(purge.revisions_removed, 1);
    assert_eq!(purge.external_locations, vec![export.export_path.clone()]);
    assert!(store_files(&database, &resource.id).is_empty());
    assert_eq!(
        fs::read(&export.export_path).expect("completed export remains"),
        second,
        "sibling exports are reported, never modified"
    );
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let revisions: i64 = connection
        .query_row("SELECT count(*) FROM attachment_revisions", [], |row| {
            row.get(0)
        })
        .expect("revision count");
    let exports: i64 = connection
        .query_row("SELECT count(*) FROM attachment_exports", [], |row| {
            row.get(0)
        })
        .expect("export count");
    assert_eq!(revisions, 0);
    assert_eq!(exports, 0);
    let listed = service.list(&resource.id, None).expect("list after purge");
    assert_eq!(listed.len(), 2);
    assert!(listed
        .iter()
        .all(|attachment| attachment.state == ResourceAttachmentState::Removed));
}

#[test]
fn purge_removes_every_managed_class_and_reports_external_locations() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Inventory resource");
    let service = ResourceAttachmentService::new(&database);
    let first = format!("inventory-first-{PLAINTEXT_MARKER}");
    let second = b"inventory-second-bytes".to_vec();
    let first_source = write_source(directory.path(), "first.txt", first.as_bytes());
    let second_source = write_source(directory.path(), "second.txt", &second);
    let attachment_id = import_ok(
        &service,
        &resource.id,
        None,
        &first_source,
        Some("Inventory"),
    );
    replace_ok(&service, &resource.id, None, &attachment_id, &second_source);
    let export_directory = directory.path().join("exports");
    fs::create_dir(&export_directory).expect("create export directory");
    let export = service
        .export(
            &resource.id,
            None,
            &attachment_id,
            export_directory.to_str().expect("export path"),
        )
        .expect("export");

    service
        .quarantine(&resource.id, None, &attachment_id)
        .expect("quarantine");
    let revisions_before = revision_rows(&database, &attachment_id);
    assert_eq!(revisions_before.len(), 1);
    let revision_path = resource_store_root(&database, &resource.id).join(&revisions_before[0].1);
    assert!(revision_path.is_file());

    let purge = service
        .purge(&resource.id, None, &attachment_id)
        .expect("purge");
    assert!(purge.payload_removed);
    assert_eq!(purge.affected_attachments, 1);
    assert_eq!(purge.revisions_removed, 1);
    assert_eq!(purge.trash_entries_removed, 0);
    assert_eq!(purge.external_locations, vec![export.export_path.clone()]);
    assert!(!revision_path.exists());
    assert!(store_files(&database, &resource.id).is_empty());
    assert!(Path::new(&export.export_path).is_file());
    let (status, purged_at) = attachment_status(&database, &attachment_id);
    assert_eq!(status, "removed");
    assert!(purged_at.is_some());
}

#[cfg(windows)]
#[test]
fn purge_is_retry_safe_after_partial_file_deletion_and_metadata_failure() {
    use std::os::windows::fs::OpenOptionsExt;

    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Retry resource");
    let service = ResourceAttachmentService::new(&database);
    let first = format!("retry-first-{PLAINTEXT_MARKER}");
    let second = b"retry-second-bytes".to_vec();
    let first_source = write_source(directory.path(), "first.txt", first.as_bytes());
    let second_source = write_source(directory.path(), "second.txt", &second);
    let attachment_id = import_ok(&service, &resource.id, None, &first_source, Some("Retry"));
    replace_ok(&service, &resource.id, None, &attachment_id, &second_source);
    service
        .quarantine(&resource.id, None, &attachment_id)
        .expect("quarantine");

    let revision = revision_rows(&database, &attachment_id)
        .pop()
        .expect("revision row");
    let revision_path = resource_store_root(&database, &resource.id).join(&revision.1);
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&revision_path)
        .expect("lock revision file");
    let error = service
        .purge(&resource.id, None, &attachment_id)
        .expect_err("a locked revision file must stop the purge");
    assert_eq!(error.code, AppErrorCode::Io);
    let (status, purged_at) = attachment_status(&database, &attachment_id);
    assert_eq!(status, "available");
    assert!(purged_at.is_none());
    assert_eq!(revision_rows(&database, &attachment_id).len(), 1);
    assert!(!error.message.contains(PLAINTEXT_MARKER));

    drop(locked);
    let retried = service
        .purge(&resource.id, None, &attachment_id)
        .expect("retry after the file lock is released");
    assert!(
        !retried.payload_removed,
        "the active payload was already deleted"
    );
    assert_eq!(retried.revisions_removed, 1);
    assert!(store_files(&database, &resource.id).is_empty());

    let third = b"retry-third-bytes".to_vec();
    let fourth = b"retry-fourth-bytes".to_vec();
    let third_source = write_source(directory.path(), "third.txt", &third);
    let fourth_source = write_source(directory.path(), "fourth.txt", &fourth);
    let second_attachment = import_ok(&service, &resource.id, None, &third_source, Some("Meta"));
    replace_ok(
        &service,
        &resource.id,
        None,
        &second_attachment,
        &fourth_source,
    );
    service
        .quarantine(&resource.id, None, &second_attachment)
        .expect("quarantine second attachment");
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute(
                "CREATE TRIGGER fail_attachment_purge BEFORE UPDATE ON attachments \
                 WHEN NEW.purged_at IS NOT NULL \
                 BEGIN SELECT RAISE(ABORT, 'simulated metadata failure'); END",
                [],
            )
            .expect("install failing trigger");
    }
    let error = service
        .purge(&resource.id, None, &second_attachment)
        .expect_err("the metadata transaction must fail");
    assert!(!error.message.contains(PLAINTEXT_MARKER));
    let (status, purged_at) = attachment_status(&database, &second_attachment);
    assert_eq!(status, "available");
    assert!(purged_at.is_none());
    assert!(store_files(&database, &resource.id).is_empty());
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute("DROP TRIGGER fail_attachment_purge", [])
            .expect("drop failing trigger");
    }
    let retried = service
        .purge(&resource.id, None, &second_attachment)
        .expect("retry after metadata finalization is available");
    assert!(!retried.payload_removed);
    assert_eq!(retried.revisions_removed, 1);
    assert!(store_files(&database, &resource.id).is_empty());
}

#[test]
fn quarantine_blocks_preview_export_replacement_revision_restore_and_trash_restore() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let resource = create_resource(&database, "Quarantine resource");
    let other = create_resource(&database, "Other resource");
    let service = ResourceAttachmentService::new(&database);
    let first = b"quarantine-first-bytes".to_vec();
    let second = b"quarantine-second-bytes".to_vec();
    let first_source = write_source(directory.path(), "first.txt", &first);
    let second_source = write_source(directory.path(), "second.txt", &second);
    let attachment_id = import_ok(&service, &resource.id, None, &first_source, Some("Blocked"));
    replace_ok(&service, &resource.id, None, &attachment_id, &second_source);
    let revision_id = service
        .list_revisions(&resource.id, None, &attachment_id)
        .expect("list revisions")
        .remove(0)
        .id;
    service
        .quarantine(&resource.id, None, &attachment_id)
        .expect("quarantine");

    let export_directory = directory.path().join("blocked-exports");
    fs::create_dir(&export_directory).expect("create export directory");
    for error in [
        service
            .read(&resource.id, None, &attachment_id)
            .expect_err("preview is blocked"),
        service
            .export(
                &resource.id,
                None,
                &attachment_id,
                export_directory.to_str().expect("export path"),
            )
            .expect_err("export is blocked"),
        service
            .add_reference(&other.id, None, &attachment_id)
            .expect_err("new references are blocked"),
        service
            .replace(
                &resource.id,
                None,
                &attachment_id,
                second_source.to_str().expect("source path"),
                true,
            )
            .expect_err("revision creation is blocked"),
        service
            .restore_revision(&resource.id, None, &attachment_id, &revision_id)
            .expect_err("revision restore is blocked"),
        service
            .trash(&resource.id, None, &attachment_id, true)
            .expect_err("trash is blocked"),
    ] {
        assert_eq!(error.code, AppErrorCode::SensitiveData);
        assert!(!error.message.contains("quarantine-first-bytes"));
    }
    assert_eq!(
        fs::read_dir(&export_directory)
            .expect("list export directory")
            .count(),
        0,
        "no plaintext staging is left behind"
    );
    assert_eq!(
        service
            .list_revisions(&resource.id, None, &attachment_id)
            .expect("revision metadata remains readable")
            .len(),
        1
    );

    let third = b"quarantine-third-bytes".to_vec();
    let third_source = write_source(directory.path(), "third.txt", &third);
    let second_attachment = import_ok(
        &service,
        &resource.id,
        None,
        &third_source,
        Some("Trash blocked"),
    );
    let trashed = service
        .trash(&resource.id, None, &second_attachment, true)
        .expect("trash a clean attachment");
    {
        let connection = Connection::open(database.file_path()).expect("inspect database");
        connection
            .execute(
                "UPDATE attachments SET quarantine_state = 'quarantined', \
                    quarantined_at = '2026-12-05T00:00:00Z' WHERE id = ?1",
                params![second_attachment],
            )
            .expect("simulate a quarantined trash entry");
    }
    assert_eq!(
        service
            .restore_trash(&trashed.trash_id)
            .expect_err("quarantined Trash entries cannot be restored")
            .code,
        AppErrorCode::SensitiveData
    );
    let entries = service.list_trash(&resource.id).expect("list Trash");
    assert!(!entries[0].restore_eligible);
}

#[test]
fn resource_and_account_purge_include_attachment_inventory() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let lifecycle = ResourceLifecycleService::new(&database);
    let service = ResourceAttachmentService::new(&database);

    let resource = create_resource(&database, "Purged resource");
    let account = create_account(&database, &resource.id, "Purged account");
    let first = b"resource-purge-first".to_vec();
    let second = b"resource-purge-second".to_vec();
    let first_source = write_source(directory.path(), "first.txt", &first);
    let second_source = write_source(directory.path(), "second.txt", &second);
    let attachment_id = import_ok(
        &service,
        &resource.id,
        Some(&account.id),
        &first_source,
        Some("Account evidence"),
    );
    replace_ok(
        &service,
        &resource.id,
        Some(&account.id),
        &attachment_id,
        &second_source,
    );
    let export_directory = directory.path().join("resource-purge-exports");
    fs::create_dir(&export_directory).expect("create export directory");
    let export = service
        .export(
            &resource.id,
            Some(&account.id),
            &attachment_id,
            export_directory.to_str().expect("export path"),
        )
        .expect("export before purge");
    lifecycle
        .archive_resource(&resource.id, None)
        .expect("archive resource");
    backdate_resource_archive(&database, &resource.id);
    let purge = lifecycle
        .purge_resource(&resource.id, true)
        .expect("purge resource tree");
    assert_eq!(purge.counts.attachments, 1);
    assert_eq!(purge.counts.attachment_revisions, 1);
    assert_eq!(purge.counts.attachment_external_exports, 1);
    assert_eq!(purge.external_locations, vec![export.export_path.clone()]);
    assert_eq!(
        fs::read(&export.export_path).expect("completed external export remains"),
        second,
        "resource purge reports but never modifies a completed external export"
    );
    assert!(store_files(&database, &resource.id).is_empty());
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let attachments: i64 = connection
        .query_row("SELECT count(*) FROM attachments", [], |row| row.get(0))
        .expect("attachment count");
    assert_eq!(attachments, 0);
    let revisions: i64 = connection
        .query_row("SELECT count(*) FROM attachment_revisions", [], |row| {
            row.get(0)
        })
        .expect("revision count");
    assert_eq!(revisions, 0);

    let second_resource = create_resource(&database, "Account purge resource");
    let second_account = create_account(&database, &second_resource.id, "Account purge");
    let account_first = b"account-purge-first".to_vec();
    let account_second = b"account-purge-second".to_vec();
    let account_first_source = write_source(directory.path(), "account-first.txt", &account_first);
    let account_second_source =
        write_source(directory.path(), "account-second.txt", &account_second);
    let account_attachment = import_ok(
        &service,
        &second_resource.id,
        Some(&second_account.id),
        &account_first_source,
        Some("Account purge evidence"),
    );
    replace_ok(
        &service,
        &second_resource.id,
        Some(&second_account.id),
        &account_attachment,
        &account_second_source,
    );
    lifecycle
        .archive_account(&second_resource.id, &second_account.id)
        .expect("archive account");
    backdate_account_archive(&database, &second_account.id);
    let purge = lifecycle
        .purge_account(&second_resource.id, &second_account.id, true)
        .expect("purge account");
    assert_eq!(purge.counts.attachments, 1);
    assert_eq!(purge.counts.attachment_revisions, 1);
    assert!(store_files(&database, &second_resource.id).is_empty());
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let attachments: i64 = connection
        .query_row("SELECT count(*) FROM attachments", [], |row| row.get(0))
        .expect("attachment count");
    assert_eq!(attachments, 0);
}

#[test]
fn resource_purge_refuses_external_shared_attachment_references() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = open(directory.path());
    let lifecycle = ResourceLifecycleService::new(&database);
    let service = ResourceAttachmentService::new(&database);
    let origin = create_resource(&database, "Shared origin");
    let peer = create_resource(&database, "Shared peer");
    let source = write_source(directory.path(), "shared.txt", b"shared payload bytes");
    let attachment_id = import_ok(&service, &origin.id, None, &source, Some("Shared"));
    service
        .add_reference(&peer.id, None, &attachment_id)
        .expect("share with peer");
    lifecycle
        .archive_resource(&origin.id, None)
        .expect("archive origin");
    backdate_resource_archive(&database, &origin.id);
    let error = lifecycle
        .purge_resource(&origin.id, true)
        .expect_err("an external shared reference blocks the purge");
    assert_eq!(error.code, AppErrorCode::InvalidResource);
    assert!(!error.message.contains("shared payload bytes"));
    assert_eq!(
        service
            .read(&peer.id, None, &attachment_id)
            .expect("peer still reads the shared payload")
            .bytes,
        b"shared payload bytes"
    );
    service
        .remove_reference(&peer.id, None, &attachment_id)
        .expect("remove the external reference");
    lifecycle
        .purge_resource(&origin.id, true)
        .expect("purge after references are removed");
    assert!(store_files(&database, &origin.id).is_empty());
    assert!(service.list(&peer.id, None).expect("peer list").is_empty());
    let dump = database_text_dump(&database);
    assert!(!dump.contains(SYNTHETIC_SECRET));
}
