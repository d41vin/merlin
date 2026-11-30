use std::fs;
use std::path::{Path, PathBuf};

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::services::docs_attachments::{
    AttachmentClassification, AttachmentDerivativeKind, AttachmentImportOutcome,
    AttachmentPreviewKind, AttachmentState, AttachmentSummary, DocsAttachmentsService,
};
use merlin::services::projects::{ProjectService, RepositoryConnectOutcome};
use refinery::Target;
use rusqlite::{params, Connection};

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("migrations");
}

fn project_service(database: &AppDatabase) -> ProjectService<'_> {
    ProjectService::new(database)
}

fn store_only_project(database: &AppDatabase) -> String {
    project_service(database)
        .create_project("Attachments project", "Private attachment proof")
        .expect("create project")
        .id
}

fn repository_project(database: &AppDatabase, repository: &Path) -> String {
    fs::create_dir_all(repository.join("docs").join("assets")).expect("create docs assets");
    fs::write(repository.join("docs").join("guide.md"), "# Guide\n").expect("write guide");
    let project = project_service(database)
        .create_project("Shared assets project", "")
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

fn write_source(directory: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = directory.join(name);
    fs::write(&path, bytes).expect("write attachment source");
    path
}

fn import(
    service: &DocsAttachmentsService<'_>,
    project_id: &str,
    source_path: &str,
    display_name: Option<&str>,
) -> (AttachmentSummary, bool) {
    match service
        .import_private(project_id, source_path, display_name, true)
        .expect("import private attachment")
    {
        AttachmentImportOutcome::Imported {
            attachment,
            deduplicated,
        } => (attachment, deduplicated),
        AttachmentImportOutcome::Refused {
            findings, reasons, ..
        } => panic!("unexpected refusal: {findings:?} {reasons:?}"),
    }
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

fn storage_reference(database: &AppDatabase, attachment_id: &str) -> String {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    connection
        .query_row(
            "SELECT storage_reference FROM attachments WHERE id = ?1",
            params![attachment_id],
            |row| row.get(0),
        )
        .expect("storage reference")
}

#[test]
fn v10_database_upgrades_to_v11_with_attachment_tables() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V10 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(10))
            .run(&mut connection)
            .expect("apply migrations through V10");
    }
    let database = AppDatabase::open_in_data_dir(directory.path()).expect("upgrade database");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 13);
    for table in [
        "attachments",
        "attachment_references",
        "attachment_derivatives",
    ] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("table lookup");
        assert_eq!(count, 1, "{table} should exist after V11");
    }
}

#[test]
fn private_import_encrypts_at_rest_and_reads_exact_bytes() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let plaintext = b"\x89PNG\r\n\x1a\nMERLIN-ATTACHMENT-PLAINTEXT-MARKER";
    let source = write_source(directory.path(), "evidence.png", plaintext);
    let service = DocsAttachmentsService::new(&database);

    let (imported, deduplicated) = import(
        &service,
        &project_id,
        source.to_str().expect("source path"),
        Some("Evidence screenshot"),
    );
    assert!(!deduplicated);
    assert_eq!(imported.classification, AttachmentClassification::Private);
    assert!(imported.encrypted);
    assert_eq!(imported.state, AttachmentState::Available);
    assert_eq!(imported.preview_kind, AttachmentPreviewKind::Image);
    assert!(imported.previewable);
    assert_eq!(imported.display_name, "Evidence screenshot");

    let store = project_store(&database, &project_id);
    let payloads = payload_files(&store);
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
        .read(&project_id, &imported.id)
        .expect("read attachment");
    assert_eq!(content.bytes, plaintext);
    assert_eq!(content.media_type, "image/png");
    assert_eq!(content.preview_kind, AttachmentPreviewKind::Image);

    let listed = service.list(&project_id).expect("list attachments");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].reference_count, 0);

    drop(database);
    let reopened = AppDatabase::open_in_data_dir(directory.path()).expect("reopen database");
    let reopened_service = DocsAttachmentsService::new(&reopened);
    assert_eq!(
        reopened_service
            .read(&project_id, &imported.id)
            .expect("read after restart")
            .bytes,
        plaintext
    );
    assert_eq!(
        reopened_service
            .list(&project_id)
            .expect("list after restart")[0]
            .state,
        AttachmentState::Available
    );
}

