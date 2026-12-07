use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use zeroize::Zeroizing;

use crate::action::NotificationLevel;
use crate::components::command_palette::{
    filtered_palette_commands, screen_for_palette_command, PaletteCommandId,
};
use crate::components::secure_input::handle_secure_input_key;
use crate::components::text_input::handle_plain_text_key;
use crate::error::{sanitize_vault_error, TuiError};
use crate::event::{AppEvent, EventBus, WorkerPayload};
use crate::prefs::PersistedPrefs;
use crate::render::render_app;
use crate::router::{ScreenId, NAV_SCREENS};
use crate::security::parse_command_line;
use crate::services::vault_client::execute_injected_command;
use crate::services::{ConflictStrategy, LocalVaultService, RunOutcome};
use crate::state::{
    AppState, AuthMode, BackupFocus, CommandPaletteState, ConfirmModalState, ConfirmPurpose,
    ExportFocus, ImportFocus, ModalState, PasswordModalFocus, PasswordModalState,
    ProjectModalFocus, ProjectModalMode, ProjectModalState, RunFocus, SecretModalFocus,
    SecretModalState, SecretsFocus, ShellFocus, UnlockField,
};
use crate::terminal::TerminalSession;
use crate::LaunchConfig;

const IDLE_TIMEOUT_PRESETS_SECS: [u64; 4] = [300, 900, 1800, 3600];
const SECRET_REVEAL_TTL_SECS: u64 = 10;

pub struct PendingChildCommand {
    pub project: String,
    pub env_name: String,
    pub vars: Vec<(String, vault_common::SecretString)>,
    pub argv: Vec<String>,
}

/// Coordinates application state mutations, background auth tasks, and terminal lifecycle.
pub struct AppController {
    pub state: AppState,
    pub service: LocalVaultService,
    worker_tx: Option<mpsc::Sender<AppEvent>>,
    pending_child: Option<PendingChildCommand>,
    prefs_path: Option<PathBuf>,
    unlock_backoff: vault_session::UnlockBackoff,
}

impl AppController {
    pub fn new(
        service: LocalVaultService,
        key_file_hint: Option<PathBuf>,
        worker_tx: Option<mpsc::Sender<AppEvent>>,
    ) -> Self {
        let mut srv = service;
        let overview = srv.overview();
        let state = AppState::new(overview, key_file_hint);
        Self {
            state,
            service: srv,
            worker_tx,
            pending_child: None,
            prefs_path: None,
            unlock_backoff: vault_session::UnlockBackoff::new(),
        }
    }

    pub fn with_prefs(
        mut service: LocalVaultService,
        key_file_hint: Option<PathBuf>,
        worker_tx: Option<mpsc::Sender<AppEvent>>,
        prefs_path: PathBuf,
    ) -> Self {
        let loaded = PersistedPrefs::load_or_default(&prefs_path);
        service.set_idle_timeout_secs(loaded.idle_timeout_secs);
        let overview = service.overview();
        let mut state = AppState::new(overview, key_file_hint);
        state.prefs.color_profile = loaded.color_profile;
        state.prefs.border_mode = loaded.border_mode;
        state.prefs.reduced_motion = loaded.reduced_motion;
        state.prefs.mouse_enabled = loaded.mouse_enabled;
        Self {
            state,
            service,
            worker_tx,
            pending_child: None,
            prefs_path: Some(prefs_path),
            unlock_backoff: vault_session::UnlockBackoff::new(),
        }
    }

    fn save_prefs(&self) {
        if let Some(path) = &self.prefs_path {
            let snapshot = PersistedPrefs {
                idle_timeout_secs: self.service.idle_timeout_secs(),
                color_profile: self.state.prefs.color_profile,
                border_mode: self.state.prefs.border_mode,
                reduced_motion: self.state.prefs.reduced_motion,
                mouse_enabled: self.state.prefs.mouse_enabled,
            };
            snapshot.save(path);
        }
    }

    pub fn on_tick(&mut self) {
        self.state.tick_count = self.state.tick_count.wrapping_add(1);
        self.state.clear_expired_ephemeral();

        if self.service.poll_idle_expiry() {
            self.state.overview = self.service.overview();
            self.state.enter_locked_state(
                self.state.overview.vault_exists,
                Some("Session locked automatically due to inactivity.".into()),
            );
            return;
        }

        if self.state.overview.unlocked {
            self.state.overview.idle_remaining_secs = self.service.remaining_idle_secs();
        }
    }

    pub fn on_os_session_lock(&mut self) {
        if self.service.is_unlocked() {
            self.lock_now(Some(
                "Vault locked automatically due to Windows lock/suspend event.".into(),
            ));
        }
    }

    pub fn handle_worker_done(
        &mut self,
        request_id: u64,
        auth_generation: u64,
        payload: WorkerPayload,
    ) {
        // Reject any response whose generation or request ID no longer matches the current session.
        if self.state.pending_worker_id != Some(request_id)
            || self.state.auth_generation != auth_generation
        {
            drop(payload);
            return;
        }

        self.state.pending_worker_id = None;
        self.state.unlock.busy = false;
        self.state.unlock.busy_label.clear();

        match payload {
            WorkerPayload::AuthResult(Ok(mut unlocked)) => {
                let rec = unlocked.recovery_code.take();
                let sec_warn = unlocked.security_warning.take();
                if let Err(e) = self.service.apply_unlock_success(unlocked) {
                    self.state.unlock.error = Some(sanitize_vault_error(&e));
                    return;
                }
                self.unlock_backoff.record_success();
                self.state.unlock.secret_input.clear();
                self.state.unlock.confirm_input.clear();
                self.state.unlock.error = None;
                self.refresh_workspace_snapshot();

                if let Some(code) = rec {
                    self.state.unlock.recovery_code_banner = Some(code);
                } else {
                    self.state.navigate(ScreenId::Overview);
                    if let Some(warn) = sec_warn {
                        self.state.notify(NotificationLevel::Warning, warn);
                    } else {
                        self.state
                            .notify(NotificationLevel::Success, "Vault unlocked cleanly");
                    }
                }
            }
            WorkerPayload::AuthResult(Err(err)) => {
                let mut msg = sanitize_vault_error(&err);
                if self.state.unlock.mode != AuthMode::SetupNewVault {
                    if let Some(wait) = self.unlock_backoff.record_failure() {
                        msg = format!("{msg} (cooldown {}s)", wait.as_secs());
                    }
                }
                self.state.unlock.error = Some(msg);
            }
        }
    }

    pub fn refresh_workspace_snapshot(&mut self) {
        self.state.overview = self.service.overview();
        if !self.state.overview.unlocked {
            self.state.projects.clear();
            self.state.secrets.clear();
            return;
        }

        match self.service.list_projects() {
            Ok(projs) => {
                self.state.projects = projs;
                if self
                    .state
                    .active_project
                    .as_ref()
                    .is_none_or(|cur| !self.state.projects.iter().any(|p| &p.name == cur))
                {
                    self.state.active_project = self.state.projects.first().map(|p| p.name.clone());
                }
            }
            Err(e) => {
                self.state
                    .notify(NotificationLevel::Error, sanitize_vault_error(&e));
            }
        }

        self.refresh_secrets_list();
    }

    pub fn refresh_secrets_list(&mut self) {
        if !self.state.overview.unlocked {
            self.state.secrets.clear();
            return;
        }
        let Some(proj) = self.state.active_project.clone() else {
            self.state.secrets.clear();
            return;
        };
        let envs = self.state.available_envs_for_active_project();
        if !envs.contains(&self.state.active_env) {
            if let Some(first) = envs.first() {
                self.state.active_env = first.clone();
            }
        }

        match self
            .service
            .list_secret_metadata(&proj, &self.state.active_env)
        {
            Ok(rows) => {
                self.state.secrets = rows;
                let max_idx = self.state.filtered_secrets().len().saturating_sub(1);
                self.state.secrets_view.selected_index =
                    self.state.secrets_view.selected_index.min(max_idx);
            }
            Err(e) => {
                self.state.secrets.clear();
                self.state
                    .notify(NotificationLevel::Error, sanitize_vault_error(&e));
            }
        }
    }

