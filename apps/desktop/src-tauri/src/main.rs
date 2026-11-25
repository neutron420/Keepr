// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;

use state::AppState;

fn main() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_vault_status,
            commands::setup_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::get_projects,
            commands::create_project,
            commands::delete_project,
            commands::get_secrets,
            commands::reveal_secret,
            commands::set_secret,
            commands::delete_secret,
            commands::import_env,
            commands::export_env,
            commands::change_master_password,
            commands::rotate_recovery_code,
            commands::create_backup,
            commands::reset_vault,
            commands::verify_integrity,
            commands::get_dashboard_metrics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Keepr desktop application");
}
