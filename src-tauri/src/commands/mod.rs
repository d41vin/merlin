pub mod docs;
pub mod layout;
pub mod projects;
pub mod settings;

pub use docs::{
    docs_backup_defer, docs_backup_enroll, docs_backup_refresh, docs_backup_status,
    docs_conflicts_list, docs_document_read, docs_editor_open, docs_editor_save, docs_file_create,
    docs_folder_create, docs_manifest_get, docs_manifest_scan, docs_propagate, docs_reconcile,
    docs_sync_recover, docs_watch_start, docs_watch_stop, DocsWatcherState,
};
pub use layout::{preflight_get_layout, preflight_save_layout};
pub use projects::{
    docs_root_confirm, docs_root_create, docs_root_detect, docs_root_skip, project_create,
    project_get, projects_list, repository_connect,
};
pub use settings::{
    settings_get, settings_set_density, settings_set_reduce_motion, settings_set_theme,
};
