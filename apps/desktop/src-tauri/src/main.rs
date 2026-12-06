#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod clipboard;
mod state;

use state::AppState;
use std::time::Duration;
use tauri::{Emitter, Manager};
use vault_platform::{exclude_window_from_capture, spawn_session_lock_monitor, SessionLockTrigger};

fn lock_reason_label(trigger: SessionLockTrigger) -> &'static str {
    match trigger {
        SessionLockTrigger::SessionLocked => "os_session_lock",
        SessionLockTrigger::SessionLogoff => "os_session_logoff",
        SessionLockTrigger::RemoteDisconnect => "os_remote_disconnect",
        SessionLockTrigger::SystemSuspend => "os_system_suspend",
    }
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::new())
        .setup(|app| {
            #[cfg(windows)]
            if let Some(main_win) = app.get_webview_window("main") {
                if let Ok(hwnd) = main_win.hwnd() {
                    if let Err(err) = exclude_window_from_capture(hwnd.0 as isize) {
                        eprintln!("Warning: could not set capture exclusion: {}", err);
                    }
                }
            }

            let handle_for_os = app.handle().clone();
            if let Err(err) = spawn_session_lock_monitor(move |trigger| {
                let state = handle_for_os.state::<AppState>();
                {
                    let mut session = state.session.lock();
                    if session.is_unlocked() {
                        session.lock();
                    }
                }
                let _ = handle_for_os.emit("vault://locked", lock_reason_label(trigger));
            }) {
                eprintln!("Warning: OS session lock listener inactive: {}", err);
            }

            let handle_for_idle = app.handle().clone();
            std::thread::Builder::new()
                .name("keepr-idle-watchdog".into())
                .spawn(move || loop {
                    std::thread::sleep(Duration::from_secs(5));
                    let state = handle_for_idle.state::<AppState>();
                    let expired = {
                        let mut session = state.session.lock();
                        session.lock_if_expired()
                    };
                    if expired {
                        let _ = handle_for_idle.emit("vault://locked", "idle_timeout");
                    }
                })
                .ok();

            Ok(())
        })
        .on_window_event(|_window, event| {
            #[cfg(windows)]
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                clipboard::clear_current();
            }
        })
        .invoke_handler(tauri::generate_handler![
            clipboard::copy_sensitive_text,
            commands::get_vault_status,
            commands::get_windows_hello_status,
            commands::setup_vault,
            commands::unlock_vault,
            commands::unlock_with_windows_hello,
            commands::enable_windows_hello,
            commands::disable_windows_hello,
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
