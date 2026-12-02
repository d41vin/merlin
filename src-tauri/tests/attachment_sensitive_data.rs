use std::fs;
use std::path::{Path, PathBuf};

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::docs_attachments::{
    AttachmentImportOutcome, AttachmentQuarantineState, AttachmentState, DocsAttachmentsService,
};
use merlin::services::projects::{ProjectService, RepositoryConnectOutcome};
use refinery::Target;
use rusqlite::Connection;

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

const SYNTHETIC_SECRET: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz012345";
const SYNTHETIC_PASSWORD: &str = "hunter2hunter2";

fn project_service(database: &AppDatabase) -> ProjectService<'_> {
    ProjectService::new(database)
}

fn store_only_project(database: &AppDatabase) -> String {
    project_service(database)
        .create_project("Sensitive attachment project", "")
        .expect("create project")
        .id
}

fn repository_project(database: &AppDatabase, repository: &Path) -> String {
    fs::create_dir_all(repository.join("docs").join("assets")).expect("create docs assets");
    fs::write(repository.join("docs").join("guide.md"), "# Guide\n").expect("write guide");
    let project = project_service(database)
        .create_project("Shared sensitive project", "")
        .expect("create project");
    let RepositoryConnectOutcome::Connected { project } = project_service(database)
        .connect_repository(
            &project.id,
            repository.to_str().expect("repository path"),
            None,
        )
        .expect("connect repository")
    else {
        panic!("repository should connect");
    };
    project_service(database)
        .confirm_docs_root(&project.id, "docs")
        .expect("confirm docs root");
    project.id
}

fn project_store(database: &AppDatabase, project_id: &str) -> PathBuf {
    PathBuf::from(
        &project_service(database)
            .get_project(project_id)
            .expect("project summary")
            .project_store_path,
    )
}

fn payload_files(store: &Path) -> Vec<PathBuf> {
    let directory = store.join("attachments");
    if !directory.is_dir() {
        return Vec::new();
    }
    fs::read_dir(directory)
        .expect("read attachments directory")
        .map(|entry| entry.expect("attachment entry").path())
        .filter(|path| path.is_file())
        .collect()
}

fn derivative_files(store: &Path) -> Vec<PathBuf> {
    let directory = store.join("previews");
    if !directory.is_dir() {
        return Vec::new();
    }
    fs::read_dir(directory)
        .expect("read previews directory")
        .map(|entry| entry.expect("derivative entry").path())
        .filter(|path| path.is_file())
        .collect()
}

fn imported_id(service: &DocsAttachmentsService<'_>, project_id: &str, source: &Path) -> String {
    match service
        .import_private(
            project_id,
            source.to_str().expect("source path"),
            None,
            true,
        )
        .expect("import attachment")
    {
        AttachmentImportOutcome::Imported { attachment, .. } => attachment.id,
        AttachmentImportOutcome::Refused { findings, .. } => {
            panic!("unexpected refusal: {findings:?}")
        }
    }
}

fn audit_categories(database: &AppDatabase) -> Vec<String> {
    let connection = Connection::open(database.file_path()).expect("inspect audit");
    let mut statement = connection
        .prepare(
            "SELECT event_kind, categories, detail FROM attachment_security_events \
             ORDER BY rowid",
        )
        .expect("prepare audit query");
    let rows = statement
        .query_map([], |row| {
            let kind: String = row.get(0)?;
            let categories: Option<String> = row.get(1)?;
            let detail: Option<String> = row.get(2)?;
            Ok(format!(
                "{kind}|{}|{}",
                categories.unwrap_or_default(),
                detail.unwrap_or_default()
            ))
        })
        .expect("query audit");
    rows.map(|row| row.expect("audit row")).collect()
}