    pub fn lock_now(&mut self, notice: Option<String>) {
        self.service.lock();
        self.pending_child = None;
        self.state.overview = self.service.overview();
        self.state
            .enter_locked_state(self.state.overview.vault_exists, notice);
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent, terminal_width: u16) {
        if !self.state.prefs.mouse_enabled || !self.state.overview.unlocked {
            return;
        }
        if !matches!(self.state.modal, ModalState::None) {
            return;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.service.touch();
                if terminal_width >= 78 && mouse.column < 18 && mouse.row >= 2 {
                    let idx = (mouse.row - 2) as usize;
                    if let Some(&screen) = NAV_SCREENS.get(idx) {
                        self.state.navigate(screen);
                        if screen == ScreenId::Overview {
                            self.refresh_workspace_snapshot();
                        }
                    }
                }
            }
            MouseEventKind::ScrollDown => match self.state.screen {
                ScreenId::Projects => self.move_projects_selection(1),
                ScreenId::Secrets => self.move_secrets_selection(1),
                _ => {}
            },
            MouseEventKind::ScrollUp => match self.state.screen {
                ScreenId::Projects => self.move_projects_selection(-1),
                ScreenId::Secrets => self.move_secrets_selection(-1),
                _ => {}
            },
            _ => {}
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c')) {
            self.lock_now(None);
            self.state.should_quit = true;
            return;
        }

        if !matches!(self.state.modal, ModalState::None) {
            self.handle_modal_key(key);
            return;
        }

        if key.code == KeyCode::F(1)
            || (key.code == KeyCode::Char('?') && !self.is_typing_in_text_field())
        {
            self.state.modal = ModalState::Help;
            return;
        }

