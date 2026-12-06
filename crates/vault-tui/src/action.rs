use std::time::{Duration, Instant};

use crate::router::ScreenId;
use crate::security::sanitize_terminal_text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct ToastNotification {
    pub level: NotificationLevel,
    pub message: String,
    pub expires_at: Instant,
}

impl ToastNotification {
    pub fn new(level: NotificationLevel, message: impl AsRef<str>, ttl: Duration) -> Self {
        Self {
            level,
            message: sanitize_terminal_text(message.as_ref()),
            expires_at: Instant::now() + ttl,
        }
    }

    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }
}

/// High-level commands dispatched by UI panels, command palette, or shortcuts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppAction {
    Navigate(ScreenId),
    ToggleCommandPalette,
    ToggleHelp,
    FocusSidebar,
    FocusMain,
    LockVault,
    Quit,
}
