#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod studio;
mod state;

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
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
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
            app.manage(AppState(Arc::new(inner)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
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
            studio::studio_context,
            studio::studio_list_dir,
            studio::studio_search,
            studio::studio_file_info,
            studio::studio_file_hash,
            studio::studio_export_file,
            studio::mods_folder_plan,
            studio::mods_folder_execute,
            studio::mods_folder_verify,
            studio::mod_import,
            studio::mod_list,
            studio::mod_install_plan,
            studio::mod_install_execute,
            studio::mod_uninstall_plan,
            studio::mod_uninstall_execute,
            studio::mod_remove,
            studio::operations_list,
            studio::operation_recover,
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
