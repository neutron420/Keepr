use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::UiPreferences;
use crate::theme::{BorderMode, ColorProfile};

/// Non-sensitive TUI runtime preferences persisted cleanly across launches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedPrefs {
    pub idle_timeout_secs: u64,
    pub color_profile: ColorProfile,
    pub border_mode: BorderMode,
    pub reduced_motion: bool,
    pub mouse_enabled: bool,
}

impl Default for PersistedPrefs {
    fn default() -> Self {
        let ui = UiPreferences::default();
        Self {
            idle_timeout_secs: 900,
            color_profile: ui.color_profile,
            border_mode: ui.border_mode,
            reduced_motion: ui.reduced_motion,
            mouse_enabled: ui.mouse_enabled,
        }
    }
}

impl PersistedPrefs {
    pub fn default_path() -> PathBuf {
        let app_data = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(app_data).join("Keepr").join("tui-prefs.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut parsed: Self = serde_json::from_str(&raw).unwrap_or_default();
        parsed.idle_timeout_secs = parsed.idle_timeout_secs.clamp(60, 3600);
        parsed
    }

    pub fn save(&self, path: &Path) {
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = vault_platform::write_private_file_atomic(path, &json, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_and_clamps_non_sensitive_prefs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tui-prefs.json");

        assert_eq!(
            PersistedPrefs::load_or_default(&path),
            PersistedPrefs::default()
        );

        let custom = PersistedPrefs {
            idle_timeout_secs: 1800,
            color_profile: ColorProfile::Ansi16,
            border_mode: BorderMode::Ascii,
            reduced_motion: true,
            mouse_enabled: false,
        };
        custom.save(&path);

        let loaded = PersistedPrefs::load_or_default(&path);
        assert_eq!(loaded, custom);

        std::fs::write(&path, r#"{"idle_timeout_secs": 5, "color_profile": "TrueColor", "border_mode": "Unicode", "reduced_motion": false, "mouse_enabled": true}"#).unwrap();
        let clamped = PersistedPrefs::load_or_default(&path);
        assert_eq!(clamped.idle_timeout_secs, 60);
    }
}
