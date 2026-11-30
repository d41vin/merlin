use std::fs;
use std::path::{Path, PathBuf};

use merlin::db::AppDatabase;
use merlin::error::AppErrorCode;
use merlin::filesystem::hash::sha256_bytes;
use merlin::services::docs::{DocsService, MAX_DOCUMENT_BYTES};
use merlin::services::docs_backup::DocsBackupService;
use merlin::services::docs_edit::{
    DocsActiveSide, DocsEditService, DocsEditorDocument, DocsSaveResult,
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

fn create_project(database: &AppDatabase) -> merlin::services::projects::ProjectSummary {
    project_service(database)
        .create_project("Editor project", "P2-M4 proof")
        .expect("create project")
}

fn repository_project(database: &AppDatabase, repository: &Path, backup: bool) -> String {
    let project = create_project(database);
    let outcome = project_service(database)
        .connect_repository(
            &project.id,
            repository.to_str().expect("repository path"),
            None,
        )
        .expect("connect repository");
    let RepositoryConnectOutcome::Connected { project } = outcome else {
        panic!("repository should connect");
    };
    project_service(database)
        .confirm_docs_root(&project.id, "docs")
        .expect("confirm docs root");
    if backup {
        DocsBackupService::new(database)
            .enroll(&project.id)
            .expect("enroll backup");
    }
    project.id
}

fn write_file(root: &Path, relative_path: &str, bytes: &[u8]) {
    let path = root.join(relative_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture directory");
    }
    fs::write(path, bytes).expect("write fixture file");
}

fn project_store(database: &AppDatabase, project_id: &str) -> PathBuf {
    PathBuf::from(
        &project_service(database)
            .get_project(project_id)
            .expect("project summary")
            .project_store_path,
    )
}

fn open_document(
    service: &DocsEditService<'_>,
    project_id: &str,
    relative_path: &str,
) -> DocsEditorDocument {
    service
        .open(project_id, relative_path)
        .expect("open editor document")
}

fn save(
    service: &DocsEditService<'_>,
    project_id: &str,
    document: &DocsEditorDocument,
    source: &str,
) -> DocsSaveResult {
    service
        .save(
            project_id,
            &document.relative_path,
            document.active_side,
            &document.content_hash,
            source,
        )
        .expect("save editor document")
}

fn table_count(database: &AppDatabase, table: &str) -> i64 {
    let connection = Connection::open(database.file_path()).expect("inspect database");
    connection
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .expect("count rows")
}

#[test]
fn v5_database_upgrades_to_v6_and_preserves_backup_metadata() {
    let directory = tempfile::tempdir().expect("temporary data directory");
    let database_path = directory.path().join("merlin.sqlite3");
    {
        let mut connection = Connection::open(&database_path).expect("open V5 fixture");
        embedded::migrations::runner()
            .set_target(Target::Version(5))
            .run(&mut connection)
            .expect("apply migrations through V5");
        connection
            .execute(
                "INSERT INTO projects (id, name, description, status, created_at, updated_at) \
                 VALUES (?1, 'Preserved editor project', '', 'planned', ?2, ?2)",
                params![
                    "11111111-1111-4111-8111-111111111111",
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert project");
        connection
            .execute(
                "INSERT INTO docs_roots (id, project_id, root_kind, relative_path, status, created_at, updated_at) \
                 VALUES (?1, ?2, 'repository', 'docs', 'active', ?3, ?3)",
                params![
                    "22222222-2222-4222-8222-222222222222",
                    "11111111-1111-4111-8111-111111111111",
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert docs root");
        connection
            .execute(
                "INSERT INTO docs_backup_state (\
                    docs_root_id, project_id, state, docs_root_relative_path, enrolled_at, \
                    last_refreshed_at, last_verified_at, updated_at\
                 ) VALUES (?1, ?2, 'current', 'docs', ?3, ?3, ?3, ?3)",
                params![
                    "22222222-2222-4222-8222-222222222222",
                    "11111111-1111-4111-8111-111111111111",
                    "2026-11-29T00:00:00Z"
                ],
            )
            .expect("insert backup state");
    }

    let database = AppDatabase::open_in_data_dir(directory.path()).expect("apply V6");
    drop(database);
    let connection = Connection::open(&database_path).expect("inspect upgraded database");
    let migration_count: i64 = connection
        .query_row("SELECT count(*) FROM refinery_schema_history", [], |row| {
            row.get(0)
        })
        .expect("count migrations");
    assert_eq!(migration_count, 15);
    let backup_state: String = connection
        .query_row("SELECT state FROM docs_backup_state", [], |row| row.get(0))
        .expect("read preserved backup state");
    assert_eq!(backup_state, "current");
    for table in [
        "docs_folders",
        "file_versions",
        "docs_edit_state",
        "blocked_saves",
    ] {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .expect("read editor table");
        assert_eq!(count, 1, "{table} should exist");
    }
}

#[test]
fn repository_save_is_exact_creates_a_revision_and_never_advances_the_baseline() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);

    let document = open_document(&service, &project_id, "guide.md");
    assert_eq!(document.active_side, DocsActiveSide::Repository);
    assert_eq!(document.source, "# Guide\n");
    assert!(!document.backup_pending);
    assert_eq!(document.blocked_save_count, 0);

    let result = save(&service, &project_id, &document, "# Guide\n\nEdited.\n");
    assert!(result.revision_created);
    assert!(result.backup_pending);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("saved source"),
        b"# Guide\n\nEdited.\n"
    );
    let connection = Connection::open(database.file_path()).expect("inspect database");
    let version_count: i64 = connection
        .query_row("SELECT count(*) FROM file_versions", [], |row| row.get(0))
        .expect("count versions");
    assert_eq!(version_count, 1);
    let version_hash: String = connection
        .query_row("SELECT content_hash FROM file_versions", [], |row| {
            row.get(0)
        })
        .expect("read version hash");
    assert_eq!(version_hash, sha256_bytes(b"# Guide\n"));
    drop(connection);

    let versions = project_store(&database, &project_id).join("versions");
    let stored = find_version_file(&versions, &version_hash);
    assert_eq!(fs::read(stored).expect("revision bytes"), b"# Guide\n");

    let backup_guide = project_store(&database, &project_id)
        .join("docs")
        .join("guide.md");
    assert_eq!(
        fs::read(backup_guide).expect("backup copy"),
        b"# Guide\n",
        "M4 must not propagate to the backup"
    );

    let opened_again = open_document(&service, &project_id, "guide.md");
    assert_eq!(opened_again.source, "# Guide\n\nEdited.\n");
    assert!(opened_again.backup_pending);
    let no_op = save(&service, &project_id, &opened_again, "# Guide\n\nEdited.\n");
    assert!(!no_op.revision_created);
    assert_eq!(table_count(&database, "file_versions"), 1);
    assert_eq!(table_count(&database, "docs_edit_state"), 1);
    let connection = Connection::open(database.file_path()).expect("inspect pending edit");
    let pending: i64 = connection
        .query_row("SELECT pending FROM docs_edit_state", [], |row| row.get(0))
        .expect("read pending edit");
    assert_eq!(pending, 1);
    let baseline_hash: String = connection
        .query_row("SELECT repository_hash FROM docs_baselines", [], |row| {
            row.get(0)
        })
        .expect("read baseline");
    assert_eq!(baseline_hash, sha256_bytes(b"# Guide\n"));
}

fn find_version_file(root: &Path, hash: &str) -> PathBuf {
    let Ok(entries) = fs::read_dir(root) else {
        panic!("version root missing");
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_version_file_optional(&path, hash) {
                return found;
            }
        } else if path.file_name().and_then(|name| name.to_str()) == Some(hash) {
            return path;
        }
    }
    panic!("version file not found");
}

fn find_version_file_optional(root: &Path, hash: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_version_file_optional(&path, hash) {
                return Some(found);
            }
        } else if path.file_name().and_then(|name| name.to_str()) == Some(hash) {
            return Some(path);
        }
    }
    None
}

