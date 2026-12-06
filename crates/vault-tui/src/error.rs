use std::fmt;
use thiserror::Error;
use vault_common::VaultError;

use crate::security::sanitize_terminal_text;

/// Errors surfaced by the Keepr TUI layer.
#[derive(Debug, Error)]
pub enum TuiError {
    #[error("Keepr TUI requires an interactive Windows terminal (TTY) on stdin and stdout.")]
    NotInteractiveTty,

    #[error("{0}")]
    Vault(#[from] VaultError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    InvalidInput(String),
}

impl TuiError {
    /// Returns a terminal-safe single-line representation without ANSI escapes or control chars.
    pub fn display_safe(&self) -> String {
        sanitize_terminal_text(&self.to_string())
    }
}

/// Formats any `VaultError` into a sanitized user-facing error message.
pub fn sanitize_vault_error(err: &VaultError) -> String {
    sanitize_terminal_text(&err.to_string())
}

pub fn format_duration_compact(secs: u64) -> String {
    if secs >= 3600 {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        format!("{}h {:02}m", h, m)
    } else if secs >= 60 {
        let m = secs / 60;
        let s = secs % 60;
        format!("{}m {:02}s", m, s)
    } else {
        format!("{}s", secs)
    }
}

pub fn format_bytes_human(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn format_timestamp_utc(epoch: u64) -> String {
    if epoch == 0 {
        return " - ".to_string();
    }
    let secs = epoch as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        year, month, day, hour, min
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

pub struct RedactedDebug;

impl fmt::Debug for RedactedDebug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}