#[test]
fn identical_imports_share_one_encrypted_payload_until_the_last_copy_is_removed() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let bytes = b"shared payload bytes for dedupe";
    let source = write_source(directory.path(), "duplicate.txt", bytes);
    let service = DocsAttachmentsService::new(&database);
    let source_path = source.to_str().expect("source path");

    let (first, first_deduplicated) =
        import(&service, &project_id, source_path, Some("First copy"));
    let (second, second_deduplicated) =
        import(&service, &project_id, source_path, Some("Second copy"));
    assert!(!first_deduplicated);
    assert!(second_deduplicated);
    assert_ne!(first.id, second.id);
    assert_eq!(first.content_hash, second.content_hash);
    assert_eq!(
        storage_reference(&database, &first.id),
        storage_reference(&database, &second.id)
    );
    let store = project_store(&database, &project_id);
    assert_eq!(payload_files(&store).len(), 1, "dedupe keeps one payload");

    let first_removal = service
        .remove_attachment(&project_id, &first.id)
        .expect("remove first attachment");
    assert!(!first_removal.payload_removed);
    assert_eq!(payload_files(&store).len(), 1);

    let second_removal = service
        .remove_attachment(&project_id, &second.id)
        .expect("remove second attachment");
    assert!(second_removal.payload_removed);
    assert_eq!(
        second_removal.payload_removal,
        merlin::services::docs_attachments::AttachmentPayloadRemoval::Deleted
    );
    assert!(payload_files(&store).is_empty());
    let states: Vec<AttachmentState> = service
        .list(&project_id)
        .expect("list attachments")
        .into_iter()
        .map(|attachment| attachment.state)
        .collect();
    assert_eq!(
        states,
        vec![AttachmentState::Removed, AttachmentState::Removed]
    );
}

#[test]
fn references_are_counted_and_protect_a_shared_payload() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = write_source(directory.path(), "notes.txt", b"reference counted bytes");
    let service = DocsAttachmentsService::new(&database);
    let (imported, _) = import(
        &service,
        &project_id,
        source.to_str().expect("source path"),
        Some("Notes"),
    );
    let attachment_id = imported.id;

    let first = service
        .add_reference(&project_id, &attachment_id, "docs/guide.md")
        .expect("add first reference");
    assert_eq!(first.reference_count, 1);
    assert!(first.created);
    assert_eq!(
        first.reference_markdown,
        format!("![Notes](.merlin-attachments/{attachment_id})")
    );
    let duplicate = service
        .add_reference(&project_id, &attachment_id, "docs/guide.md")
        .expect("repeat reference");
    assert_eq!(duplicate.reference_count, 1);
    assert!(!duplicate.created);
    let second = service
        .add_reference(&project_id, &attachment_id, "notes/other.md")
        .expect("add second reference");
    assert_eq!(second.reference_count, 2);

    let removed = service
        .remove_reference(&project_id, &attachment_id, "docs/guide.md")
        .expect("remove first reference");
    assert_eq!(removed.reference_count, 1);
    let store = project_store(&database, &project_id);
    assert_eq!(payload_files(&store).len(), 1);

    let blocked = service
        .remove_attachment(&project_id, &attachment_id)
        .expect_err("a referenced attachment cannot be removed");
    assert_eq!(blocked.code, AppErrorCode::Attachment);

    service
        .remove_reference(&project_id, &attachment_id, "notes/other.md")
        .expect("remove last reference");
    let removal = service
        .remove_attachment(&project_id, &attachment_id)
        .expect("remove unreferenced attachment");
    assert!(removal.payload_removed);
    assert!(payload_files(&store).is_empty());
}

#[test]
fn tampered_private_payload_is_rejected_without_plaintext_export() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = write_source(
        directory.path(),
        "secret.txt",
        b"original secret attachment bytes",
    );
    let service = DocsAttachmentsService::new(&database);
    let (imported, _) = import(
        &service,
        &project_id,
        source.to_str().expect("source path"),
        None,
    );
    let store = project_store(&database, &project_id);
    let payload = payload_files(&store).pop().expect("managed payload");
    let mut bytes = fs::read(&payload).expect("read payload");
    let last = bytes.len() - 1;
    bytes[last] ^= 0x7f;
    fs::write(&payload, bytes).expect("tamper payload");

    let read_error = service
        .read(&project_id, &imported.id)
        .expect_err("tampered payload must not decrypt");
    assert_eq!(read_error.code, AppErrorCode::Crypto);
    let export_directory = directory.path().join("export");
    fs::create_dir(&export_directory).expect("export directory");
    let export_error = service
        .export(
            &project_id,
            &imported.id,
            export_directory.to_str().expect("export path"),
        )
        .expect_err("tampered payload must not export");
    assert_eq!(export_error.code, AppErrorCode::Crypto);
    assert_eq!(
        fs::read_dir(&export_directory)
            .expect("list export directory")
            .count(),
        0,
        "no plaintext or staging material is left behind"
    );
}