#[test]
fn external_change_blocks_the_save_and_preserves_the_editor_buffer() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    let document = open_document(&service, &project_id, "guide.md");

    fs::write(
        repository.path().join("docs").join("guide.md"),
        b"# External\n",
    )
    .expect("external edit");
    let error = service
        .save(
            &project_id,
            "guide.md",
            document.active_side,
            &document.content_hash,
            "# Editor buffer\n",
        )
        .expect_err("changed destination must block the save");
    assert_eq!(error.code, AppErrorCode::SaveBlocked);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("external source"),
        b"# External\n"
    );
    assert_eq!(table_count(&database, "blocked_saves"), 1);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("source unchanged"),
        b"# External\n"
    );
    let connection = Connection::open(database.file_path()).expect("inspect blocked save");
    let buffer_hash: String = connection
        .query_row("SELECT buffer_hash FROM blocked_saves", [], |row| {
            row.get(0)
        })
        .expect("read buffer hash");
    assert_eq!(buffer_hash, sha256_bytes(b"# Editor buffer\n"));
    let recovery = find_recovery_file(
        &project_store(&database, &project_id).join("recovery"),
        &buffer_hash,
    );
    assert_eq!(
        fs::read(recovery).expect("recovery buffer bytes"),
        b"# Editor buffer\n"
    );
}

