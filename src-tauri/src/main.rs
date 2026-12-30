#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod artwork;
mod installer;
mod manage;
mod live;
mod elevate;
mod platform;
mod runtime;
mod saves;
mod studio;
mod state;
mod updates;

use mf_core::paths::AppPaths;
use mf_db::Db;
use state::{AppState, Inner};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{Manager, RunEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

fn fatal(app: &tauri::AppHandle, message: &str) {
    app.dialog().message(message).title("ModForge could not start").kind(MessageDialogKind::Error).blocking_show();
}

fn main() {
    // Elevated helper mode: do one approved operation and exit, without opening a window. See elevate.rs.
    if let Some(code) = elevate::helper_entry() { std::process::exit(code); }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().data_dir()?.join("ModForge");
            let paths = AppPaths::new(data_dir);
            if let Err(e) = paths.ensure() {
                fatal(app.handle(), &format!("{e}"));
                return Err(e.to_string().into());
            }

            // Open the database first so the saved log level can be applied.
            let db = Db::open(&paths.db_path);
            let level = db
                .as_ref()
                .ok()
                .and_then(|d| d.get_setting("log_level").ok().flatten())
                .unwrap_or_else(|| "info".into());
            let guard = mf_log::init(&paths.log_dir, &level).ok();
            tracing::info!(version = mf_core::APP_VERSION, "application startup");

            let db = match db {
                Ok(db) => db,
                Err(e) => {
                    tracing::error!(error = %e, "database failure at startup");
                    fatal(
                        app.handle(),
                        &format!("The ModForge database could not be opened.\n\n{e}\n\nLogs are in:\n{}", paths.log_dir.display()),
                    );
                    return Err(e.to_string().into());
                }
            };
            for a in mf_games::adapters() {
                let info = a.info();
                db.upsert_game(info.id, info.name)?;
            }
            mf_core::elevate::sweep(&paths.data_dir, mf_core::elevate::now());
            let schema = db.schema_version().unwrap_or(0);
            tracing::info!(schema, "database ready");

            let inner = Inner {
                db,
                paths,
                backup_plans: Mutex::new(HashMap::new()),
                restore_plans: Mutex::new(HashMap::new()),
                studio_plans: Mutex::new(state::StudioPlans::default()),
                log_guard: Mutex::new(guard),
            };
            inner.activity("info", "app", &format!("ModForge {} started", mf_core::APP_VERSION));
            match mf_studio::mods::flag_interrupted(&inner.db) {
                Ok(0) => {}
                Ok(n) => inner.activity("warn", "studio", &format!("{n} unfinished operation(s) from the last session need recovery. Open Game File Studio, History.")),
                Err(e) => tracing::error!(error = %e, "could not check for interrupted operations"),
            }
            // A profile switch that was running when ModForge stopped is rolled back and verified now, before anything else can change mods.
            {
                let dirs: Vec<(String, std::path::PathBuf)> = inner.db.list_installations().unwrap_or_default().into_iter()
                    .filter(|i| i.validated).map(|i| (i.game_id, std::path::PathBuf::from(i.path))).collect();
                let dir_for = |g: &str| dirs.iter().find(|(id, _)| id == g).map(|(_, p)| p.clone());
                match mf_installer::switch::recover_open(&inner.db, &inner.backup_root(), &dir_for) {
                    Ok(rs) => for r in rs { inner.activity(if r.complete { "info" } else { "warn" }, "installer", &format!("Profile switch to \"{}\": {}", r.profile_name, r.detail)); },
                    Err(e) => tracing::error!(error = %e, "could not recover profile switches"),
                }
            }
            app.manage(AppState(Arc::new(inner)));
            app.manage(updates::Pending::default());
            updates::settle(app.handle());
            // Fetch any missing game artwork in the background; the UI is told as images arrive.
            artwork::kick(app.handle(), app.state::<AppState>().inner().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            platform::integrations_list,
            platform::open_link,
            updates::update_status,
            updates::update_check,
            updates::update_install,
            updates::update_restart,
            commands::get_settings,
            commands::set_setting,
            commands::overview,
            commands::list_activity,
            commands::diagnostics,
            commands::open_location,
            commands::list_games,
            commands::scan_games,
            commands::validate_game_path,
            commands::add_installation,
            commands::remove_installation,
            commands::list_profiles,
            commands::create_profile,
            commands::delete_profile,
            commands::backup_plan,
            commands::backup_execute,
            commands::backup_list,
            commands::backup_verify,
            commands::restore_plan,
            commands::restore_execute,
            saves::saves_overview,
            saves::saves_paths,
            saves::saves_history,
            saves::saves_touch,
            saves::saves_key_status,
            saves::saves_key_import,
            saves::saves_key_remove,
            saves::saves_decode,
            runtime::runtime_status,
            runtime::runtime_plan,
            runtime::runtime_apply,
            runtime::runtime_verify,
            runtime::runtime_open_logs,
            runtime::runtime_auto_plan,
            runtime::runtime_auto_apply,
            runtime::runtime_export_diagnostics,
            runtime::runtime_safe_mode,
            live::live_game_changes,
            live::live_status,
            live::live_clear_recovery,
            runtime::loader_status,
            runtime::loader_restore,
            runtime::loader_set_safe_mode,
            runtime::loader_reset_crash_history,
            saves::saves_recently_opened,
            saves::saves_report,
            saves::saves_scan,
            saves::saves_list,
            saves::saves_pc_capabilities,
            saves::saves_scan_game,
            saves::saves_locations,
            saves::saves_hex,
            saves::saves_duplicate,
            saves::saves_backup_index,
            saves::saves_compare_backup,
            saves::saves_inspect,
            saves::saves_import,
            saves::saves_export,
            saves::saves_compare,
            saves::saves_remove,
            saves::saves_backup_plan,
            saves::saves_backup_execute,
            saves::saves_backups,
            saves::saves_restore_execute,
            studio::studio_context,
            studio::studio_list_dir,
            studio::studio_search,
            studio::studio_file_info,
            studio::studio_file_hash,
            studio::studio_export_file,
            studio::studio_compare,
            studio::studio_archive_list,
            studio::studio_file_backups,
            studio::studio_file_path,
            studio::mods_folder_plan,
            studio::mods_folder_execute,
            studio::mods_folder_verify,
            studio::rpf_open,
            studio::rpf_preview,
            studio::rpf_extract,
            studio::workspace_inspect,
            studio::workspace_estimate,
            studio::workspace_repair_file,
            studio::workspace_backup,
            studio::workspace_backups,
            studio::workspace_restore,
            studio::workspace_remove_plan,
            studio::workspace_remove,
            studio::mod_import,
            studio::mod_list,
            studio::mod_install_plan,
            studio::mod_install_execute,
            studio::mod_uninstall_plan,
            studio::mod_uninstall_execute,
            studio::mod_remove,
            studio::operations_list,
            studio::operation_recover,
            studio::operation_files,
            installer::pkg_inspect,
            installer::pkg_import,
            installer::mod_details,
            installer::smart_preflight,
            installer::smart_install,
            installer::smart_uninstall_plan,
            installer::smart_uninstall_execute,
            installer::conflicts_scan,
            installer::updates_find,
            installer::update_preview,
            installer::update_apply,
            installer::mod_versions,
            installer::updates_log,
            installer::repair_scan,
            installer::repair_plan,
            installer::repair_execute,
            installer::repair_recover,
            installer::repair_revalidate,
            installer::repair_log,
            installer::profile_txn_list,
            installer::game_running_check,
            installer::pkg_suggest,
            installer::pkg_import_at,
            installer::game_adapters,
            installer::mod_profiles_list,
            installer::mod_profile_create,
            installer::mod_profile_edit,
            installer::mod_profile_delete,
            installer::mod_profile_plan,
            installer::mod_profile_apply,
            manage::games_overview,
            artwork::artwork_all,
            artwork::artwork_status,
            artwork::artwork_refresh,
            artwork::artwork_alternatives,
            artwork::artwork_choose,
            artwork::artwork_restore,
            artwork::artwork_clear_cache,
            artwork::artwork_set_key,
            artwork::banner_load,
            commands::set_settings_many,
            manage::cover_set,
            manage::cover_clear,
            manage::scan_preview,
            manage::scan_add,
            manage::identify_folder,
            manage::add_game,
            manage::locate_folder,
            manage::game_summary,
            manage::graphics_read,
            manage::graphics_plan,
            manage::graphics_apply,
            manage::graphics_history,
            manage::graphics_restore,
            manage::launch_config,
            manage::launch_save,
            manage::prelaunch_run,
            manage::game_launch,
            manage::launch_history,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the ModForge application");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = handle.try_state::<AppState>() {
                state.0.activity("info", "app", "ModForge shut down");
                // Dropping the guard flushes the log file.
                if let Ok(mut g) = state.0.log_guard.lock() {
                    g.take();
                }
            }
        }
    });
}