fn database_text_dump(database: &AppDatabase) -> String {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let mut dump = String::new();
    for table in [
        "attachments",
        "attachment_references",
        "attachment_derivatives",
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

#[test]
fn v11_database_upgrades_to_v12_with_sensitive_data_metadata() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V11 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(11))
            .run(&mut connection)
            .expect("apply migrations through V11");
    }
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("upgrade database");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 21);
    let table: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' \
             AND name = 'attachment_security_events'",
            [],
            |row| row.get(0),
        )
        .expect("security table");
    assert_eq!(table, 1);
    let columns: Vec<String> = connection
        .prepare("PRAGMA table_info(attachments)")
        .expect("prepare columns")
        .query_map([], |row| row.get(1))
        .expect("query columns")
        .map(|row| row.expect("column"))
        .collect();
    for expected in ["quarantine_state", "quarantined_at", "purged_at"] {
        assert!(
            columns.iter().any(|column| column == expected),
            "{expected} should exist after V12"
        );
    }
}

#[test]
fn import_requires_an_explicit_redaction_confirmation() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = directory.path().join("evidence.txt");
    fs::write(&source, format!("key {SYNTHETIC_SECRET}\n")).expect("write source");
    let service = DocsAttachmentsService::new(&database);

    let error = service
        .import_private(
            &project_id,
            source.to_str().expect("source path"),
            None,
            false,
        )
        .expect_err("redaction must be confirmed");
    assert_eq!(error.code, AppErrorCode::SensitiveData);
    assert!(!error.message.contains(SYNTHETIC_SECRET));
    let store = project_store(&database, &project_id);
    assert!(payload_files(&store).is_empty());
    assert!(audit_categories(&database).is_empty());
}

#[test]
fn detected_api_key_and_password_are_refused_with_content_free_audit() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = directory.path().join("evidence.txt");
    fs::write(
        &source,
        format!("api key: {SYNTHETIC_SECRET}\npassword: {SYNTHETIC_PASSWORD}\n"),
    )
    .expect("write source");
    let service = DocsAttachmentsService::new(&database);

    let outcome = service
        .import_private(
            &project_id,
            source.to_str().expect("source path"),
            Some("Evidence"),
            true,
        )
        .expect("detection outcome");
    let AttachmentImportOutcome::Refused { findings, reasons } = outcome else {
        panic!("a detected secret must be refused");
    };
    assert_eq!(findings.len(), 2);
    assert!(reasons.iter().any(|reason| reason.contains("API key")));
    assert!(reasons.iter().any(|reason| reason.contains("password")));
    assert!(!reasons.join(" ").contains(SYNTHETIC_SECRET));
    assert!(!reasons.join(" ").contains(SYNTHETIC_PASSWORD));

    let store = project_store(&database, &project_id);
    assert!(payload_files(&store).is_empty());
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let attachments: i64 = connection
        .query_row("SELECT count(*) FROM attachments", [], |row| row.get(0))
        .expect("attachments");
    assert_eq!(attachments, 0);
    let audit = audit_categories(&database);
    assert_eq!(audit.len(), 1);
    assert!(audit[0].starts_with("import_refused|api_key,password|import_refused"));
    let dump = database_text_dump(&database);
    assert!(!dump.contains(SYNTHETIC_SECRET));
    assert!(!dump.contains(SYNTHETIC_PASSWORD));

    fs::write(
        &source,
        "api key: sk-proj-<redacted>\npassword: <redacted>\n",
    )
    .expect("write redacted source");
    match service
        .import_private(
            &project_id,
            source.to_str().expect("source path"),
            Some("Redacted evidence"),
            true,
        )
        .expect("redacted import")
    {
        AttachmentImportOutcome::Imported { attachment, .. } => {
            assert_eq!(attachment.state, AttachmentState::Available)
        }
        AttachmentImportOutcome::Refused { findings, .. } => {
            panic!("redacted replacement was refused: {findings:?}")
        }
    }
}