#[test]
fn shared_assets_are_confined_to_the_docs_root_and_never_deleted_by_merlin() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let data_directory = directory.path().join("data");
    fs::create_dir_all(&data_directory).expect("data directory");
    let database =
        AppDatabase::open_in_data_dir(&data_directory).expect("open application database");
    let repository = directory.path().join("repository");
    let project_id = repository_project(&database, &repository);
    let asset_bytes = b"\x89PNG\r\n\x1a\nshared asset bytes";
    fs::write(
        repository.join("docs").join("assets").join("logo.png"),
        asset_bytes,
    )
    .expect("write shared asset");
    let service = DocsAttachmentsService::new(&database);

    let shared = service
        .register_shared(&project_id, "assets/logo.png")
        .expect("register shared asset");
    assert_eq!(shared.classification, AttachmentClassification::Shared);
    assert!(!shared.encrypted);
    assert_eq!(shared.state, AttachmentState::Available);
    assert_eq!(shared.reference_markdown, "![logo.png](assets/logo.png)");
    assert_eq!(
        service
            .read(&project_id, &shared.id)
            .expect("read shared asset")
            .bytes,
        asset_bytes
    );

    let reference = service
        .add_reference(&project_id, &shared.id, "guide.md")
        .expect("reference shared asset");
    assert_eq!(reference.reference_count, 1);
    service
        .remove_reference(&project_id, &shared.id, "guide.md")
        .expect("remove shared reference");
    let removal = service
        .remove_attachment(&project_id, &shared.id)
        .expect("remove shared registration");
    assert!(removal.shared_file_preserved);
    assert!(repository
        .join("docs")
        .join("assets")
        .join("logo.png")
        .is_file());

    for rejected in ["secrets/logo.png", "guide.md", "assets/../guide.md"] {
        let error = service
            .register_shared(&project_id, rejected)
            .expect_err("shared assets must stay inside assets/");
        assert!(
            matches!(
                error.code,
                AppErrorCode::Attachment | AppErrorCode::PathOutsideRoot
            ),
            "unexpected error for {rejected}: {error:?}"
        );
    }
}

#[test]
fn export_writes_verified_plaintext_only_to_the_chosen_folder() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let bytes = b"exported attachment bytes";
    let source = write_source(directory.path(), "report.txt", bytes);
    let service = DocsAttachmentsService::new(&database);
    let (imported, _) = import(
        &service,
        &project_id,
        source.to_str().expect("source path"),
        Some("Report.txt"),
    );
    let export_directory = directory.path().join("exports");
    fs::create_dir(&export_directory).expect("export directory");

    let export = service
        .export(
            &project_id,
            &imported.id,
            export_directory.to_str().expect("export path"),
        )
        .expect("export attachment");
    assert_eq!(export.content_hash, imported.content_hash);
    let exported = fs::read(&export.export_path).expect("read export");
    assert_eq!(exported, bytes);
    let names: Vec<String> = fs::read_dir(&export_directory)
        .expect("list exports")
        .map(|entry| {
            entry
                .expect("export entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, vec!["Report.txt".to_owned()]);

    let second = service
        .export(
            &project_id,
            &imported.id,
            export_directory.to_str().expect("export path"),
        )
        .expect("second export");
    assert!(second.export_path.ends_with("Report (1).txt"));

    let relative_error = service
        .export(&project_id, &imported.id, "exports")
        .expect_err("relative export paths are rejected");
    assert_eq!(relative_error.code, AppErrorCode::Attachment);
}

#[test]
fn derivatives_are_encrypted_at_rest_and_removed_with_the_payload() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let source = write_source(directory.path(), "preview.png", b"derivative source bytes");
    let service = DocsAttachmentsService::new(&database);
    let (imported, _) = import(
        &service,
        &project_id,
        source.to_str().expect("source path"),
        None,
    );
    let derivative_bytes = b"DERIVATIVE-PLAINTEXT-MARKER";
    let derivative = service
        .store_derivative(
            &project_id,
            &imported.id,
            "thumbnail",
            derivative_bytes,
            "image/png",
        )
        .expect("store derivative");
    assert_eq!(derivative.kind, AttachmentDerivativeKind::Thumbnail);
    assert!(derivative.encrypted);
    let store = project_store(&database, &project_id);
    let files = derivative_files(&store);
    assert_eq!(files.len(), 1);
    let stored = fs::read(&files[0]).expect("read derivative");
    assert!(stored.starts_with(b"MLATTCH1"));
    assert!(!stored
        .windows(derivative_bytes.len())
        .any(|window| window == derivative_bytes));
    assert_eq!(
        service
            .list_derivatives(&project_id, &imported.id)
            .expect("list derivatives")
            .len(),
        1
    );

    service
        .remove_attachment(&project_id, &imported.id)
        .expect("remove attachment");
    assert!(payload_files(&store).is_empty());
    assert!(derivative_files(&store).is_empty());
}

#[test]
fn private_import_rejects_invalid_sources() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database =
        AppDatabase::open_in_data_dir(directory.path()).expect("open application database");
    let project_id = store_only_project(&database);
    let service = DocsAttachmentsService::new(&database);

    let relative = service
        .import_private(&project_id, "relative.txt", None, true)
        .expect_err("relative source paths are rejected");
    assert_eq!(relative.code, AppErrorCode::Attachment);
    let folder = service
        .import_private(
            &project_id,
            directory.path().to_str().expect("directory path"),
            None,
            true,
        )
        .expect_err("directories are rejected");
    assert_eq!(folder.code, AppErrorCode::Attachment);
    let missing = service
        .import_private(
            &project_id,
            directory
                .path()
                .join("missing.bin")
                .to_str()
                .expect("missing path"),
            None,
            true,
        )
        .expect_err("missing files are rejected");
    assert_eq!(missing.code, AppErrorCode::Attachment);
}