fn find_recovery_file(root: &Path, hash: &str) -> PathBuf {
    let Ok(entries) = fs::read_dir(root) else {
        panic!("recovery root missing");
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_version_file_optional(&path, hash) {
                return found;
            }
        } else if path.file_name().and_then(|name| name.to_str()) == Some(hash) {
            return path;
        }
    }
    panic!("recovery file not found");
}

#[test]
fn backup_can_be_edited_while_the_repository_is_unavailable() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    fs::remove_dir_all(repository.path().join("docs")).expect("remove repository docs");

    let document = open_document(&service, &project_id, "guide.md");
    assert_eq!(document.active_side, DocsActiveSide::Backup);
    assert_eq!(document.source, "# Guide\n");
    let result = save(&service, &project_id, &document, "# Offline edit\n");
    assert!(result.backup_pending);
    let backup_guide = project_store(&database, &project_id)
        .join("docs")
        .join("guide.md");
    assert_eq!(
        fs::read(backup_guide).expect("backup edit"),
        b"# Offline edit\n"
    );

    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let online = open_document(&service, &project_id, "guide.md");
    assert_eq!(online.active_side, DocsActiveSide::Repository);
    assert_eq!(online.source, "# Guide\n");
    assert!(
        !repository.path().join("docs").join("guide.md").exists()
            || fs::read(repository.path().join("docs").join("guide.md")).expect("source")
                == b"# Guide\n"
    );
}

#[test]
fn create_file_and_folder_are_atomic_and_show_empty_folders() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);

    let created = service
        .create_file(&project_id, "nested/new.md", "# New\n")
        .expect("create file");
    assert_eq!(created.active_side, DocsActiveSide::Repository);
    assert!(created.revision_created);
    assert_eq!(
        fs::read(repository.path().join("docs").join("nested/new.md")).expect("new file"),
        b"# New\n"
    );
    let duplicate = service
        .create_file(&project_id, "nested/new.md", "# Replacement\n")
        .expect_err("existing file must not be overwritten");
    assert_eq!(duplicate.code, AppErrorCode::Conflict);
    assert_eq!(
        fs::read(repository.path().join("docs").join("nested/new.md")).expect("unchanged file"),
        b"# New\n"
    );

    let folder = service
        .create_folder(&project_id, "empty/child")
        .expect("create folder");
    assert_eq!(folder.active_side, DocsActiveSide::Repository);
    assert!(repository.path().join("docs/empty/child").is_dir());
    let duplicate_folder = service
        .create_folder(&project_id, "empty/child")
        .expect_err("existing folder must not be overwritten");
    assert_eq!(duplicate_folder.code, AppErrorCode::Conflict);

    let manifest = DocsService::new(&database)
        .scan_manifest(&project_id)
        .expect("scan manifest");
    assert!(manifest.folders.contains(&"empty".to_owned()));
    assert!(manifest.folders.contains(&"empty/child".to_owned()));

    let traversal = service
        .create_file(&project_id, "../escape.md", "# Escape\n")
        .expect_err("traversal must be rejected");
    assert_eq!(traversal.code, AppErrorCode::PathOutsideRoot);
    let binary = service
        .create_file(&project_id, "asset.bin", "not markdown")
        .expect_err("non-Markdown creation must be rejected");
    assert_eq!(binary.code, AppErrorCode::DocsEdit);
}

