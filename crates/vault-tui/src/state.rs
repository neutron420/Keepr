use std::path::PathBuf;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::action::{NotificationLevel, ToastNotification};
use crate::router::{ScreenId, NAV_SCREENS};
use crate::security::{RevealedSecret, SecureTextBuffer};
use crate::services::{
    BackupDetails, ConflictStrategy, EnvImportPreview, ProjectSummary, RunOutcome,
    SecretMetadataRow, VaultOverview,
};
use crate::theme::{BorderMode, ColorProfile, Theme};

/// Focus target inside the main application shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellFocus {
    Sidebar,
    Main,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthMode {
    Password,
    RecoveryCode,
    SetupNewVault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlockField {
    PasswordOrCode,
    ConfirmPassword,
    KeyFilePath,
    Submit,
}

/// Plaintext-free state for the Unlock / Setup view (credentials held only in `SecureTextBuffer`).
pub struct UnlockState {
    pub mode: AuthMode,
    pub focus: UnlockField,
    pub secret_input: SecureTextBuffer,
    pub confirm_input: SecureTextBuffer,
    pub key_file_input: String,
    pub key_file_cursor: usize,
    pub mask_input: bool,
    pub busy: bool,
    pub busy_label: String,
    pub error: Option<String>,
    pub recovery_code_banner: Option<Zeroizing<String>>,
}

impl Default for UnlockState {
    fn default() -> Self {
        Self {
            mode: AuthMode::Password,
            focus: UnlockField::PasswordOrCode,
            secret_input: SecureTextBuffer::new(),
            confirm_input: SecureTextBuffer::new(),
            key_file_input: String::new(),
            key_file_cursor: 0,
            mask_input: true,
            busy: false,
            busy_label: String::new(),
            error: None,
            recovery_code_banner: None,
        }
    }
}

impl UnlockState {
    pub fn clear_sensitive(&mut self) {
        self.secret_input.clear();
        self.confirm_input.clear();
        self.recovery_code_banner = None;
        self.busy = false;
        self.busy_label.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProjectsViewState {
    pub filter: String,
    pub filter_cursor: usize,
    pub search_active: bool,
    pub selected_index: usize,
    pub env_selected_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretsFocus {
    Search,
    Table,
}

pub struct SecretsViewState {
    pub focus: SecretsFocus,
    pub search: String,
    pub search_cursor: usize,
    pub selected_index: usize,
    pub revealed: Option<RevealedSecret>,
}

impl Default for SecretsViewState {
    fn default() -> Self {
        Self {
            focus: SecretsFocus::Table,
            search: String::new(),
            search_cursor: 0,
            selected_index: 0,
            revealed: None,
        }
    }
}

impl SecretsViewState {
    pub fn clear_revealed(&mut self) {
        self.revealed = None;
    }

    pub fn purge_expired_reveal(&mut self) {
        if let Some(rev) = &self.revealed {
            if Instant::now() >= rev.expires_at {
                self.revealed = None;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunFocus {
    CommandInput,
    LaunchButton,
}

pub struct RunViewState {
    pub focus: RunFocus,
    pub command_input: String,
    pub cursor: usize,
    pub last_outcome: Option<RunOutcome>,
    pub error: Option<String>,
    pub history: Vec<String>,
}

impl Default for RunViewState {
    fn default() -> Self {
        Self {
            focus: RunFocus::CommandInput,
            command_input: String::new(),
            cursor: 0,
            last_outcome: None,
            error: None,
            history: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFocus {
    PathInput,
    StrategyToggle,
    PreviewButton,
    ConfirmButton,
}

pub struct ImportViewState {
    pub focus: ImportFocus,
    pub path_input: String,
    pub cursor: usize,
    pub strategy: ConflictStrategy,
    pub preview: Option<EnvImportPreview>,
    pub pending_vars: Option<Vec<(String, vault_common::SecretString)>>,
    pub selected_row: usize,
    pub error: Option<String>,
    pub last_result: Option<(usize, usize)>,
}

impl Default for ImportViewState {
    fn default() -> Self {
        Self {
            focus: ImportFocus::PathInput,
            path_input: ".env".to_string(),
            cursor: 4,
            strategy: ConflictStrategy::Overwrite,
            preview: None,
            pending_vars: None,
            selected_row: 0,
            error: None,
            last_result: None,
        }
    }
}

impl ImportViewState {
    pub fn clear_pending_secrets(&mut self) {
        self.preview = None;
        self.pending_vars = None;
        self.selected_row = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFocus {
    PathInput,
    OverwriteToggle,
    ExportButton,
}

pub struct ExportViewState {
    pub focus: ExportFocus,
    pub path_input: String,
    pub cursor: usize,
    pub allow_overwrite: bool,
    pub error: Option<String>,
    pub last_exported: Option<(PathBuf, usize)>,
}

impl Default for ExportViewState {
    fn default() -> Self {
        Self {
            focus: ExportFocus::PathInput,
            path_input: ".env.export".to_string(),
            cursor: 11,
            allow_overwrite: false,
            error: None,
            last_exported: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupFocus {
    CreatePath,
    CreateButton,
    RestorePath,
    InspectButton,
    RestoreButton,
    RotateRecoveryButton,
}

pub struct BackupViewState {
    pub focus: BackupFocus,
    pub create_path: String,
    pub create_cursor: usize,
    pub restore_path: String,
    pub restore_cursor: usize,
    pub inspected: Option<BackupDetails>,
    pub new_recovery_code: Option<Zeroizing<String>>,
    pub error: Option<String>,
}

impl Default for BackupViewState {
    fn default() -> Self {
        Self {
            focus: BackupFocus::CreatePath,
            create_path: String::new(),
            create_cursor: 0,
            restore_path: String::new(),
            restore_cursor: 0,
            inspected: None,
            new_recovery_code: None,
            error: None,
        }
    }
}

impl BackupViewState {
    pub fn clear_sensitive(&mut self) {
        self.new_recovery_code = None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsRow {
    IdleTimeout,
    ColorProfile,
    BorderMode,
    ReducedMotion,
    MouseCapture,
    ChangePassword,
}

#[derive(Default)]
pub struct SettingsViewState {
    pub selected: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmPurpose {
    DeleteProject,
    DeleteSecret,
    OverwriteExport,
    ApplyConflictImport,
    RestoreBackup,
}

#[derive(Clone, Debug)]
pub struct ConfirmModalState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub dangerous: bool,
    pub purpose: ConfirmPurpose,
    pub subject: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectModalMode {
    Create,
    Rename,
    CreateEnv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectModalFocus {
    PrimaryInput,
    DescriptionInput,
}

pub struct ProjectModalState {
    pub mode: ProjectModalMode,
    pub focus: ProjectModalFocus,
    pub original_name: String,
    pub primary: String,
    pub primary_cursor: usize,
    pub description: String,
    pub desc_cursor: usize,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretModalFocus {
    Key,
    Value,
    Category,
    IsSecretToggle,
}

pub struct SecretModalState {
    pub is_edit: bool,
    pub original_key: Option<String>,
    pub focus: SecretModalFocus,
    pub key: String,
    pub key_cursor: usize,
    pub value: SecureTextBuffer,
    pub mask_value: bool,
    pub category: String,
    pub category_cursor: usize,
    pub is_secret: bool,
    pub error: Option<String>,
}

impl SecretModalState {
    pub fn new_create() -> Self {
        Self {
            is_edit: false,
            original_key: None,
            focus: SecretModalFocus::Key,
            key: String::new(),
            key_cursor: 0,
            value: SecureTextBuffer::new(),
            mask_value: true,
            category: String::new(),
            category_cursor: 0,
            is_secret: true,
            error: None,
        }
    }

    pub fn new_edit(key: &str, is_secret: bool, category: Option<String>) -> Self {
        let cat = category.unwrap_or_default();
        let cat_len = cat.chars().count();
        Self {
            is_edit: true,
            original_key: Some(key.to_string()),
            focus: SecretModalFocus::Value,
            key: key.to_string(),
            key_cursor: key.chars().count(),
            value: SecureTextBuffer::new(),
            mask_value: true,
            category: cat,
            category_cursor: cat_len,
            is_secret,
            error: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordModalFocus {
    NewPassword,
    ConfirmPassword,
}

pub struct PasswordModalState {
    pub focus: PasswordModalFocus,
    pub new_password: SecureTextBuffer,
    pub confirm_password: SecureTextBuffer,
    pub mask_input: bool,
    pub error: Option<String>,
}

impl Default for PasswordModalState {
    fn default() -> Self {
        Self {
            focus: PasswordModalFocus::NewPassword,
            new_password: SecureTextBuffer::new(),
            confirm_password: SecureTextBuffer::new(),
            mask_input: true,
            error: None,
        }
    }
}

#[derive(Default)]
pub struct CommandPaletteState {
    pub query: String,
    pub cursor: usize,
    pub selected: usize,
}

pub enum ModalState {
    None,
    Help,
    CommandPalette(CommandPaletteState),
    Confirm(ConfirmModalState),
    Project(ProjectModalState),
    Secret(SecretModalState),
    PasswordChange(PasswordModalState),
}

/// Visual configuration options exposing genuinely supported runtime controls.
#[derive(Clone, Debug)]
pub struct UiPreferences {
    pub color_profile: ColorProfile,
    pub border_mode: BorderMode,
    pub reduced_motion: bool,
    pub mouse_enabled: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        let profile = if std::env::var_os("NO_COLOR").is_some() {
            ColorProfile::Ansi16
        } else {
            ColorProfile::TrueColor
        };
        Self {
            color_profile: profile,
            border_mode: BorderMode::Unicode,
            reduced_motion: false,
            mouse_enabled: true,
        }
    }
}

/// Root UI state shared across render passes and event handlers.
pub struct AppState {
    pub should_quit: bool,
    pub screen: ScreenId,
    pub focus: ShellFocus,
    pub sidebar_index: usize,
    pub tick_count: u64,
    pub auth_generation: u64,
    pub pending_worker_id: Option<u64>,
    pub next_worker_id: u64,

    pub prefs: UiPreferences,
    pub overview: VaultOverview,
    pub projects: Vec<ProjectSummary>,
    pub active_project: Option<String>,
    pub active_env: String,
    pub secrets: Vec<SecretMetadataRow>,

    pub unlock: UnlockState,
    pub projects_view: ProjectsViewState,
    pub secrets_view: SecretsViewState,
    pub run_view: RunViewState,
    pub import_view: ImportViewState,
    pub export_view: ExportViewState,
    pub backup_view: BackupViewState,
    pub settings_view: SettingsViewState,
    pub modal: ModalState,
    pub toast: Option<ToastNotification>,
}

impl AppState {
    pub fn new(overview: VaultOverview, key_file_hint: Option<PathBuf>) -> Self {
        let mut unlock = UnlockState::default();
        if !overview.vault_exists {
            unlock.mode = AuthMode::SetupNewVault;
        }
        if let Some(kf) = key_file_hint {
            let s = kf.display().to_string();
            unlock.key_file_cursor = s.chars().count();
            unlock.key_file_input = s;
        }
        let default_backup = overview
            .vault_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("vault-backup.devvault")
            .display()
            .to_string();
        let backup_view = BackupViewState {
            create_cursor: default_backup.chars().count(),
            create_path: default_backup,
            ..Default::default()
        };

        Self {
            should_quit: false,
            screen: ScreenId::Unlock,
            focus: ShellFocus::Main,
            sidebar_index: 0,
            tick_count: 0,
            auth_generation: 1,
            pending_worker_id: None,
            next_worker_id: 1,
            prefs: UiPreferences::default(),
            overview,
            projects: Vec::new(),
            active_project: None,
            active_env: "development".to_string(),
            secrets: Vec::new(),
            unlock,
            projects_view: ProjectsViewState::default(),
            secrets_view: SecretsViewState::default(),
            run_view: RunViewState::default(),
            import_view: ImportViewState::default(),
            export_view: ExportViewState::default(),
            backup_view,
            settings_view: SettingsViewState::default(),
            modal: ModalState::None,
            toast: None,
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::new(self.prefs.color_profile, self.prefs.border_mode)
    }

    pub fn allocate_worker_id(&mut self) -> u64 {
        let id = self.next_worker_id;
        self.next_worker_id = self.next_worker_id.saturating_add(1);
        self.pending_worker_id = Some(id);
        id
    }

    pub fn notify(&mut self, level: NotificationLevel, message: impl AsRef<str>) {
        self.toast = Some(ToastNotification::new(
            level,
            message,
            Duration::from_secs(5),
        ));
    }

    pub fn clear_expired_ephemeral(&mut self) {
        self.secrets_view.purge_expired_reveal();
        if let Some(toast) = &self.toast {
            if toast.is_expired() {
                self.toast = None;
            }
        }
    }

    /// Transitions to locked state and purges all transient plaintext & modal secret state.
    pub fn enter_locked_state(&mut self, vault_exists: bool, notice: Option<String>) {
        self.auth_generation = self.auth_generation.saturating_add(1);
        self.pending_worker_id = None;
        self.screen = ScreenId::Unlock;
        self.focus = ShellFocus::Main;
        self.projects.clear();
        self.secrets.clear();
        self.secrets_view.clear_revealed();
        self.import_view.clear_pending_secrets();
        self.backup_view.clear_sensitive();
        self.unlock.clear_sensitive();
        self.unlock.mode = if vault_exists {
            AuthMode::Password
        } else {
            AuthMode::SetupNewVault
        };
        self.unlock.focus = UnlockField::PasswordOrCode;
        self.unlock.error = notice;
        self.close_modal_clearing_secrets();
    }

    pub fn close_modal_clearing_secrets(&mut self) {
        match &mut self.modal {
            ModalState::Secret(s) => s.value.clear(),
            ModalState::PasswordChange(p) => {
                p.new_password.clear();
                p.confirm_password.clear();
            }
            _ => {}
        }
        self.modal = ModalState::None;
    }

    pub fn navigate(&mut self, target: ScreenId) {
        if !self.overview.unlocked && target != ScreenId::Unlock {
            self.screen = ScreenId::Unlock;
            return;
        }
        if self.screen == ScreenId::Secrets && target != ScreenId::Secrets {
            self.secrets_view.clear_revealed();
        }
        if self.screen == ScreenId::Import && target != ScreenId::Import {
            self.import_view.clear_pending_secrets();
        }
        if self.screen == ScreenId::Backup && target != ScreenId::Backup {
            self.backup_view.clear_sensitive();
        }
        self.screen = target;
        if let Some(idx) = target.nav_index() {
            self.sidebar_index = idx;
        }
        self.focus = ShellFocus::Main;
    }

    pub fn filtered_projects(&self) -> Vec<&ProjectSummary> {
        let q = self.projects_view.filter.trim().to_lowercase();
        self.projects
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.description
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            })
            .collect()
    }

    pub fn filtered_secrets(&self) -> Vec<&SecretMetadataRow> {
        let q = self.secrets_view.search.trim().to_lowercase();
        self.secrets
            .iter()
            .filter(|s| {
                q.is_empty()
                    || s.key.to_lowercase().contains(&q)
                    || s.category
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            })
            .collect()
    }

    pub fn available_envs_for_active_project(&self) -> Vec<String> {
        if let Some(proj_name) = &self.active_project {
            if let Some(proj) = self.projects.iter().find(|p| &p.name == proj_name) {
                if !proj.environments.is_empty() {
                    return proj.environments.iter().map(|(e, _)| e.clone()).collect();
                }
            }
        }
        vec![
            "development".to_string(),
            "staging".to_string(),
            "production".to_string(),
        ]
    }

    pub fn cycle_environment(&mut self) {
        let envs = self.available_envs_for_active_project();
        if envs.is_empty() {
            return;
        }
        let pos = envs.iter().position(|e| e == &self.active_env).unwrap_or(0);
        self.active_env = envs[(pos + 1) % envs.len()].clone();
        self.secrets_view.selected_index = 0;
        self.secrets_view.clear_revealed();
    }

    pub fn nav_labels() -> &'static [ScreenId] {
        &NAV_SCREENS
    }
}