        if (key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('k')))
            || (self.state.overview.unlocked && key.code == KeyCode::F(2))
        {
            self.state.modal = ModalState::CommandPalette(CommandPaletteState::default());
            return;
        }

        if self.state.screen == ScreenId::Unlock || !self.state.overview.unlocked {
            self.handle_unlock_key(key);
            return;
        }

        if self.service.poll_idle_expiry() {
            self.lock_now(Some(
                "Session expired due to inactivity. Please unlock again.".into(),
            ));
            return;
        }

        self.service.touch();
        self.state.overview.idle_remaining_secs = self.service.remaining_idle_secs();

        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('r')) {
            self.sync_disk_now();
            return;
        }

        if key.modifiers.contains(KeyModifiers::ALT) && matches!(key.code, KeyCode::Char('v')) {
            self.state.cycle_environment();
            self.refresh_secrets_list();
            return;
        }

        if key.modifiers.contains(KeyModifiers::ALT) {
            if let KeyCode::Char(c) = key.code {
                if let Some(screen) = ScreenId::from_number_key(c) {
                    self.state.navigate(screen);
                    self.refresh_workspace_snapshot();
                    return;
                }
            }
        }

        if key.code == KeyCode::Esc && self.is_typing_in_text_field() {
            match self.state.screen {
                ScreenId::Projects => self.state.projects_view.search_active = false,
                ScreenId::Secrets => self.state.secrets_view.focus = SecretsFocus::Table,
                _ => self.state.focus = ShellFocus::Sidebar,
            }
            return;
        }

        if key.code == KeyCode::Tab {
            self.handle_tab_navigation(false);
            return;
        }
        if key.code == KeyCode::BackTab {
            self.handle_tab_navigation(true);
            return;
        }

        if !self.is_typing_in_text_field() {
            match key.code {
                KeyCode::Char('q') => {
                    self.lock_now(None);
                    self.state.should_quit = true;
                    return;
                }
                KeyCode::Char('L') => {
                    self.lock_now(Some("Vault locked cleanly.".into()));
                    return;
                }
                KeyCode::Char(':') => {
                    self.state.modal = ModalState::CommandPalette(CommandPaletteState::default());
                    return;
                }
                KeyCode::Char('[') => {
                    self.cycle_project(-1);
                    return;
                }
                KeyCode::Char(']') => {
                    self.cycle_project(1);
                    return;
                }
                KeyCode::Char(c) if ('1'..='8').contains(&c) => {
                    if let Some(screen) = ScreenId::from_number_key(c) {
                        self.state.navigate(screen);
                        if screen == ScreenId::Overview || screen == ScreenId::Projects {
                            self.refresh_workspace_snapshot();
                        } else if screen == ScreenId::Secrets {
                            self.refresh_secrets_list();
                        }
                    }
                    return;
                }
                _ => {}
            }
        }

        if self.state.focus == ShellFocus::Sidebar {
            self.handle_sidebar_key(key);
            return;
        }

        match self.state.screen {
            ScreenId::Unlock => {}
            ScreenId::Overview => self.handle_overview_key(key),
            ScreenId::Projects => self.handle_projects_key(key),
            ScreenId::Secrets => self.handle_secrets_key(key),
            ScreenId::Run => self.handle_run_key(key),
            ScreenId::Import => self.handle_import_key(key),
            ScreenId::Export => self.handle_export_key(key),
            ScreenId::Backup => self.handle_backup_key(key),
            ScreenId::Settings => self.handle_settings_key(key),
        }
    }

    pub fn take_pending_child(&mut self) -> Option<PendingChildCommand> {
        self.pending_child.take()
    }

    pub fn finish_child_run(&mut self, result: vault_common::VaultResult<RunOutcome>) {
        match result {
            Ok(outcome) => {
                self.state.run_view.error = None;
                self.state.run_view.last_outcome = Some(outcome.clone());
                let cmd_text = self.state.run_view.command_input.trim().to_string();
                if !cmd_text.is_empty() && self.state.run_view.history.last() != Some(&cmd_text) {
                    self.state.run_view.history.push(cmd_text);
                }
                let level = if outcome.exit_code == 0 {
                    NotificationLevel::Success
                } else {
                    NotificationLevel::Warning
                };
                self.state.notify(
                    level,
                    format!("Command exited with status {}", outcome.exit_code),
                );
            }
            Err(e) => {
                let msg = sanitize_vault_error(&e);
                self.state.run_view.error = Some(msg.clone());
                self.state.notify(NotificationLevel::Error, msg);
            }
        }

        if self.service.poll_idle_expiry() {
            self.lock_now(Some(
                "Session expired while child command was running.".into(),
            ));
        } else {
            self.refresh_workspace_snapshot();
        }
    }

    fn is_typing_in_text_field(&self) -> bool {
        if self.state.screen == ScreenId::Unlock || self.state.focus == ShellFocus::Sidebar {
            return false;
        }
        match self.state.screen {
            ScreenId::Projects => self.state.projects_view.search_active,
            ScreenId::Secrets => self.state.secrets_view.focus == SecretsFocus::Search,
            ScreenId::Run => self.state.run_view.focus == RunFocus::CommandInput,
            ScreenId::Import => self.state.import_view.focus == ImportFocus::PathInput,
            ScreenId::Export => self.state.export_view.focus == ExportFocus::PathInput,
            ScreenId::Backup => matches!(
                self.state.backup_view.focus,
                BackupFocus::CreatePath | BackupFocus::RestorePath
            ),
            _ => false,
        }
    }

    fn handle_tab_navigation(&mut self, reverse: bool) {
        if self.state.focus == ShellFocus::Sidebar {
            self.state.focus = ShellFocus::Main;
            return;
        }

        match self.state.screen {
            ScreenId::Run => {
                self.state.run_view.focus = match self.state.run_view.focus {
                    RunFocus::CommandInput => RunFocus::LaunchButton,
                    RunFocus::LaunchButton => {
                        if !reverse {
                            self.state.focus = ShellFocus::Sidebar;
                        }
                        RunFocus::CommandInput
                    }
                };
            }
            ScreenId::Import => {
                self.state.import_view.focus = match (self.state.import_view.focus, reverse) {
                    (ImportFocus::PathInput, false) => ImportFocus::StrategyToggle,
                    (ImportFocus::StrategyToggle, false) => ImportFocus::PreviewButton,
                    (ImportFocus::PreviewButton, false) => ImportFocus::ConfirmButton,
                    (ImportFocus::ConfirmButton, false) => {
                        self.state.focus = ShellFocus::Sidebar;
                        ImportFocus::PathInput
                    }
                    (ImportFocus::PathInput, true) => {
                        self.state.focus = ShellFocus::Sidebar;
                        ImportFocus::ConfirmButton
                    }
                    (ImportFocus::StrategyToggle, true) => ImportFocus::PathInput,
                    (ImportFocus::PreviewButton, true) => ImportFocus::StrategyToggle,
                    (ImportFocus::ConfirmButton, true) => ImportFocus::PreviewButton,
                };
            }
            ScreenId::Export => {
                self.state.export_view.focus = match (self.state.export_view.focus, reverse) {
                    (ExportFocus::PathInput, false) => ExportFocus::OverwriteToggle,
                    (ExportFocus::OverwriteToggle, false) => ExportFocus::ExportButton,
                    (ExportFocus::ExportButton, false) => {
                        self.state.focus = ShellFocus::Sidebar;
                        ExportFocus::PathInput
                    }
                    (ExportFocus::PathInput, true) => {
                        self.state.focus = ShellFocus::Sidebar;
                        ExportFocus::ExportButton
                    }
                    (ExportFocus::OverwriteToggle, true) => ExportFocus::PathInput,
                    (ExportFocus::ExportButton, true) => ExportFocus::OverwriteToggle,
                };
            }
            ScreenId::Backup => {
                self.state.backup_view.focus = match (self.state.backup_view.focus, reverse) {
                    (BackupFocus::CreatePath, false) => BackupFocus::CreateButton,
                    (BackupFocus::CreateButton, false) => BackupFocus::RestorePath,
                    (BackupFocus::RestorePath, false) => BackupFocus::InspectButton,
                    (BackupFocus::InspectButton, false) => BackupFocus::RestoreButton,
                    (BackupFocus::RestoreButton, false) => BackupFocus::RotateRecoveryButton,
                    (BackupFocus::RotateRecoveryButton, false) => {
                        self.state.focus = ShellFocus::Sidebar;
                        BackupFocus::CreatePath
                    }
                    (BackupFocus::CreatePath, true) => {
                        self.state.focus = ShellFocus::Sidebar;
                        BackupFocus::RotateRecoveryButton
                    }
                    (BackupFocus::CreateButton, true) => BackupFocus::CreatePath,
                    (BackupFocus::RestorePath, true) => BackupFocus::CreateButton,
                    (BackupFocus::InspectButton, true) => BackupFocus::RestorePath,
                    (BackupFocus::RestoreButton, true) => BackupFocus::InspectButton,
                    (BackupFocus::RotateRecoveryButton, true) => BackupFocus::RestoreButton,
                };
            }
            _ => {
                self.state.focus = ShellFocus::Sidebar;
            }
        }
    }

    fn handle_sidebar_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.state.sidebar_index = if self.state.sidebar_index == 0 {
                    NAV_SCREENS.len() - 1
                } else {
                    self.state.sidebar_index - 1
                };
                self.state.navigate(NAV_SCREENS[self.state.sidebar_index]);
                self.state.focus = ShellFocus::Sidebar;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.state.sidebar_index = (self.state.sidebar_index + 1) % NAV_SCREENS.len();
                self.state.navigate(NAV_SCREENS[self.state.sidebar_index]);
                self.state.focus = ShellFocus::Sidebar;
            }
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
                let target = NAV_SCREENS[self.state.sidebar_index];
                self.state.navigate(target);
                self.refresh_workspace_snapshot();
            }
            _ => {}
        }
    }

    fn handle_unlock_key(&mut self, key: KeyEvent) {
        if self.state.unlock.recovery_code_banner.is_some() {
            if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                self.state.unlock.recovery_code_banner = None;
                self.state.navigate(ScreenId::Overview);
                self.state
                    .notify(NotificationLevel::Success, "Vault initialized and unlocked");
            }
            return;
        }

        if self.state.unlock.busy {
            if key.code == KeyCode::Esc {
                self.state.auth_generation = self.state.auth_generation.saturating_add(1);
                self.state.pending_worker_id = None;
                self.state.unlock.busy = false;
                self.state.unlock.busy_label.clear();
                self.state.unlock.error = Some("Operation cancelled.".into());
            }
            return;
        }

        if key.code == KeyCode::Esc {
            self.state.unlock.clear_sensitive();
            self.state.should_quit = true;
            return;
        }

        if key.code == KeyCode::F(2) && self.state.unlock.mode != AuthMode::SetupNewVault {
            self.state.unlock.mode = match self.state.unlock.mode {
                AuthMode::Password => AuthMode::RecoveryCode,
                AuthMode::RecoveryCode => AuthMode::Password,
                AuthMode::SetupNewVault => AuthMode::SetupNewVault,
            };
            self.state.unlock.focus = UnlockField::PasswordOrCode;
            self.state.unlock.secret_input.clear();
            self.state.unlock.error = None;
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('h')) {
            self.state.unlock.mask_input = !self.state.unlock.mask_input;
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('g'))
            && self.state.unlock.mode == AuthMode::SetupNewVault
            && self.state.unlock.focus == UnlockField::KeyFilePath
        {
            self.generate_setup_key_file();
            return;
        }

        if matches!(key.code, KeyCode::Tab | KeyCode::Down) {
            self.state.unlock.focus = self.next_unlock_field(false);
            return;
        }
        if matches!(key.code, KeyCode::BackTab | KeyCode::Up) {
            self.state.unlock.focus = self.next_unlock_field(true);
            return;
        }

        if key.code == KeyCode::Enter {
            match self.state.unlock.focus {
                UnlockField::PasswordOrCode
                    if self.state.unlock.mode == AuthMode::SetupNewVault =>
                {
                    self.state.unlock.focus = UnlockField::ConfirmPassword;
                }
                _ => self.submit_unlock_or_setup(),
            }
            return;
        }

        match self.state.unlock.focus {
            UnlockField::PasswordOrCode => {
                handle_secure_input_key(&mut self.state.unlock.secret_input, key);
            }
            UnlockField::ConfirmPassword => {
                handle_secure_input_key(&mut self.state.unlock.confirm_input, key);
            }
            UnlockField::KeyFilePath => {
                handle_plain_text_key(
                    &mut self.state.unlock.key_file_input,
                    &mut self.state.unlock.key_file_cursor,
                    key,
                );
            }
            UnlockField::Submit => {}
        }
    }

    fn next_unlock_field(&self, reverse: bool) -> UnlockField {
        let mut order = vec![UnlockField::PasswordOrCode];
        if self.state.unlock.mode == AuthMode::SetupNewVault {
            order.push(UnlockField::ConfirmPassword);
        }
        if self.state.unlock.mode != AuthMode::RecoveryCode {
            order.push(UnlockField::KeyFilePath);
        }
        order.push(UnlockField::Submit);

        let pos = order
            .iter()
            .position(|&f| f == self.state.unlock.focus)
            .unwrap_or(0);
        let next = if reverse {
            if pos == 0 {
                order.len() - 1
            } else {
                pos - 1
            }
        } else {
            (pos + 1) % order.len()
        };
        order[next]
    }

    fn submit_unlock_or_setup(&mut self) {
        self.state.unlock.error = None;
        let kf = self.state.unlock.key_file_input.trim();
        let key_file = if kf.is_empty() {
            None
        } else {
            Some(PathBuf::from(kf))
        };
        if let Some(p) = &key_file {
            self.service.set_key_file(Some(p.clone()));
        } else {
            self.service.set_key_file(None);
        }

        let secret = Zeroizing::new(self.state.unlock.secret_input.as_str().to_string());
        if secret.is_empty() {
            self.state.unlock.error = Some("Credential cannot be empty.".into());
            return;
        }

        if self.state.unlock.mode == AuthMode::SetupNewVault {
            let confirm = Zeroizing::new(self.state.unlock.confirm_input.as_str().to_string());
            if *secret != *confirm {
                self.state.unlock.error = Some("Passwords do not match.".into());
                return;
            }
            if let Err(e) = vault_core::validate_master_password_strength(&secret) {
                self.state.unlock.error = Some(sanitize_vault_error(&e));
                return;
            }
        } else if let Err(err) = self.unlock_backoff.check() {
            self.state.unlock.error = Some(sanitize_vault_error(&err));
            return;
        }

        let vault_path = self.service.vault_path().to_path_buf();
        let mode = self.state.unlock.mode;

        if let Some(tx) = self.worker_tx.clone() {
            let req_id = self.state.allocate_worker_id();
            let auth_gen = self.state.auth_generation;
            self.state.unlock.busy = true;
            self.state.unlock.busy_label = match mode {
                AuthMode::Password => "Deriving key with Argon2id...".into(),
                AuthMode::RecoveryCode => "Verifying recovery key slot...".into(),
                AuthMode::SetupNewVault => "Initializing encrypted vault container...".into(),
            };

            thread::Builder::new()
                .name("keepr-auth-worker".into())
                .spawn(move || {
                    let result = match mode {
                        AuthMode::Password => LocalVaultService::unlock_with_password_blocking(
                            &vault_path,
                            key_file.as_deref(),
                            secret,
                        ),
                        AuthMode::RecoveryCode => {
                            LocalVaultService::unlock_with_recovery_blocking(&vault_path, secret)
                        }
                        AuthMode::SetupNewVault => LocalVaultService::setup_vault_blocking(
                            &vault_path,
                            key_file.as_deref(),
                            secret,
                        ),
                    };
                    let _ = tx.send(AppEvent::WorkerDone {
                        request_id: req_id,
                        auth_generation: auth_gen,
                        payload: Box::new(WorkerPayload::AuthResult(result)),
                    });
                })
                .ok();
        } else {
            let req_id = self.state.allocate_worker_id();
            let auth_gen = self.state.auth_generation;
            let result = match mode {
                AuthMode::Password => LocalVaultService::unlock_with_password_blocking(
                    &vault_path,
                    key_file.as_deref(),
                    secret,
                ),
                AuthMode::RecoveryCode => {
                    LocalVaultService::unlock_with_recovery_blocking(&vault_path, secret)
                }
                AuthMode::SetupNewVault => LocalVaultService::setup_vault_blocking(
                    &vault_path,
                    key_file.as_deref(),
                    secret,
                ),
            };
            self.handle_worker_done(req_id, auth_gen, WorkerPayload::AuthResult(result));
        }
    }

    fn handle_overview_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('n') => self.open_create_project_modal(),
            KeyCode::Char('r') => self.sync_disk_now(),
            KeyCode::Char('v') => {
                self.state.cycle_environment();
                self.refresh_secrets_list();
            }
            _ => {}
        }
    }

    fn handle_projects_key(&mut self, key: KeyEvent) {
        if self.state.projects_view.search_active {
            if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                self.state.projects_view.search_active = false;
                return;
            }
            handle_plain_text_key(
                &mut self.state.projects_view.filter,
                &mut self.state.projects_view.filter_cursor,
                key,
            );
            self.state.projects_view.selected_index = 0;
            return;
        }

        match key.code {
            KeyCode::Char('/') => self.state.projects_view.search_active = true,
            KeyCode::Up | KeyCode::Char('k') => self.move_projects_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_projects_selection(1),
            KeyCode::Enter => {
                if let Some(proj) = self.selected_project_name() {
                    self.state.active_project = Some(proj);
                    self.state.secrets_view.clear_revealed();
                    self.refresh_secrets_list();
                    self.state.navigate(ScreenId::Secrets);
                }
            }
            KeyCode::Char('n') => self.open_create_project_modal(),
            KeyCode::Char('r') => {
                if let Some(proj) = self.selected_project_name() {
                    self.state.modal = ModalState::Project(ProjectModalState {
                        mode: ProjectModalMode::Rename,
                        focus: ProjectModalFocus::PrimaryInput,
                        original_name: proj.clone(),
                        primary: proj.clone(),
                        primary_cursor: proj.chars().count(),
                        description: String::new(),
                        desc_cursor: 0,
                        error: None,
                    });
                }
            }
            KeyCode::Char('e') => {
                if let Some(proj) = self.selected_project_name() {
                    self.state.modal = ModalState::Project(ProjectModalState {
                        mode: ProjectModalMode::CreateEnv,
                        focus: ProjectModalFocus::PrimaryInput,
                        original_name: proj,
                        primary: String::new(),
                        primary_cursor: 0,
                        description: String::new(),
                        desc_cursor: 0,
                        error: None,
                    });
                }
            }
            KeyCode::Char('d') => {
                if let Some(proj) = self.selected_project_name() {
                    self.state.modal = ModalState::Confirm(ConfirmModalState {
                        title: "Delete Project".into(),
                        message: format!(
                            "Permanently delete project '{}' and all its environments and secrets?",
                            proj
                        ),
                        confirm_label: "Delete Project".into(),
                        dangerous: true,
                        purpose: ConfirmPurpose::DeleteProject,
                        subject: proj,
                    });
                }
            }
            _ => {}
        }
    }

    fn handle_secrets_key(&mut self, key: KeyEvent) {
        if self.state.secrets_view.focus == SecretsFocus::Search {
            if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                self.state.secrets_view.focus = SecretsFocus::Table;
                return;
            }
            handle_plain_text_key(
                &mut self.state.secrets_view.search,
                &mut self.state.secrets_view.search_cursor,
                key,
            );
            self.state.secrets_view.selected_index = 0;
            self.state.secrets_view.clear_revealed();
            return;
        }

        match key.code {
            KeyCode::Char('/') => self.state.secrets_view.focus = SecretsFocus::Search,
            KeyCode::Up | KeyCode::Char('k') => self.move_secrets_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_secrets_selection(1),
            KeyCode::Char('v') | KeyCode::Left | KeyCode::Right => {
                self.state.cycle_environment();
                self.refresh_secrets_list();
            }
            KeyCode::Char('n') => self.open_create_project_modal(),
            KeyCode::Char('a') => {
                if self.state.active_project.is_some() {
                    self.state.modal = ModalState::Secret(SecretModalState::new_create());
                } else {
                    self.state.notify(
                        NotificationLevel::Warning,
                        "Select or create a project first (press n)",
                    );
                }
            }
            KeyCode::Char('e') | KeyCode::Enter => {
                if let Some(row) = self.selected_secret_row().cloned() {
                    self.state.secrets_view.clear_revealed();
                    self.state.modal = ModalState::Secret(SecretModalState::new_edit(
                        &row.key,
                        row.is_secret,
                        row.category,
                    ));
                }
            }
            KeyCode::Char('r') => self.toggle_selected_secret_reveal(),
            KeyCode::Char('d') => {
                if let Some(row) = self.selected_secret_row().cloned() {
                    self.state.secrets_view.clear_revealed();
                    self.state.modal = ModalState::Confirm(ConfirmModalState {
                        title: "Delete Variable".into(),
                        message: format!(
                            "Remove '{}' from {} [{}]?",
                            row.key,
                            self.state.active_project.as_deref().unwrap_or(""),
                            self.state.active_env
                        ),
                        confirm_label: "Delete".into(),
                        dangerous: true,
                        purpose: ConfirmPurpose::DeleteSecret,
                        subject: row.key,
                    });
                }
            }
            _ => {}
        }
    }

    fn handle_run_key(&mut self, key: KeyEvent) {
        if self.state.run_view.focus == RunFocus::LaunchButton {
            match key.code {
                KeyCode::Enter | KeyCode::Char(' ') => self.launch_runner_command(),
                KeyCode::Char('v') => {
                    self.state.cycle_environment();
                    self.refresh_secrets_list();
                }
                _ => {}
            }
            return;
        }

        if key.code == KeyCode::Enter {
            self.launch_runner_command();
            return;
        }
        handle_plain_text_key(
            &mut self.state.run_view.command_input,
            &mut self.state.run_view.cursor,
            key,
        );
    }

    fn launch_runner_command(&mut self) {
        self.state.run_view.error = None;
        let Some(proj) = self.state.active_project.clone() else {
            self.state.run_view.error = Some("Select a project before running commands.".into());
            return;
        };

        let argv = match parse_command_line(&self.state.run_view.command_input) {
            Ok(args) => args,
            Err(msg) => {
                self.state.run_view.error = Some(msg);
                return;
            }
        };

        match self
            .service
            .prepare_run_environment(&proj, &self.state.active_env)
        {
            Ok(vars) => {
                self.pending_child = Some(PendingChildCommand {
                    project: proj,
                    env_name: self.state.active_env.clone(),
                    vars,
                    argv,
                });
            }
            Err(e) => {
                self.state.run_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn handle_import_key(&mut self, key: KeyEvent) {
        match self.state.import_view.focus {
            ImportFocus::PathInput => {
                if key.code == KeyCode::Enter {
                    self.run_import_preview();
                    return;
                }
                handle_plain_text_key(
                    &mut self.state.import_view.path_input,
                    &mut self.state.import_view.cursor,
                    key,
                );
            }
            ImportFocus::StrategyToggle => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.state.import_view.strategy = self.state.import_view.strategy.toggle();
                }
            }
            ImportFocus::PreviewButton => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.run_import_preview();
                }
            }
            ImportFocus::ConfirmButton => match key.code {
                KeyCode::Enter | KeyCode::Char(' ') => self.request_import_commit(),
                KeyCode::Up | KeyCode::Char('k') => {
                    self.state.import_view.selected_row =
                        self.state.import_view.selected_row.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let max = self
                        .state
                        .import_view
                        .preview
                        .as_ref()
                        .map(|p| p.entries.len().saturating_sub(1))
                        .unwrap_or(0);
                    self.state.import_view.selected_row =
                        (self.state.import_view.selected_row + 1).min(max);
                }
                _ => {}
            },
        }
    }

    fn run_import_preview(&mut self) {
        self.state.import_view.error = None;
        self.state.import_view.last_result = None;
        let path_str = self.state.import_view.path_input.trim();
        if path_str.is_empty() {
            self.state.import_view.error = Some("Enter a .env file path.".into());
            return;
        }
        let target_proj = self
            .state
            .active_project
            .clone()
            .unwrap_or_else(|| "default".to_string());
        match self.service.preview_env_import(
            &target_proj,
            &self.state.active_env,
            std::path::Path::new(path_str),
        ) {
            Ok((preview, parsed)) => {
                self.state.import_view.preview = Some(preview);
                self.state.import_view.pending_vars = Some(parsed);
                self.state.import_view.selected_row = 0;
                self.state.import_view.focus = ImportFocus::ConfirmButton;
            }
            Err(e) => {
                self.state.import_view.clear_pending_secrets();
                self.state.import_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn request_import_commit(&mut self) {
        let Some(preview) = &self.state.import_view.preview else {
            self.state.import_view.error = Some("Preview a .env file before importing.".into());
            return;
        };
        if preview.conflict_count > 0
            && self.state.import_view.strategy == ConflictStrategy::Overwrite
        {
            self.state.modal = ModalState::Confirm(ConfirmModalState {
                title: "Confirm Overwrite Import".into(),
                message: format!(
                    "Import {} new variable(s) and OVERWRITE {} existing variable(s) in {} [{}]?",
                    preview.new_count,
                    preview.conflict_count,
                    self.state.active_project.as_deref().unwrap_or("default"),
                    self.state.active_env
                ),
                confirm_label: "Import & Overwrite".into(),
                dangerous: true,
                purpose: ConfirmPurpose::ApplyConflictImport,
                subject: String::new(),
            });
            return;
        }
        self.execute_import_commit();
    }

    fn execute_import_commit(&mut self) {
        let Some(vars) = self.state.import_view.pending_vars.take() else {
            return;
        };
        let target_proj = self
            .state
            .active_project
            .clone()
            .unwrap_or_else(|| "default".to_string());
        match self.service.apply_env_import(
            &target_proj,
            &self.state.active_env,
            vars,
            self.state.import_view.strategy,
        ) {
            Ok((imported, skipped)) => {
                self.state.import_view.clear_pending_secrets();
                self.state.import_view.last_result = Some((imported, skipped));
                self.state.active_project = Some(target_proj);
                self.refresh_workspace_snapshot();
                self.state.notify(
                    NotificationLevel::Success,
                    format!("Imported {} variable(s), skipped {}", imported, skipped),
                );
            }
            Err(e) => {
                self.state.import_view.clear_pending_secrets();
                self.state.import_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn handle_export_key(&mut self, key: KeyEvent) {
        match self.state.export_view.focus {
            ExportFocus::PathInput => {
                if key.code == KeyCode::Enter {
                    self.attempt_export(false);
                    return;
                }
                handle_plain_text_key(
                    &mut self.state.export_view.path_input,
                    &mut self.state.export_view.cursor,
                    key,
                );
            }
            ExportFocus::OverwriteToggle => {
                if matches!(key.code, KeyCode::Char(' ') | KeyCode::Enter) {
                    self.state.export_view.allow_overwrite =
                        !self.state.export_view.allow_overwrite;
                }
            }
            ExportFocus::ExportButton => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.attempt_export(false);
                }
            }
        }
    }

    fn attempt_export(&mut self, confirmed: bool) {
        self.state.export_view.error = None;
        self.state.export_view.last_exported = None;
        let Some(proj) = self.state.active_project.clone() else {
            self.state.export_view.error = Some("Select a project to export.".into());
            return;
        };
        let path_str = self.state.export_view.path_input.trim().to_string();
        if path_str.is_empty() {
            self.state.export_view.error = Some("Enter a destination file path.".into());
            return;
        }
        let dest = PathBuf::from(&path_str);
        if dest.exists() && !confirmed {
            if !self.state.export_view.allow_overwrite {
                self.state.export_view.error =
                    Some("File exists. Enable overwrite or confirm replacement.".into());
                return;
            }
            self.state.modal = ModalState::Confirm(ConfirmModalState {
                title: "Overwrite Existing Export File".into(),
                message: format!(
                    "Overwrite '{}' with unencrypted secrets from {} [{}]?",
                    dest.display(),
                    proj,
                    self.state.active_env
                ),
                confirm_label: "Overwrite File".into(),
                dangerous: true,
                purpose: ConfirmPurpose::OverwriteExport,
                subject: path_str,
            });
            return;
        }

        match self.service.export_env_file(
            &proj,
            &self.state.active_env,
            &dest,
            self.state.export_view.allow_overwrite,
        ) {
            Ok(count) => {
                self.state.export_view.last_exported = Some((dest, count));
                self.state.notify(
                    NotificationLevel::Success,
                    format!("Exported {} variables privately", count),
                );
            }
            Err(e) => {
                self.state.export_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn handle_backup_key(&mut self, key: KeyEvent) {
        match self.state.backup_view.focus {
            BackupFocus::CreatePath => {
                if key.code == KeyCode::Enter {
                    self.run_create_backup();
                    return;
                }
                handle_plain_text_key(
                    &mut self.state.backup_view.create_path,
                    &mut self.state.backup_view.create_cursor,
                    key,
                );
            }
            BackupFocus::CreateButton => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.run_create_backup();
                }
            }
            BackupFocus::RestorePath => {
                if key.code == KeyCode::Enter {
                    self.run_inspect_backup();
                    return;
                }
                handle_plain_text_key(
                    &mut self.state.backup_view.restore_path,
                    &mut self.state.backup_view.restore_cursor,
                    key,
                );
            }
            BackupFocus::InspectButton => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.run_inspect_backup();
                }
            }
            BackupFocus::RestoreButton => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.request_restore_backup();
                }
            }
            BackupFocus::RotateRecoveryButton => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.run_rotate_recovery();
                }
            }
        }
    }

    fn run_create_backup(&mut self) {
        self.state.backup_view.error = None;
        let path_str = self.state.backup_view.create_path.trim().to_string();
        let dest = if path_str.is_empty() {
            self.service.default_backup_path()
        } else {
            PathBuf::from(path_str)
        };
        match self.service.create_backup(&dest) {
            Ok(saved) => {
                self.state.backup_view.restore_path = saved.display().to_string();
                self.state.backup_view.restore_cursor =
                    self.state.backup_view.restore_path.chars().count();
                self.state.notify(
                    NotificationLevel::Success,
                    format!("Backup created at {}", saved.display()),
                );
            }
            Err(e) => {
                self.state.backup_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn run_inspect_backup(&mut self) {
        self.state.backup_view.error = None;
        self.state.backup_view.inspected = None;
        let path = self.state.backup_view.restore_path.trim();
        if path.is_empty() {
            self.state.backup_view.error = Some("Enter a backup file path.".into());
            return;
        }
        match LocalVaultService::inspect_backup(std::path::Path::new(path)) {
            Ok(details) => {
                self.state.backup_view.inspected = Some(details);
                self.state.notify(
                    NotificationLevel::Success,
                    "Backup container header verified",
                );
            }
            Err(e) => {
                self.state.backup_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn request_restore_backup(&mut self) {
        let path = self.state.backup_view.restore_path.trim().to_string();
        if path.is_empty() {
            self.state.backup_view.error = Some("Enter a backup file path to restore.".into());
            return;
        }
        if let Err(e) = LocalVaultService::inspect_backup(std::path::Path::new(&path)) {
            self.state.backup_view.error = Some(sanitize_vault_error(&e));
            return;
        }
        self.state.modal = ModalState::Confirm(ConfirmModalState {
            title: "Restore Vault From Backup".into(),
            message: format!(
                "Overwrite active vault at '{}' with backup '{}'? Current session will lock.",
                self.service.vault_path().display(),
                path
            ),
            confirm_label: "Restore & Lock".into(),
            dangerous: true,
            purpose: ConfirmPurpose::RestoreBackup,
            subject: path,
        });
    }

    fn run_rotate_recovery(&mut self) {
        self.state.backup_view.error = None;
        match self.service.rotate_recovery_code() {
            Ok(code) => {
                self.state.backup_view.new_recovery_code = Some(code);
                self.refresh_workspace_snapshot();
                self.state.notify(
                    NotificationLevel::Warning,
                    "Recovery code rotated - record new code before leaving screen",
                );
            }
            Err(e) => {
                self.state.backup_view.error = Some(sanitize_vault_error(&e));
            }
        }
    }

    fn handle_settings_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.state.settings_view.selected = if self.state.settings_view.selected == 0 {
                    5
                } else {
                    self.state.settings_view.selected - 1
                };
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.state.settings_view.selected = (self.state.settings_view.selected + 1) % 6;
            }
            KeyCode::Enter | KeyCode::Char(' ') => match self.state.settings_view.selected {
                0 => {
                    let cur = self.service.idle_timeout_secs();
                    let next = IDLE_TIMEOUT_PRESETS_SECS
                        .iter()
                        .position(|&s| s == cur)
                        .map(|i| {
                            IDLE_TIMEOUT_PRESETS_SECS[(i + 1) % IDLE_TIMEOUT_PRESETS_SECS.len()]
                        })
                        .unwrap_or(900);
                    self.service.set_idle_timeout_secs(next);
                    self.state.overview = self.service.overview();
                    self.save_prefs();
                }
                1 => {
                    self.state.prefs.color_profile = self.state.prefs.color_profile.toggle();
                    self.save_prefs();
                }
                2 => {
                    self.state.prefs.border_mode = self.state.prefs.border_mode.toggle();
                    self.save_prefs();
                }
                3 => {
                    self.state.prefs.reduced_motion = !self.state.prefs.reduced_motion;
                    self.save_prefs();
                }
                4 => {
                    self.state.prefs.mouse_enabled = !self.state.prefs.mouse_enabled;
                    self.save_prefs();
                }
                5 => {
                    self.state.modal = ModalState::PasswordChange(PasswordModalState::default());
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc {
            self.state.close_modal_clearing_secrets();
            return;
        }

        let modal = std::mem::replace(&mut self.state.modal, ModalState::None);
        match modal {
            ModalState::None => {}
            ModalState::Help => {
                if !matches!(key.code, KeyCode::Char('?') | KeyCode::F(1)) {
                    self.state.modal = ModalState::Help;
                }
            }
            ModalState::CommandPalette(mut pal) => {
                let keep = self.handle_palette_key(&mut pal, key);
                if keep {
                    self.state.modal = ModalState::CommandPalette(pal);
                }
            }
            ModalState::Confirm(conf) => {
                if key.code == KeyCode::Enter {
                    self.execute_confirm_modal(conf);
                } else {
                    self.state.modal = ModalState::Confirm(conf);
                }
            }
            ModalState::Project(mut proj) => {
                if self.handle_project_modal_key(&mut proj, key) {
                    self.state.modal = ModalState::Project(proj);
                }
            }
            ModalState::Secret(mut sec) => {
                if self.handle_secret_modal_key(&mut sec, key) {
                    self.state.modal = ModalState::Secret(sec);
                } else {
                    sec.value.clear();
                }
            }
            ModalState::PasswordChange(mut pwd) => {
                if self.handle_password_modal_key(&mut pwd, key) {
                    self.state.modal = ModalState::PasswordChange(pwd);
                } else {
                    pwd.new_password.clear();
                    pwd.confirm_password.clear();
                }
            }
        }
    }

    fn handle_palette_key(&mut self, pal: &mut CommandPaletteState, key: KeyEvent) -> bool {
        let items = filtered_palette_commands(&pal.query, self.state.overview.unlocked);
        match key.code {
            KeyCode::Up => {
                if !items.is_empty() {
                    pal.selected = if pal.selected == 0 {
                        items.len() - 1
                    } else {
                        pal.selected - 1
                    };
                }
                true
            }
            KeyCode::Down => {
                if !items.is_empty() {
                    pal.selected = (pal.selected + 1) % items.len();
                }
                true
            }
            KeyCode::Enter => {
                if let Some(cmd) = items.get(pal.selected) {
                    self.execute_palette_command(cmd.id);
                }
                false
            }
            _ => {
                handle_plain_text_key(&mut pal.query, &mut pal.cursor, key);
                pal.selected = 0;
                true
            }
        }
    }

    fn execute_palette_command(&mut self, id: PaletteCommandId) {
        if let Some(screen) = screen_for_palette_command(id) {
            self.state.navigate(screen);
            self.refresh_workspace_snapshot();
            return;
        }
        match id {
            PaletteCommandId::CycleEnvironment => {
                self.state.cycle_environment();
                self.refresh_secrets_list();
            }
            PaletteCommandId::NewProject => self.open_create_project_modal(),
            PaletteCommandId::AddSecret => {
                if self.state.active_project.is_some() {
                    self.state.navigate(ScreenId::Secrets);
                    self.state.modal = ModalState::Secret(SecretModalState::new_create());
                } else {
                    self.state
                        .notify(NotificationLevel::Warning, "Select a project first");
                }
            }
            PaletteCommandId::RevealSelectedSecret => {
                self.state.navigate(ScreenId::Secrets);
                self.toggle_selected_secret_reveal();
            }
            PaletteCommandId::ReloadFromDisk => self.sync_disk_now(),
            PaletteCommandId::ToggleColorProfile => {
                self.state.prefs.color_profile = self.state.prefs.color_profile.toggle();
                self.save_prefs();
            }
            PaletteCommandId::ToggleBorders => {
                self.state.prefs.border_mode = self.state.prefs.border_mode.toggle();
                self.save_prefs();
            }
            PaletteCommandId::ToggleReducedMotion => {
                self.state.prefs.reduced_motion = !self.state.prefs.reduced_motion;
                self.save_prefs();
            }
            PaletteCommandId::OpenHelp => self.state.modal = ModalState::Help,
            PaletteCommandId::LockVault => self.lock_now(Some("Vault locked cleanly.".into())),
            PaletteCommandId::Quit => {
                self.lock_now(None);
                self.state.should_quit = true;
            }
            _ => {}
        }
    }

    fn execute_confirm_modal(&mut self, conf: ConfirmModalState) {
        match conf.purpose {
            ConfirmPurpose::DeleteProject => match self.service.delete_project(&conf.subject) {
                Ok(()) => {
                    self.refresh_workspace_snapshot();
                    self.state.notify(
                        NotificationLevel::Success,
                        format!("Deleted project '{}'", conf.subject),
                    );
                }
                Err(e) => {
                    self.state
                        .notify(NotificationLevel::Error, sanitize_vault_error(&e));
                }
            },
            ConfirmPurpose::DeleteSecret => {
                if let Some(proj) = self.state.active_project.clone() {
                    match self
                        .service
                        .delete_secret(&proj, &self.state.active_env, &conf.subject)
                    {
                        Ok(_) => {
                            self.refresh_workspace_snapshot();
                            self.state.notify(
                                NotificationLevel::Success,
                                format!("Deleted '{}'", conf.subject),
                            );
                        }
                        Err(e) => {
                            self.state
                                .notify(NotificationLevel::Error, sanitize_vault_error(&e));
                        }
                    }
                }
            }
            ConfirmPurpose::OverwriteExport => self.attempt_export(true),
            ConfirmPurpose::ApplyConflictImport => self.execute_import_commit(),
            ConfirmPurpose::RestoreBackup => {
                match self
                    .service
                    .restore_from_backup(std::path::Path::new(&conf.subject))
                {
                    Ok(()) => {
                        self.lock_now(Some(
                            "Backup restored. Unlock vault to verify restored data.".into(),
                        ));
                    }
                    Err(e) => {
                        self.state.backup_view.error = Some(sanitize_vault_error(&e));
                    }
                }
            }
        }
    }

    fn handle_project_modal_key(&mut self, proj: &mut ProjectModalState, key: KeyEvent) -> bool {
        if key.code == KeyCode::Tab && proj.mode == ProjectModalMode::Create {
            proj.focus = match proj.focus {
                ProjectModalFocus::PrimaryInput => ProjectModalFocus::DescriptionInput,
                ProjectModalFocus::DescriptionInput => ProjectModalFocus::PrimaryInput,
            };
            return true;
        }
        if key.code == KeyCode::Enter {
            let res = match proj.mode {
                ProjectModalMode::Create => {
                    let name = proj.primary.trim().to_string();
                    let r = self
                        .service
                        .create_project(&name, Some(proj.description.clone()));
                    if r.is_ok() {
                        self.state.active_project = Some(name);
                    }
                    r
                }
                ProjectModalMode::Rename => {
                    let new_name = proj.primary.trim().to_string();
                    let r = self.service.rename_project(&proj.original_name, &new_name);
                    if r.is_ok()
                        && self.state.active_project.as_deref() == Some(&proj.original_name)
                    {
                        self.state.active_project = Some(new_name);
                    }
                    r
                }
                ProjectModalMode::CreateEnv => {
                    let env = proj.primary.trim().to_string();
                    let r = self.service.create_environment(&proj.original_name, &env);
                    if r.is_ok() {
                        self.state.active_env = env;
                    }
                    r
                }
            };
            match res {
                Ok(()) => {
                    self.refresh_workspace_snapshot();
                    self.state
                        .notify(NotificationLevel::Success, "Project updated cleanly");
                    return false;
                }
                Err(e) => {
                    proj.error = Some(sanitize_vault_error(&e));
                    return true;
                }
            }
        }

        match proj.focus {
            ProjectModalFocus::PrimaryInput => {
                handle_plain_text_key(&mut proj.primary, &mut proj.primary_cursor, key);
            }
            ProjectModalFocus::DescriptionInput => {
                handle_plain_text_key(&mut proj.description, &mut proj.desc_cursor, key);
            }
        }
        true
    }

    fn handle_secret_modal_key(&mut self, sec: &mut SecretModalState, key: KeyEvent) -> bool {
        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('h')) {
            sec.mask_value = !sec.mask_value;
            return true;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('g')) {
            match vault_crypto::generate_secret_string(32) {
                Ok(generated) => {
                    sec.value.set_from_secret(&generated);
                    sec.error = None;
                    self.state.notify(
                        NotificationLevel::Success,
                        "Generated 32-char CSPRNG secret",
                    );
                }
                Err(e) => sec.error = Some(sanitize_vault_error(&e)),
            }
            return true;
        }
        if key.code == KeyCode::Tab || key.code == KeyCode::BackTab {
            let reverse = key.code == KeyCode::BackTab;
            sec.focus = match (sec.focus, reverse) {
                (SecretModalFocus::Key, false) => SecretModalFocus::Value,
                (SecretModalFocus::Value, false) => SecretModalFocus::Category,
                (SecretModalFocus::Category, false) => SecretModalFocus::IsSecretToggle,
                (SecretModalFocus::IsSecretToggle, false) => {
                    if sec.is_edit {
                        SecretModalFocus::Value
                    } else {
                        SecretModalFocus::Key
                    }
                }
                (SecretModalFocus::Key, true) => SecretModalFocus::IsSecretToggle,
                (SecretModalFocus::Value, true) => {
                    if sec.is_edit {
                        SecretModalFocus::IsSecretToggle
                    } else {
                        SecretModalFocus::Key
                    }
                }
                (SecretModalFocus::Category, true) => SecretModalFocus::Value,
                (SecretModalFocus::IsSecretToggle, true) => SecretModalFocus::Category,
            };
            return true;
        }
        if sec.focus == SecretModalFocus::IsSecretToggle && key.code == KeyCode::Char(' ') {
            sec.is_secret = !sec.is_secret;
            return true;
        }
        if key.code == KeyCode::Enter {
            let Some(proj) = self.state.active_project.clone() else {
                sec.error = Some("No active project.".into());
                return true;
            };
            let res = if sec.is_edit {
                let val_opt = if sec.value.is_empty() {
                    None
                } else {
                    Some(sec.value.to_secret_string())
                };
                self.service.update_secret_metadata_or_value(
                    &proj,
                    &self.state.active_env,
                    sec.original_key.as_deref().unwrap_or(&sec.key),
                    val_opt,
                    sec.is_secret,
                    Some(sec.category.clone()),
                )
            } else {
                if sec.value.is_empty() {
                    sec.error = Some("Secret value cannot be empty.".into());
                    return true;
                }
                self.service.upsert_secret(
                    &proj,
                    &self.state.active_env,
                    &sec.key,
                    sec.value.to_secret_string(),
                    sec.is_secret,
                    Some(sec.category.clone()),
                )
            };

            match res {
                Ok(()) => {
                    sec.value.clear();
                    self.refresh_workspace_snapshot();
                    self.state
                        .notify(NotificationLevel::Success, "Variable saved & encrypted");
                    return false;
                }
                Err(e) => {
                    sec.error = Some(sanitize_vault_error(&e));
                    return true;
                }
            }
        }

        match sec.focus {
            SecretModalFocus::Key => {
                if !sec.is_edit {
                    handle_plain_text_key(&mut sec.key, &mut sec.key_cursor, key);
                }
            }
            SecretModalFocus::Value => {
                handle_secure_input_key(&mut sec.value, key);
            }
            SecretModalFocus::Category => {
                handle_plain_text_key(&mut sec.category, &mut sec.category_cursor, key);
            }
            SecretModalFocus::IsSecretToggle => {}
        }
        true
    }

    fn handle_password_modal_key(&mut self, pwd: &mut PasswordModalState, key: KeyEvent) -> bool {
        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('h')) {
            pwd.mask_input = !pwd.mask_input;
            return true;
        }
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
            pwd.focus = match pwd.focus {
                PasswordModalFocus::NewPassword => PasswordModalFocus::ConfirmPassword,
                PasswordModalFocus::ConfirmPassword => PasswordModalFocus::NewPassword,
            };
            return true;
        }
        if key.code == KeyCode::Enter {
            if pwd.focus == PasswordModalFocus::NewPassword && pwd.confirm_password.is_empty() {
                pwd.focus = PasswordModalFocus::ConfirmPassword;
                return true;
            }
            let first = Zeroizing::new(pwd.new_password.as_str().to_string());
            let second = Zeroizing::new(pwd.confirm_password.as_str().to_string());
            if *first != *second {
                pwd.error = Some("Passwords do not match.".into());
                return true;
            }
            match self.service.change_master_password(first) {
                Ok(()) => {
                    pwd.new_password.clear();
                    pwd.confirm_password.clear();
                    self.refresh_workspace_snapshot();
                    self.state.notify(
                        NotificationLevel::Success,
                        "Master password slot updated cleanly",
                    );
                    return false;
                }
                Err(e) => {
                    pwd.error = Some(sanitize_vault_error(&e));
                    return true;
                }
            }
        }
        match pwd.focus {
            PasswordModalFocus::NewPassword => {
                handle_secure_input_key(&mut pwd.new_password, key);
            }
            PasswordModalFocus::ConfirmPassword => {
                handle_secure_input_key(&mut pwd.confirm_password, key);
            }
        }
        true
    }

    fn open_create_project_modal(&mut self) {
        self.state.modal = ModalState::Project(ProjectModalState {
            mode: ProjectModalMode::Create,
            focus: ProjectModalFocus::PrimaryInput,
            original_name: String::new(),
            primary: String::new(),
            primary_cursor: 0,
            description: String::new(),
            desc_cursor: 0,
            error: None,
        });
    }

    fn move_projects_selection(&mut self, delta: isize) {
        let len = self.state.filtered_projects().len();
        if len == 0 {
            self.state.projects_view.selected_index = 0;
            return;
        }
        let next = (self.state.projects_view.selected_index as isize + delta)
            .clamp(0, (len - 1) as isize) as usize;
        self.state.projects_view.selected_index = next;
    }

    fn cycle_project(&mut self, delta: isize) {
        if self.state.projects.is_empty() {
            return;
        }
        let len = self.state.projects.len() as isize;
        let current = self
            .state
            .active_project
            .as_ref()
            .and_then(|name| self.state.projects.iter().position(|p| &p.name == name))
            .unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(len) as usize;
        self.state.active_project = Some(self.state.projects[next].name.clone());
        self.state.secrets_view.selected_index = 0;
        self.state.secrets_view.clear_revealed();
        self.refresh_secrets_list();
    }

    fn move_secrets_selection(&mut self, delta: isize) {
        let len = self.state.filtered_secrets().len();
        if len == 0 {
            self.state.secrets_view.selected_index = 0;
            self.state.secrets_view.clear_revealed();
            return;
        }
        let next = (self.state.secrets_view.selected_index as isize + delta)
            .clamp(0, (len - 1) as isize) as usize;
        if next != self.state.secrets_view.selected_index {
            self.state.secrets_view.selected_index = next;
            self.state.secrets_view.clear_revealed();
        }
    }

    fn selected_project_name(&self) -> Option<String> {
        let filtered = self.state.filtered_projects();
        filtered
            .get(self.state.projects_view.selected_index)
            .map(|p| p.name.clone())
    }

    fn selected_secret_row(&self) -> Option<&crate::services::SecretMetadataRow> {
        let filtered = self.state.filtered_secrets();
        filtered
            .get(self.state.secrets_view.selected_index)
            .copied()
    }

    fn toggle_selected_secret_reveal(&mut self) {
        let Some(proj) = self.state.active_project.clone() else {
            return;
        };
        let Some(row) = self.selected_secret_row().cloned() else {
            return;
        };
        if self.state.secrets_view.revealed.as_ref().is_some_and(|r| {
            r.project == proj && r.env == self.state.active_env && r.key == row.key
        }) {
            self.state.secrets_view.clear_revealed();
            return;
        }
        match self.service.reveal_secret_value(
            &proj,
            &self.state.active_env,
            &row.key,
            Duration::from_secs(SECRET_REVEAL_TTL_SECS),
        ) {
            Ok(rev) => self.state.secrets_view.revealed = Some(rev),
            Err(e) => self
                .state
                .notify(NotificationLevel::Error, sanitize_vault_error(&e)),
        }
    }

    fn sync_disk_now(&mut self) {
        match self.service.sync_from_disk() {
            Ok(()) => {
                self.refresh_workspace_snapshot();
                self.state
                    .notify(NotificationLevel::Success, "Synchronized vault container");
            }
            Err(e) => {
                self.state
                    .notify(NotificationLevel::Error, sanitize_vault_error(&e));
            }
        }
    }

    fn generate_setup_key_file(&mut self) {
        self.state.unlock.error = None;
        let typed = self.state.unlock.key_file_input.trim();
        let target = if typed.is_empty() {
            self.service
                .vault_path()
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("master.key")
        } else {
            PathBuf::from(typed)
        };

        let bytes = vault_crypto::generate_key_file_bytes();
        match vault_platform::write_private_file_atomic(&target, &*bytes, false) {
            Ok(()) => {
                let s = target.display().to_string();
                self.state.unlock.key_file_cursor = s.chars().count();
                self.state.unlock.key_file_input = s;
                self.state.notify(
                    NotificationLevel::Success,
                    "Created private 32-byte key-file",
                );
            }
            Err(e) => {
                self.state.unlock.error = Some(sanitize_vault_error(&e));
            }
        }
    }
}

/// Starts the full Windows terminal lifecycle and main UI loop.
pub fn run_app(config: LaunchConfig) -> Result<(), TuiError> {
    let bus = EventBus::start(Duration::from_millis(200));
    let key_file_hint = config.key_file.clone();
    let prefs_path = PersistedPrefs::default_path();
    let loaded_prefs = PersistedPrefs::load_or_default(&prefs_path);
    let service = LocalVaultService::new(
        config.vault_path,
        config.key_file,
        Duration::from_secs(loaded_prefs.idle_timeout_secs),
    );
    let mut controller =
        AppController::with_prefs(service, key_file_hint, Some(bus.sender()), prefs_path);

    let mut term_session = TerminalSession::enter(controller.state.prefs.mouse_enabled)?;
    let mut last_mouse_pref = controller.state.prefs.mouse_enabled;
    let mut last_size = term_session.terminal_mut().size()?;

    while !controller.state.should_quit {
        if last_mouse_pref != controller.state.prefs.mouse_enabled {
            last_mouse_pref = controller.state.prefs.mouse_enabled;
            if last_mouse_pref {
                let _ = execute!(
                    term_session.terminal_mut().backend_mut(),
                    EnableMouseCapture
                );
            } else {
                let _ = execute!(
                    term_session.terminal_mut().backend_mut(),
                    DisableMouseCapture
                );
            }
        }

        term_session
            .terminal_mut()
            .draw(|frame| render_app(frame, &controller.state))?;

        if let Some(child) = controller.take_pending_child() {
            let outcome = term_session.suspend_for_child(|| {
                execute_injected_command(&child.project, &child.env_name, child.vars, &child.argv)
            })?;
            controller.finish_child_run(outcome);
            continue;
        }

        match bus.recv() {
            Ok(ev) => {
                dispatch_event(&mut controller, ev, last_size.width);
                while let Ok(extra) = bus.try_recv() {
                    if controller.state.should_quit {
                        break;
                    }
                    if let AppEvent::Resize(w, h) = extra {
                        last_size.width = w;
                        last_size.height = h;
                    }
                    dispatch_event(&mut controller, extra, last_size.width);
                }
            }
            Err(_) => break,
        }
    }

    controller.lock_now(None);
    term_session.restore();
    Ok(())
}

fn dispatch_event(controller: &mut AppController, event: AppEvent, terminal_width: u16) {
    match event {
        AppEvent::Key(k) => controller.handle_key(k),
        AppEvent::Mouse(m) => controller.handle_mouse(m, terminal_width),
        AppEvent::Resize(_, _) => controller.on_tick(),
        AppEvent::Tick => controller.on_tick(),
        AppEvent::OsSessionLock(_) => controller.on_os_session_lock(),
        AppEvent::WorkerDone {
            request_id,
            auth_generation,
            payload,
        } => controller.handle_worker_done(request_id, auth_generation, *payload),
    }
}