#[test]
fn revision_retention_is_bounded_deduplicated_and_pinned_versions_survive() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# v0\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    let mut document = open_document(&service, &project_id, "guide.md");
    for index in 1..=35 {
        let source = format!("# v{index}\n");
        let result = save(&service, &project_id, &document, &source);
        document = DocsEditorDocument {
            content_hash: result.content_hash,
            source,
            ..document
        };
    }
    assert_eq!(table_count(&database, "file_versions"), 30);

    let connection = Connection::open(database.file_path()).expect("inspect versions");
    let pinned_id: String = connection
        .query_row(
            "SELECT id FROM file_versions ORDER BY sequence ASC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .expect("read oldest version");
    drop(connection);
    service
        .set_version_pinned(&pinned_id, true)
        .expect("pin version");
    for index in 36..=40 {
        let source = format!("# v{index}\n");
        let result = save(&service, &project_id, &document, &source);
        document = DocsEditorDocument {
            content_hash: result.content_hash,
            source,
            ..document
        };
    }
    let connection = Connection::open(database.file_path()).expect("inspect retained versions");
    let pinned_exists: i64 = connection
        .query_row(
            "SELECT count(*) FROM file_versions WHERE id = ?1",
            params![pinned_id],
            |row| row.get(0),
        )
        .expect("read pinned version");
    assert_eq!(pinned_exists, 1);
    let unpinned: i64 = connection
        .query_row(
            "SELECT count(*) FROM file_versions WHERE pinned = 0",
            [],
            |row| row.get(0),
        )
        .expect("count unpinned versions");
    assert_eq!(unpinned, 30);

    let dedupe_data = tempfile::tempdir().expect("dedupe data directory");
    let dedupe_repository = tempfile::tempdir().expect("dedupe repository");
    write_file(
        &dedupe_repository.path().join("docs"),
        "guide.md",
        b"# v0\n",
    );
    let dedupe_database =
        AppDatabase::open_in_data_dir(dedupe_data.path()).expect("open dedupe database");
    let dedupe_project = repository_project(&dedupe_database, dedupe_repository.path(), true);
    let dedupe_service = DocsEditService::new(&dedupe_database);
    let mut dedupe_document = open_document(&dedupe_service, &dedupe_project, "guide.md");
    for source in ["# v1\n", "# v2\n", "# v0\n", "# v1\n"] {
        let result = save(&dedupe_service, &dedupe_project, &dedupe_document, source);
        dedupe_document = DocsEditorDocument {
            content_hash: result.content_hash,
            source: source.to_owned(),
            ..dedupe_document
        };
    }
    assert_eq!(table_count(&dedupe_database, "file_versions"), 3);
}

#[test]
fn store_only_projects_edit_the_project_store_copy_without_a_repository_baseline() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project = create_project(&database);
    let service = DocsEditService::new(&database);
    let created = service
        .create_file(&project.id, "notes.md", "# Notes\n")
        .expect("create store-only file");
    assert_eq!(created.active_side, DocsActiveSide::ProjectStore);
    assert!(!created.backup_pending);
    let document = open_document(&service, &project.id, "notes.md");
    assert_eq!(document.active_side, DocsActiveSide::ProjectStore);
    let saved = save(&service, &project.id, &document, "# Notes\n\nUpdated.\n");
    assert!(!saved.backup_pending);
    assert_eq!(table_count(&database, "docs_baselines"), 0);
    assert_eq!(
        fs::read(project_store(&database, &project.id).join("docs/notes.md"))
            .expect("store-only document"),
        b"# Notes\n\nUpdated.\n"
    );
}

#[test]
fn repository_projects_require_a_backup_before_editing_or_creating() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), false);
    let service = DocsEditService::new(&database);

    let error = service
        .open(&project_id, "guide.md")
        .expect_err("editing requires a backup");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    let create = service
        .create_file(&project_id, "new.md", "# New\n")
        .expect_err("creating requires a backup");
    assert_eq!(create.code, AppErrorCode::DocsEdit);
    assert!(!repository.path().join("docs").join("new.md").exists());
}

