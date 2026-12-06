/// Navigation screens supported by the Keepr TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenId {
    Unlock,
    Overview,
    Projects,
    Secrets,
    Run,
    Import,
    Export,
    Backup,
    Settings,
}

/// Ordered sidebar routes accessible while unlocked.
pub const NAV_SCREENS: [ScreenId; 8] = [
    ScreenId::Overview,
    ScreenId::Projects,
    ScreenId::Secrets,
    ScreenId::Run,
    ScreenId::Import,
    ScreenId::Export,
    ScreenId::Backup,
    ScreenId::Settings,
];

impl ScreenId {
    pub fn label(self) -> &'static str {
        match self {
            ScreenId::Unlock => "Unlock",
            ScreenId::Overview => "Overview",
            ScreenId::Projects => "Projects",
            ScreenId::Secrets => "Secrets",
            ScreenId::Run => "Run",
            ScreenId::Import => "Import",
            ScreenId::Export => "Export",
            ScreenId::Backup => "Backup",
            ScreenId::Settings => "Settings",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ScreenId::Unlock => "Authenticate or initialize vault",
            ScreenId::Overview => "Session health, format & quick actions",
            ScreenId::Projects => "Create, select, rename & organize projects",
            ScreenId::Secrets => "View, add, edit & temporarily reveal variables",
            ScreenId::Run => "Run local commands with ephemeral RAM env injection",
            ScreenId::Import => "Parse, preview & merge .env files safely",
            ScreenId::Export => "Write owner-only private .env exports",
            ScreenId::Backup => "Create, inspect & restore encrypted vault backups",
            ScreenId::Settings => "Idle timeout, appearance, keybindings & runtime info",
        }
    }

    pub fn nav_index(self) -> Option<usize> {
        NAV_SCREENS.iter().position(|&s| s == self)
    }

    pub fn from_number_key(ch: char) -> Option<Self> {
        match ch {
            '1' => Some(ScreenId::Overview),
            '2' => Some(ScreenId::Projects),
            '3' => Some(ScreenId::Secrets),
            '4' => Some(ScreenId::Run),
            '5' => Some(ScreenId::Import),
            '6' => Some(ScreenId::Export),
            '7' => Some(ScreenId::Backup),
            '8' => Some(ScreenId::Settings),
            _ => None,
        }
    }
}
