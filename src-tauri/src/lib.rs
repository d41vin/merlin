#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(feature = "production", feature = "test-harness"))]
compile_error!("test-harness cannot be enabled in a production build");

#[cfg(all(
    feature = "custom-protocol",
    not(any(feature = "production", feature = "test-harness"))
))]
compile_error!("custom-protocol builds must explicitly select production or test-harness");

#[cfg(all(
    feature = "production",
    feature = "custom-protocol",
    not(feature = "test-harness")
))]
#[used]
static PRODUCTION_PACKAGE_MARKER: &str = "MERLIN_PRODUCTION_PACKAGE_V1";

pub mod commands;
pub mod db;
pub mod error;
pub mod filesystem;
pub mod security;
pub mod services;

use db::{path::resolve_data_directory, AppDatabase};
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let fallback = app.path().app_data_dir()?;
            let directory = resolve_data_directory(&fallback)?;
            app.manage(AppDatabase::open_in_data_dir(&directory)?);
            app.manage(commands::docs::DocsWatcherState::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::layout::preflight_get_layout,
            commands::layout::preflight_save_layout,
            commands::settings::settings_get,
            commands::settings::settings_set_theme,
            commands::settings::settings_set_density,
            commands::settings::settings_set_reduce_motion,
            commands::overview::overview_snapshot,
            commands::projects::projects_list,
            commands::projects::project_get,
            commands::projects::project_create,
            commands::projects::project_update,
            commands::projects::project_archive,
            commands::projects::project_restore,
            commands::projects::project_set_chatgpt_url,
            commands::projects::repository_connect,
            commands::projects::docs_root_detect,
            commands::projects::docs_root_confirm,
            commands::projects::docs_root_create,
            commands::projects::docs_root_skip,
            commands::todos::todos_list,
            commands::todos::todo_get,
            commands::todos::todo_create,
            commands::todos::todo_update,
            commands::todos::todo_set_status,
            commands::todos::todo_link_doc,
            commands::todos::todo_unlink_doc,
            commands::milestones::milestones_list,
            commands::milestones::milestone_create,
            commands::milestones::milestone_update,
            commands::milestones::milestone_set_status,
            commands::launch_actions::launch_actions_list,
            commands::launch_actions::launch_action_create,
            commands::launch_actions::launch_action_update,
            commands::launch_actions::launch_action_delete,
            commands::launch_actions::launch_action_execute,
            commands::launch_actions::project_open_chatgpt_url,
            commands::launch_actions::resource_launch_actions_list,
            commands::launch_actions::resource_launch_action_create,
            commands::launch_actions::resource_launch_action_update,
            commands::launch_actions::resource_launch_action_enabled,
            commands::launch_actions::resource_launch_action_delete,
            commands::launch_actions::resource_launch_action_execute,
            commands::resources::resources_list,
            commands::resources::resource_get,
            commands::resources::resource_create,
            commands::resources::resource_update,
            commands::resources::resource_claim,
            commands::resources::resource_reference_add,
            commands::resources::resource_reference_remove,
            commands::resources::resource_account_create,
            commands::resources::resource_account_update,
            commands::resources::resource_account_status,
            commands::resources::resource_allowance_create,
            commands::resources::resource_allowance_update,
            commands::resources::resource_allowance_status,
            commands::resources::resource_usage_record_create,
            commands::resources::resource_allowance_verify,
            commands::resources::resource_model_create,
            commands::resources::resource_model_update,
            commands::resources::resource_model_active,
            commands::resources::resource_model_association_add,
            commands::resources::resource_model_association_update,
            commands::resources::resource_model_association_remove,
            commands::resources::resource_allocation_allocate,
            commands::resources::resource_allocation_remove,
            commands::resources::project_resource_allocations_list,
            commands::resources::resource_project_allocations_list,
            commands::resources::resource_archive,
            commands::resources::resource_restore,
            commands::resources::resource_account_archive,
            commands::resources::resource_account_restore,
            commands::resources::resource_allowance_trash,
            commands::resources::resource_allowance_restore,
            commands::resources::resource_trash_list,
            commands::resources::resource_purge,
            commands::resources::resource_account_purge,
            commands::resources::resource_allowance_purge,
            commands::resources::resource_attachment_list,
            commands::resources::resource_attachment_share_candidates,
            commands::resources::resource_attachment_import,
            commands::resources::resource_attachment_reference_add,
            commands::resources::resource_attachment_reference_remove,
            commands::resources::resource_attachment_read,
            commands::resources::resource_attachment_export,
            commands::resources::resource_attachment_quarantine,
            commands::resources::resource_attachment_purge,
            commands::resources::resource_attachment_replace,
            commands::resources::resource_attachment_revisions,
            commands::resources::resource_attachment_revision_restore,
            commands::resources::resource_attachment_trash,
            commands::resources::resource_attachment_trash_list,
            commands::resources::resource_attachment_trash_restore,
            commands::resources::resource_attachment_trash_purge,
            commands::api_keys::api_key_create,
            commands::api_keys::api_key_update_label,
            commands::api_keys::api_key_archive,
            commands::api_keys::api_key_list,
            commands::api_keys::api_key_reveal,
            commands::api_keys::api_key_hide,
            commands::api_keys::api_key_copy,
            commands::activity::activity_list,
            commands::activity::activity_refresh,
            commands::docs::docs_manifest_get,
            commands::docs::docs_manifest_scan,
            commands::docs::docs_document_read,
            commands::docs::docs_backup_status,
            commands::docs::docs_backup_enroll,
            commands::docs::docs_backup_defer,
            commands::docs::docs_backup_refresh,
            commands::docs::docs_editor_open,
            commands::docs::docs_editor_save,
            commands::docs::docs_file_create,
            commands::docs::docs_folder_create,
            commands::docs::docs_reconcile,
            commands::docs::docs_propagate,
            commands::docs::docs_conflicts_list,
            commands::docs::docs_sync_recover,
            commands::docs::docs_conflict_detail,
            commands::docs::docs_conflict_resolve,
            commands::docs::docs_recovery_list,
            commands::docs::docs_recovery_discard,
            commands::docs::docs_trash_list,
            commands::docs::docs_file_delete,
            commands::docs::docs_trash_restore,
            commands::docs::docs_trash_export,
            commands::docs::docs_trash_purge,
            commands::docs::docs_context_acknowledge,
            commands::docs::docs_attachments_list,
            commands::docs::docs_attachment_import,
            commands::docs::docs_attachment_shared_register,
            commands::docs::docs_attachment_reference_add,
            commands::docs::docs_attachment_reference_remove,
            commands::docs::docs_attachment_remove,
            commands::docs::docs_attachment_quarantine,
            commands::docs::docs_attachment_purge,
            commands::docs::docs_attachment_export,
            commands::docs::docs_attachment_read,
            commands::docs::docs_watch_start,
            commands::docs::docs_watch_stop,
        ])
        .run(tauri::generate_context!())
        .expect("Merlin encountered a fatal Tauri runtime error");
}