#[test]
fn quarantine_blocks_preview_reference_and_export_and_survives_restart() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = directory.path().join("notes.txt");
    fs::write(&source, b"harmless evidence bytes").expect("write source");
    let service = DocsAttachmentsService::new(&database);
    let attachment_id = imported_id(&service, &project_id, &source);

    let quarantined = service
        .quarantine(&project_id, &attachment_id)
        .expect("quarantine attachment");
    assert_eq!(
        quarantined.attachment.quarantine_state,
        AttachmentQuarantineState::Quarantined
    );
    assert!(!quarantined.attachment.previewable);
    for error in [
        service
            .read(&project_id, &attachment_id)
            .expect_err("quarantined preview is blocked"),
        service
            .add_reference(&project_id, &attachment_id, "guide.md")
            .expect_err("quarantined reference is blocked"),
        service
            .export(
                &project_id,
                &attachment_id,
                directory.path().to_str().expect("export path"),
            )
            .expect_err("quarantined export is blocked"),
        service
            .remove_attachment(&project_id, &attachment_id)
            .expect_err("quarantined removal is blocked"),
    ] {
        assert_eq!(error.code, AppErrorCode::SensitiveData);
    }
    let export_directory = directory.path().join("exports");
    assert!(!export_directory.exists());

    drop(database);
    let reopened = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened_service = DocsAttachmentsService::new(&reopened);
    let listed = reopened_service
        .list(&project_id)
        .expect("list attachments");
    assert_eq!(listed.len(), 1);
    assert_eq!(
        listed[0].quarantine_state,
        AttachmentQuarantineState::Quarantined
    );
    assert_eq!(
        reopened_service
            .read(&project_id, &attachment_id)
            .expect_err("quarantine persists")
            .code,
        AppErrorCode::SensitiveData
    );
    let audit = audit_categories(&reopened);
    assert_eq!(audit.len(), 1);
    assert!(audit[0].starts_with("quarantined||user_reported"));
}

#[test]
fn purge_removes_every_managed_copy_and_records_content_free_audit() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = directory.path().join("evidence.txt");
    fs::write(&source, b"purge fixture attachment bytes").expect("write source");
    let service = DocsAttachmentsService::new(&database);

    let first = imported_id(&service, &project_id, &source);
    let second = match service
        .import_private(
            &project_id,
            source.to_str().expect("source path"),
            Some("Duplicate"),
            true,
        )
        .expect("duplicate import")
    {
        AttachmentImportOutcome::Imported { attachment, .. } => attachment.id,
        AttachmentImportOutcome::Refused { .. } => panic!("duplicate should import"),
    };
    let before_quarantine = service
        .purge(&project_id, &first)
        .expect_err("purge requires quarantine");
    assert_eq!(before_quarantine.code, AppErrorCode::SensitiveData);
    service
        .store_derivative(
            &project_id,
            &first,
            "preview",
            b"preview bytes",
            "image/png",
        )
        .expect("store derivative");
    let store = project_store(&database, &project_id);
    assert_eq!(payload_files(&store).len(), 1);
    assert_eq!(derivative_files(&store).len(), 1);

    service
        .quarantine(&project_id, &first)
        .expect("quarantine attachment");
    let purge = service
        .purge(&project_id, &first)
        .expect("purge attachment");
    assert_eq!(purge.affected_attachments, 2);
    assert_eq!(purge.derivatives_removed, 1);
    assert!(purge.payload_removed);
    assert!(purge.secure_deletion_limited);
    assert!(purge.external_locations.is_empty());
    assert!(payload_files(&store).is_empty());
    assert!(derivative_files(&store).is_empty());

    let listed = service.list(&project_id).expect("list attachments");
    assert_eq!(listed.len(), 2);
    for attachment in &listed {
        assert_eq!(attachment.state, AttachmentState::Removed);
        assert_eq!(
            attachment.quarantine_state,
            AttachmentQuarantineState::Quarantined
        );
        assert!(attachment.purged_at.is_some());
    }
    let mut listed_ids: Vec<String> = listed
        .iter()
        .map(|attachment| attachment.id.clone())
        .collect();
    listed_ids.sort();
    let mut expected_ids = vec![first.clone(), second.clone()];
    expected_ids.sort();
    assert_eq!(listed_ids, expected_ids);
    assert_eq!(
        service
            .purge(&project_id, &first)
            .expect_err("second purge is refused")
            .code,
        AppErrorCode::Attachment
    );
    let same = service
        .export(
            &project_id,
            &first,
            directory.path().to_str().expect("export path"),
        )
        .expect_err("purged attachment cannot export");
    assert_eq!(same.code, AppErrorCode::Attachment);

    let audit = audit_categories(&database);
    assert_eq!(audit.len(), 2);
    assert!(audit[0].starts_with("quarantined||user_reported"));
    assert!(audit[1].starts_with("purged||user_reported"));
    let dump = database_text_dump(&database);
    assert!(!dump.contains("purge fixture attachment bytes"));
}