#[test]
fn side_becoming_unavailable_blocks_the_save_and_preserves_the_buffer() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    let document = open_document(&service, &project_id, "guide.md");
    fs::remove_dir_all(repository.path().join("docs")).expect("remove repository docs");
    let error = service
        .save(
            &project_id,
            "guide.md",
            DocsActiveSide::Repository,
            &document.content_hash,
            "# Buffer\n",
        )
        .expect_err("unavailable side must block the save");
    assert_eq!(error.code, AppErrorCode::SaveBlocked);
    assert_eq!(table_count(&database, "blocked_saves"), 1);
}

#[test]
fn bom_and_crlf_source_is_preserved_byte_for_byte() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let source = b"\xEF\xBB\xBF# BOM\r\n\r\nBody.\r\n".to_vec();
    write_file(&repository.path().join("docs"), "bom.md", &source);
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    let document = open_document(&service, &project_id, "bom.md");
    assert_eq!(
        document.encoding,
        merlin::services::docs::DocsEncoding::Utf8Bom
    );
    assert!(document.source.starts_with('\u{feff}'));
    assert!(document.source.contains("\r\n"));
    let edited = "\u{feff}# BOM\r\n\r\nBody.\r\n\r\nMore.\r\n";
    save(&service, &project_id, &document, edited);
    let bytes = fs::read(repository.path().join("docs").join("bom.md")).expect("saved BOM file");
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert_eq!(String::from_utf8(bytes).expect("UTF-8"), edited);
}

#[test]
fn crlf_files_stay_crlf_and_lf_files_stay_lf_even_if_the_browser_normalizes() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(
        &repository.path().join("docs"),
        "crlf.md",
        b"# CRLF\r\n\r\nBody.\r\n",
    );
    write_file(&repository.path().join("docs"), "lf.md", b"# LF\n\nBody.\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);

    let crlf = open_document(&service, &project_id, "crlf.md");
    save(
        &service,
        &project_id,
        &crlf,
        "# CRLF\n\nEdited from a browser textarea.\n",
    );
    let crlf_bytes = fs::read(repository.path().join("docs").join("crlf.md")).expect("CRLF result");
    assert_eq!(
        crlf_bytes,
        b"# CRLF\r\n\r\nEdited from a browser textarea.\r\n"
    );

    let lf = open_document(&service, &project_id, "lf.md");
    save(
        &service,
        &project_id,
        &lf,
        "# LF\r\n\r\nEdited from a CRLF paste.\r\n",
    );
    let lf_bytes = fs::read(repository.path().join("docs").join("lf.md")).expect("LF result");
    assert_eq!(lf_bytes, b"# LF\n\nEdited from a CRLF paste.\n");
}

#[test]
fn mixed_line_endings_are_refused_without_changing_the_file() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    let mixed = b"# Mixed\r\nSecond\nThird\r\n";
    write_file(&repository.path().join("docs"), "mixed.md", mixed);
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    let document = open_document(&service, &project_id, "mixed.md");
    let error = service
        .save(
            &project_id,
            "mixed.md",
            document.active_side,
            &document.content_hash,
            "# Mixed\nSecond\nThird\n",
        )
        .expect_err("mixed line endings must be refused");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    assert_eq!(
        fs::read(repository.path().join("docs").join("mixed.md")).expect("mixed file"),
        mixed
    );
}

#[test]
fn oversized_saves_are_rejected_without_changing_the_file() {
    let data = tempfile::tempdir().expect("temporary data directory");
    let repository = tempfile::tempdir().expect("temporary repository");
    write_file(&repository.path().join("docs"), "guide.md", b"# Guide\n");
    let database = AppDatabase::open_in_data_dir(data.path()).expect("open database");
    let project_id = repository_project(&database, repository.path(), true);
    let service = DocsEditService::new(&database);
    let document = open_document(&service, &project_id, "guide.md");
    let oversized = "a".repeat(MAX_DOCUMENT_BYTES as usize + 1);
    let error = service
        .save(
            &project_id,
            "guide.md",
            document.active_side,
            &document.content_hash,
            &oversized,
        )
        .expect_err("oversized save must be rejected");
    assert_eq!(error.code, AppErrorCode::DocsEdit);
    assert_eq!(
        fs::read(repository.path().join("docs").join("guide.md")).expect("source unchanged"),
        b"# Guide\n"
    );
}
