#[cfg(not(windows))]
compile_error!("vault-tui targets Windows 10 and Windows 11 exclusively.");

pub mod action;
pub mod app;
pub mod components;
pub mod error;
pub mod event;
pub mod prefs;
pub mod render;
pub mod router;
pub mod screens;
pub mod security;
pub mod services;
pub mod state;
pub mod terminal;
pub mod theme;

use std::path::PathBuf;

pub use error::TuiError;

/// Launch configuration passed from `vault tui`.
#[derive(Clone, Debug)]
pub struct LaunchConfig {
    pub vault_path: PathBuf,
    pub key_file: Option<PathBuf>,
}

/// Runs the interactive Keepr terminal user interface on Windows.
pub fn run(config: LaunchConfig) -> Result<(), TuiError> {
    app::run_app(config)
}