#[test]
fn quarantined_payloads_are_never_reused_for_new_imports_or_derivatives() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = directory.path().join("reused.txt");
    fs::write(&source, b"identical bytes after quarantine").expect("write source");
    let service = DocsAttachmentsService::new(&database);
    let first = imported_id(&service, &project_id, &source);
    service
        .quarantine(&project_id, &first)
        .expect("quarantine first");
    let store = project_store(&database, &project_id);
    assert_eq!(payload_files(&store).len(), 1);

    let second = match service
        .import_private(
            &project_id,
            source.to_str().expect("source path"),
            Some("Replacement"),
            true,
        )
        .expect("reimport")
    {
        AttachmentImportOutcome::Imported {
            attachment,
            deduplicated,
        } => {
            assert!(!deduplicated, "a quarantined payload must not be reused");
            attachment
        }
        AttachmentImportOutcome::Refused { findings, .. } => {
            panic!("clean bytes were refused: {findings:?}")
        }
    };
    assert_ne!(second.id, first);
    assert_eq!(second.quarantine_state, AttachmentQuarantineState::None);
    assert_eq!(payload_files(&store).len(), 2);

    let derivative_error = service
        .store_derivative(&project_id, &first, "preview", b"derivative", "image/png")
        .expect_err("quarantined derivatives are blocked");
    assert_eq!(derivative_error.code, AppErrorCode::SensitiveData);
    assert!(derivative_files(&store).is_empty());
}

#[test]
fn purge_finishes_safely_after_a_partial_file_removal() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = directory.path().join("interrupted.txt");
    fs::write(&source, b"interrupted purge fixture").expect("write source");
    let service = DocsAttachmentsService::new(&database);
    let attachment_id = imported_id(&service, &project_id, &source);
    service
        .store_derivative(
            &project_id,
            &attachment_id,
            "preview",
            b"derivative bytes",
            "image/png",
        )
        .expect("store derivative");
    service
        .quarantine(&project_id, &attachment_id)
        .expect("quarantine");
    let store = project_store(&database, &project_id);
    let payload = payload_files(&store).pop().expect("payload");
    fs::remove_file(&payload).expect("simulate an interrupted payload deletion");
    let derivative = derivative_files(&store).pop().expect("derivative");
    fs::remove_file(&derivative).expect("simulate an interrupted derivative deletion");

    let purge = service
        .purge(&project_id, &attachment_id)
        .expect("purge completes after partial removal");
    assert!(!purge.payload_removed);
    assert_eq!(purge.derivatives_removed, 0);
    assert_eq!(purge.affected_attachments, 1);
    assert_eq!(
        service.list(&project_id).expect("list")[0].state,
        AttachmentState::Removed
    );
    assert!(audit_categories(&database)
        .iter()
        .any(|event| event.starts_with("purged|")));
}

#[test]
fn shared_asset_purge_never_modifies_the_repository_file() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let data_directory = directory.path().join("data");
    fs::create_dir_all(&data_directory).expect("data directory");
    let database =
        AppDatabase::open_in_data_dir(&data_directory).expect("open application database");
    let repository = directory.path().join("repository");
    let project_id = repository_project(&database, &repository);
    let asset_path = repository.join("docs").join("assets").join("logo.png");
    fs::write(&asset_path, b"\x89PNG\r\n\x1a\nshared bytes").expect("write shared asset");
    let service = DocsAttachmentsService::new(&database);
    let shared = service
        .register_shared(&project_id, "assets/logo.png")
        .expect("register shared asset");
    service
        .quarantine(&project_id, &shared.id)
        .expect("quarantine shared asset");
    let purge = service
        .purge(&project_id, &shared.id)
        .expect("purge shared registration");
    assert!(!purge.payload_removed);
    assert_eq!(purge.affected_attachments, 1);
    assert_eq!(purge.external_locations.len(), 1);
    assert!(purge.external_locations[0].ends_with("logo.png"));
    assert!(asset_path.is_file(), "the repository file is never deleted");
    assert_eq!(
        service.list(&project_id).expect("list attachments")[0].state,
        AttachmentState::Removed
    );
}
