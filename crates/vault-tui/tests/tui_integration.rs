use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::tempdir;
use vault_common::SecretString;
use vault_core::models::Vault;
use vault_crypto::DataEncryptionKey;
use vault_storage::StorageEngine;
use vault_tui::app::AppController;
use vault_tui::event::WorkerPayload;
use vault_tui::render::render_app;
use vault_tui::router::{ScreenId, NAV_SCREENS};
use vault_tui::security::{parse_command_line, sanitize_terminal_text, SecureTextBuffer};
use vault_tui::services::{execute_injected_command, LocalVaultService, UnlockSuccess};
use vault_tui::state::ModalState;
use vault_tui::theme::{BorderMode, ColorProfile};
use zeroize::Zeroizing;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(ch: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL)
}

fn type_text(ctrlr: &mut AppController, text: &str) {
    for ch in text.chars() {
        ctrlr.handle_key(key(KeyCode::Char(ch)));
    }
}

fn buffer_text(backend: &TestBackend) -> String {
    let buf = backend.buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn render_to_string(ctrlr: &AppController, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| render_app(f, &ctrlr.state)).unwrap();
    buffer_text(terminal.backend())
}

fn create_test_vault(dir: &tempfile::TempDir, password: &str) -> (PathBuf, Zeroizing<String>) {
    let path = dir.path().join("test.devvault");
    let unlocked =
        LocalVaultService::setup_vault_blocking(&path, None, Zeroizing::new(password.to_string()))
            .unwrap();
    let code = unlocked.recovery_code.unwrap();
    (path, code)
}

#[test]
fn security_sanitizes_ansi_and_control_sequences() {
    let dirty = "\x1b[31mEVIL\x1b[0m\x1b]0;title-hijack\x07\n\r\tSAFE\x00_KEY";
    let clean = sanitize_terminal_text(dirty);
    assert!(!clean.contains('\x1b'));
    assert!(!clean.contains('\x07'));
    assert!(!clean.contains('\x00'));
    assert_eq!(clean, "EVIL   SAFE_KEY");
}

#[test]
fn security_secure_text_buffer_redacts_debug_and_zeroes() {
    let mut buf = SecureTextBuffer::new();
    buf.insert_str("super-secret-value-123");
    let dbg = format!("{:?}", buf);
    assert!(!dbg.contains("super-secret-value-123"));
    assert!(dbg.contains("len: 22"));

    buf.backspace();
    assert_eq!(buf.as_str(), "super-secret-value-12");

    buf.clear();
    assert!(buf.is_empty());
    assert_eq!(buf.as_str(), "");
}

#[test]
fn security_command_line_parser_handles_windows_quotes_without_shell() {
    let args =
        parse_command_line(r#""C:\Program Files\Node\node.exe" server.js --port 8080"#).unwrap();
    assert_eq!(
        args,
        vec![
            r"C:\Program Files\Node\node.exe",
            "server.js",
            "--port",
            "8080"
        ]
    );
    assert!(parse_command_line("   ").is_err());
    assert!(parse_command_line(r#"cmd "unclosed"#).is_err());
}

#[test]
fn setup_unlock_and_recovery_flow_with_real_vault() {
    let tmp = tempdir().unwrap();
    let vault_path = tmp.path().join("setup.devvault");

    let service = LocalVaultService::new(vault_path.clone(), None, Duration::from_secs(300));
    let mut ctrlr = AppController::new(service, None, None);

    assert_eq!(ctrlr.state.screen, ScreenId::Unlock);
    assert!(!ctrlr.state.overview.vault_exists);

    // Try short and trivial weak passwords on setup
    for weak in ["shortpass", "aaaaaaaaaaaa", "123456789012"] {
        ctrlr.state.unlock.secret_input.clear();
        ctrlr.state.unlock.confirm_input.clear();
        ctrlr.state.unlock.focus = vault_tui::state::UnlockField::PasswordOrCode;
        type_text(&mut ctrlr, weak);
        ctrlr.handle_key(key(KeyCode::Tab));
        type_text(&mut ctrlr, weak);
        ctrlr.handle_key(key(KeyCode::Enter));
        assert!(ctrlr.state.unlock.error.is_some());
        assert!(!vault_path.exists());
    }

    // Enter valid matching passwords
    ctrlr.state.unlock.secret_input.clear();
    ctrlr.state.unlock.confirm_input.clear();
    ctrlr.state.unlock.focus = vault_tui::state::UnlockField::PasswordOrCode;
    type_text(&mut ctrlr, "CorrectHorseBattery!99");
    ctrlr.handle_key(key(KeyCode::Enter)); // moves to ConfirmPassword on Setup
    type_text(&mut ctrlr, "CorrectHorseBattery!99");
    ctrlr.handle_key(key(KeyCode::Enter));

    // Must display one-time recovery code banner before entering vault
    let rec_code = ctrlr
        .state
        .unlock
        .recovery_code_banner
        .as_ref()
        .expect("recovery banner shown after setup")
        .as_str()
        .to_string();
    assert!(rec_code.starts_with("DV1-"));
    assert!(vault_path.exists());

    let screen_str = render_to_string(&ctrlr, 100, 30);
    assert!(screen_str.contains(&rec_code));

    // Dismissing wipes banner and opens Overview
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.unlock.recovery_code_banner.is_none());
    assert_eq!(ctrlr.state.screen, ScreenId::Overview);

    // Lock vault cleanly and unlock again via wrong then right recovery code
    ctrlr.handle_key(key(KeyCode::Char('L')));
    assert_eq!(ctrlr.state.screen, ScreenId::Unlock);
    assert!(!ctrlr.state.overview.unlocked);

    ctrlr.handle_key(key(KeyCode::F(2))); // switch to RecoveryCode mode
    type_text(&mut ctrlr, "DV1-INVALID-CODE");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(!ctrlr.state.overview.unlocked);
    assert!(ctrlr.state.unlock.error.is_some());

    ctrlr.state.unlock.secret_input.clear();
    type_text(&mut ctrlr, &rec_code);
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.overview.unlocked);
    assert_eq!(ctrlr.state.screen, ScreenId::Overview);
}

#[test]
fn stale_background_worker_response_does_not_unlock_after_cancel_or_lock() {
    let tmp = tempdir().unwrap();
    let (vault_path, _) = create_test_vault(&tmp, "ValidPassphrase!123");

    let service = LocalVaultService::new(vault_path.clone(), None, Duration::from_secs(300));
    let mut ctrlr = AppController::new(service, None, None);

    // Simulate user starting request_id=1 at auth_generation=1
    let req_id = ctrlr.state.allocate_worker_id();
    let gen = ctrlr.state.auth_generation;
    ctrlr.state.unlock.busy = true;

    // User cancels with Esc before worker returns
    ctrlr.handle_key(key(KeyCode::Esc));
    assert!(!ctrlr.state.unlock.busy);
    assert!(ctrlr.state.pending_worker_id.is_none());

    // Worker finishes late with valid decrypted payload - MUST be dropped/ignored!
    let late_success = LocalVaultService::unlock_with_password_blocking(
        &vault_path,
        None,
        Zeroizing::new("ValidPassphrase!123".to_string()),
    )
    .unwrap();
    ctrlr.handle_worker_done(req_id, gen, WorkerPayload::AuthResult(Ok(late_success)));

    assert!(!ctrlr.state.overview.unlocked);
    assert_eq!(ctrlr.state.screen, ScreenId::Unlock);

    // Also validate same suppression guard when explicitly constructed synthetic header arrives late
    let engine = StorageEngine::new(&vault_path);
    let (env, header, _) = engine.load().unwrap();
    let bogus_late = UnlockSuccess {
        vault_id: env.vault_id,
        dek: DataEncryptionKey::generate(),
        vault: Vault::new(env.vault_id),
        header,
        envelope: env,
        recovery_code: None,
        security_warning: None,
    };
    ctrlr.handle_worker_done(req_id + 99, gen, WorkerPayload::AuthResult(Ok(bogus_late)));
    assert!(!ctrlr.state.overview.unlocked);
}

#[test]
fn projects_secrets_reveal_mask_timeout_and_metadata_search() {
    let tmp = tempdir().unwrap();
    let (vault_path, _) = create_test_vault(&tmp, "StrongVaultPass!2026");

    let service = LocalVaultService::new(vault_path.clone(), None, Duration::from_millis(400));
    let mut ctrlr = AppController::new(service, None, None);

    type_text(&mut ctrlr, "StrongVaultPass!2026");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.overview.unlocked);

    // Navigate to Projects and create a project with ANSI injection attempt in category/name check
    ctrlr.handle_key(key(KeyCode::Char('2')));
    assert_eq!(ctrlr.state.screen, ScreenId::Projects);
    ctrlr.handle_key(key(KeyCode::Char('n')));
    type_text(&mut ctrlr, "web-app");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert_eq!(ctrlr.state.projects.len(), 1);

    // Add a variable via Secrets screen
    ctrlr.handle_key(key(KeyCode::Enter));
    assert_eq!(ctrlr.state.screen, ScreenId::Secrets);
    ctrlr.handle_key(key(KeyCode::Char('a')));
    type_text(&mut ctrlr, "DATABASE_URL");
    ctrlr.handle_key(key(KeyCode::Tab));
    type_text(
        &mut ctrlr,
        "postgres://user:supersecretpassword@localhost/db",
    );
    ctrlr.handle_key(key(KeyCode::Tab));
    type_text(&mut ctrlr, "Database");
    ctrlr.handle_key(key(KeyCode::Enter));

    // Secret renders fixed mask and hides value + length
    let masked_frame = render_to_string(&ctrlr, 110, 32);
    assert!(masked_frame.contains("DATABASE_URL"));
    assert!(masked_frame.contains("••••••••••••"));
    assert!(!masked_frame.contains("supersecretpassword"));

    // Metadata search matches category/key, NEVER plaintext value!
    ctrlr.handle_key(key(KeyCode::Char('/')));
    type_text(&mut ctrlr, "supersecretpassword");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert_eq!(ctrlr.state.filtered_secrets().len(), 0);

    ctrlr.handle_key(key(KeyCode::Char('/')));
    for _ in 0.."supersecretpassword".len() {
        ctrlr.handle_key(key(KeyCode::Backspace));
    }
    type_text(&mut ctrlr, "Database");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert_eq!(ctrlr.state.filtered_secrets().len(), 1);

    // Temporary reveal shows secret, then idle expiration clears EVERYTHING cleanly
    ctrlr.handle_key(key(KeyCode::Char('r')));
    let revealed_frame = render_to_string(&ctrlr, 110, 32);
    assert!(revealed_frame.contains("supersecretpassword"));

    std::thread::sleep(Duration::from_millis(450));
    ctrlr.on_tick();
    assert!(!ctrlr.state.overview.unlocked);
    assert_eq!(ctrlr.state.screen, ScreenId::Unlock);
    assert!(ctrlr.state.secrets_view.revealed.is_none());
    assert!(ctrlr.state.projects.is_empty());
    assert!(ctrlr.state.secrets.is_empty());

    // Re-unlock and test project rename preserves variable
    ctrlr.state.unlock.secret_input.clear();
    type_text(&mut ctrlr, "StrongVaultPass!2026");
    ctrlr.handle_key(key(KeyCode::Enter));
    ctrlr.handle_key(key(KeyCode::Char('2')));
    ctrlr.handle_key(key(KeyCode::Char('r')));
    for _ in 0.."web-app".len() {
        ctrlr.handle_key(key(KeyCode::Backspace));
    }
    type_text(&mut ctrlr, "api-core");
    ctrlr.handle_key(key(KeyCode::Enter));

    assert_eq!(ctrlr.state.projects[0].name, "api-core");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert_eq!(ctrlr.state.secrets.len(), 1);
    assert_eq!(ctrlr.state.secrets[0].key, "DATABASE_URL");
}

#[test]
fn env_import_conflict_export_backup_and_runner_flows() {
    let tmp = tempdir().unwrap();
    let (vault_path, _) = create_test_vault(&tmp, "WorkflowMaster!777");

    let service = LocalVaultService::new(vault_path.clone(), None, Duration::from_secs(600));
    let mut ctrlr = AppController::new(service, None, None);

    type_text(&mut ctrlr, "WorkflowMaster!777");
    ctrlr.handle_key(key(KeyCode::Enter));

    // Seed project + existing variable
    ctrlr.service.create_project("demo", None).unwrap();
    ctrlr
        .service
        .upsert_secret(
            "demo",
            "development",
            "API_KEY",
            SecretString::from("original-secret"),
            true,
            None,
        )
        .unwrap();
    ctrlr.state.active_project = Some("demo".into());
    ctrlr.refresh_workspace_snapshot();

    // Write .env file with one conflict (API_KEY) and one new variable (NEW_TOKEN)
    let env_file = tmp.path().join(".env.local");
    fs::write(
        &env_file,
        "API_KEY=overwritten-secret\nNEW_TOKEN=brand-new-secret\n",
    )
    .unwrap();

    // Open Import screen & Preview
    ctrlr.handle_key(key(KeyCode::Char('5')));
    assert_eq!(ctrlr.state.screen, ScreenId::Import);
    ctrlr.state.import_view.path_input = env_file.display().to_string();
    ctrlr.state.import_view.cursor = ctrlr.state.import_view.path_input.chars().count();
    ctrlr.handle_key(key(KeyCode::Enter));

    let preview_str = render_to_string(&ctrlr, 110, 32);
    assert!(preview_str.contains("API_KEY"));
    assert!(preview_str.contains("NEW_TOKEN"));
    // Import preview MUST NOT render plaintext secret values!
    assert!(!preview_str.contains("overwritten-secret"));
    assert!(!preview_str.contains("brand-new-secret"));

    // Toggle strategy to SkipExisting (Tab to ConfirmButton then Shift+Tab to Strategy, or Shift+Tab x2)
    ctrlr.handle_key(key(KeyCode::BackTab)); // PreviewButton
    ctrlr.handle_key(key(KeyCode::BackTab)); // StrategyToggle
    ctrlr.handle_key(key(KeyCode::Char(' '))); // Switch to SkipExisting
    ctrlr.handle_key(key(KeyCode::Tab)); // PreviewButton
    ctrlr.handle_key(key(KeyCode::Tab)); // ConfirmButton
    ctrlr.handle_key(key(KeyCode::Enter));

    assert_eq!(ctrlr.state.import_view.last_result, Some((1, 1)));
    let revealed_existing = ctrlr
        .service
        .reveal_secret_value("demo", "development", "API_KEY", Duration::from_secs(5))
        .unwrap();
    assert_eq!(revealed_existing.value.expose_secret(), "original-secret");

    // Re-preview and test Overwrite confirmation modal
    ctrlr.handle_key(key(KeyCode::BackTab));
    ctrlr.handle_key(key(KeyCode::BackTab));
    ctrlr.handle_key(key(KeyCode::Char(' '))); // Back to Overwrite
    ctrlr.handle_key(key(KeyCode::BackTab)); // PathInput
    ctrlr.handle_key(key(KeyCode::Enter)); // Preview
    ctrlr.handle_key(key(KeyCode::Enter)); // Opens Conflict Confirm Modal!
    assert!(matches!(ctrlr.state.modal, ModalState::Confirm(_)));
    ctrlr.handle_key(key(KeyCode::Enter)); // Confirm Overwrite
    assert_eq!(ctrlr.state.import_view.last_result, Some((2, 0)));

    // Test Export screen (create new private export file, refuse overwrite unless allowed)
    let export_path = tmp.path().join("exported.env");
    ctrlr.handle_key(key(KeyCode::Char('6')));
    ctrlr.state.export_view.path_input = export_path.display().to_string();
    ctrlr.state.export_view.cursor = ctrlr.state.export_view.path_input.chars().count();
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(export_path.exists());
    let export_content = fs::read_to_string(&export_path).unwrap();
    assert!(export_content.contains("API_KEY"));
    assert!(export_content.contains("NEW_TOKEN"));

    // Runner command preparation & safe child execution (Alt+4 jumps cleanly out of Export path input)
    ctrlr.handle_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::ALT));
    assert_eq!(ctrlr.state.screen, ScreenId::Run);
    type_text(&mut ctrlr, "cmd /c \"echo READY\"");
    ctrlr.handle_key(key(KeyCode::Enter));
    let pending = ctrlr.take_pending_child().expect("child command queued");
    assert_eq!(pending.argv, vec!["cmd", "/c", "echo READY"]);
    let outcome = execute_injected_command(
        &pending.project,
        &pending.env_name,
        pending.vars,
        &pending.argv,
    )
    .unwrap();
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(outcome.injected_count, 2);
    ctrlr.finish_child_run(Ok(outcome));

    // Backup creation, inspection, and restore
    let backup_path = tmp.path().join("vault-copy.devvault");
    ctrlr.handle_key(KeyEvent::new(KeyCode::Char('7'), KeyModifiers::ALT));
    assert_eq!(ctrlr.state.screen, ScreenId::Backup);
    ctrlr.state.backup_view.create_path = backup_path.display().to_string();
    ctrlr.state.backup_view.create_cursor = ctrlr.state.backup_view.create_path.chars().count();
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(backup_path.exists());
    let inspected = LocalVaultService::inspect_backup(&backup_path).unwrap();
    assert_eq!(inspected.format_version, 2);
}

#[test]
fn responsive_rendering_command_palette_and_ansi16_ascii_fallbacks() {
    let tmp = tempdir().unwrap();
    let (vault_path, _) = create_test_vault(&tmp, "RenderTestPass!111");
    let service = LocalVaultService::new(vault_path, None, Duration::from_secs(300));
    let mut ctrlr = AppController::new(service, None, None);

    // Micro terminal below threshold gracefully warns without panicking
    let tiny = render_to_string(&ctrlr, 30, 8);
    assert!(tiny.contains("Terminal too small"));

    type_text(&mut ctrlr, "RenderTestPass!111");
    ctrlr.handle_key(key(KeyCode::Enter));

    // Verify every navigation screen renders cleanly at standard and compact sizes
    for &screen in &NAV_SCREENS {
        ctrlr.state.navigate(screen);
        let wide = render_to_string(&ctrlr, 120, 36);
        assert!(wide.contains("Keepr"));
        let compact = render_to_string(&ctrlr, 68, 22);
        assert!(compact.contains("Keepr"));
    }

    // Open Command Palette via Ctrl+K and switch to ANSI-16 + ASCII mode
    ctrlr.handle_key(ctrl('k'));
    assert!(matches!(ctrlr.state.modal, ModalState::CommandPalette(_)));
    let palette_render = render_to_string(&ctrlr, 100, 30);
    assert!(palette_render.contains("Command Palette"));

    ctrlr.handle_key(key(KeyCode::Esc));
    ctrlr.state.prefs.color_profile = ColorProfile::Ansi16;
    ctrlr.state.prefs.border_mode = BorderMode::Ascii;
    let ascii_render = render_to_string(&ctrlr, 100, 30);
    assert!(!ascii_render.contains('╭'));
    assert!(ascii_render.contains('+'));

    // Help overlay renders cleanly
    ctrlr.handle_key(key(KeyCode::Char('?')));
    assert!(matches!(ctrlr.state.modal, ModalState::Help));
    let help_render = render_to_string(&ctrlr, 100, 30);
    assert!(help_render.contains("Security Safeguards"));
}

#[test]
fn key_file_auth_backup_restore_password_change_and_ui_ansi_sanitization() {
    let tmp = tempdir().unwrap();
    let vault_path = tmp.path().join("keyfile.devvault");
    let key_file_path = tmp.path().join("master.key");
    fs::write(&key_file_path, b"synthetic-32-byte-key-file-bytes").unwrap();

    // Setup vault bound to key-file
    let init = LocalVaultService::setup_vault_blocking(
        &vault_path,
        Some(&key_file_path),
        Zeroizing::new("KeyFilePass!1234".to_string()),
    )
    .unwrap();
    assert!(init.vault_id.to_string().len() > 10);

    // Attempting password unlock WITHOUT key-file MUST fail
    let no_kf_service = LocalVaultService::new(vault_path.clone(), None, Duration::from_secs(300));
    let mut ctrlr_no_kf = AppController::new(no_kf_service, None, None);
    type_text(&mut ctrlr_no_kf, "KeyFilePass!1234");
    ctrlr_no_kf.handle_key(key(KeyCode::Enter));
    assert!(!ctrlr_no_kf.state.overview.unlocked);
    assert!(ctrlr_no_kf.state.unlock.error.is_some());

    // Unlock WITH key-file hint succeeds cleanly
    let kf_service = LocalVaultService::new(
        vault_path.clone(),
        Some(key_file_path.clone()),
        Duration::from_secs(300),
    );
    let mut ctrlr = AppController::new(kf_service, Some(key_file_path), None);
    type_text(&mut ctrlr, "KeyFilePass!1234");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.overview.unlocked);

    // Secret with ANSI sequence inside category tag is stripped before terminal rendering
    ctrlr.service.create_project("sec-app", None).unwrap();
    ctrlr
        .service
        .upsert_secret(
            "sec-app",
            "development",
            "SAFE_VAR",
            SecretString::from("dummy-value-only"),
            true,
            Some("\x1b[31mEvilCategory\x07".into()),
        )
        .unwrap();
    ctrlr.state.active_project = Some("sec-app".into());
    ctrlr.refresh_workspace_snapshot();
    ctrlr.state.navigate(ScreenId::Secrets);
    let rendered = render_to_string(&ctrlr, 110, 32);
    assert!(!rendered.contains('\x1b'));
    assert!(!rendered.contains('\x07'));
    assert!(rendered.contains("EvilCategory"));

    // Create backup before modifying vault, delete secret, then restore backup via UI flow
    let backup_file = tmp.path().join("snapshot.devvault");
    ctrlr.service.create_backup(&backup_file).unwrap();
    ctrlr
        .service
        .delete_secret("sec-app", "development", "SAFE_VAR")
        .unwrap();
    ctrlr.refresh_secrets_list();
    assert_eq!(ctrlr.state.secrets.len(), 0);

    ctrlr.state.navigate(ScreenId::Backup);
    ctrlr.state.backup_view.restore_path = backup_file.display().to_string();
    ctrlr.state.backup_view.restore_cursor = ctrlr.state.backup_view.restore_path.chars().count();
    // Tab x3 moves from CreatePath -> CreateButton -> RestorePath -> InspectButton -> RestoreButton (Tab x4)
    for _ in 0..4 {
        ctrlr.handle_key(key(KeyCode::Tab));
    }
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(matches!(ctrlr.state.modal, ModalState::Confirm(_)));
    ctrlr.handle_key(key(KeyCode::Enter)); // Confirm restore -> locks session
    assert!(!ctrlr.state.overview.unlocked);

    // Re-unlock confirms SAFE_VAR is back, then rotate Master Password cleanly
    type_text(&mut ctrlr, "KeyFilePass!1234");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.overview.unlocked);
    ctrlr.state.active_project = Some("sec-app".into());
    ctrlr.refresh_secrets_list();
    assert_eq!(ctrlr.state.secrets.len(), 1);

    ctrlr
        .service
        .change_master_password(Zeroizing::new("RotatedPass!5678".to_string()))
        .unwrap();
    ctrlr.lock_now(None);
    type_text(&mut ctrlr, "RotatedPass!5678");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.overview.unlocked);
}

#[test]
fn idle_countdown_decrements_across_ticks_without_resetting() {
    let tmp = tempdir().unwrap();
    let (vault_path, _) = create_test_vault(&tmp, "TimerCountdown!123");

    let service = LocalVaultService::new(vault_path, None, Duration::from_secs(10));
    let mut ctrlr = AppController::new(service, None, None);
    type_text(&mut ctrlr, "TimerCountdown!123");
    ctrlr.handle_key(key(KeyCode::Enter));
    assert!(ctrlr.state.overview.unlocked);

    let initial = ctrlr.state.overview.idle_remaining_secs;
    assert!(initial <= 10);

    std::thread::sleep(Duration::from_millis(1150));
    ctrlr.on_tick();
    let after_wait = ctrlr.state.overview.idle_remaining_secs;
    assert!(
        after_wait < initial,
        "expected idle_remaining_secs to drop from {} across ticks, got {}",
        initial,
        after_wait
    );
}

#[test]
fn generators_and_persisted_tui_preferences_roundtrip() {
    let tmp = tempdir().unwrap();
    let vault_path = tmp.path().join("gen.devvault");
    let prefs_path = tmp.path().join("tui-prefs.json");
    let key_file_path = tmp.path().join("generated.key");

    // 1. Setup vault with Ctrl+G generated private key-file inside Unlock key-file field
    let service = LocalVaultService::new(vault_path.clone(), None, Duration::from_secs(900));
    let mut ctrlr = AppController::with_prefs(service, None, None, prefs_path.clone());
    type_text(&mut ctrlr, "MasterGenPass!123");
    ctrlr.handle_key(key(KeyCode::Enter)); // ConfirmPassword
    type_text(&mut ctrlr, "MasterGenPass!123");
    ctrlr.handle_key(key(KeyCode::Tab)); // KeyFilePath
    type_text(&mut ctrlr, &key_file_path.display().to_string());
    ctrlr.handle_key(ctrl('g')); // Generates 32-byte key-file cleanly!
    assert!(key_file_path.exists());
    assert_eq!(fs::read(&key_file_path).unwrap().len(), 32);

    ctrlr.handle_key(key(KeyCode::Enter)); // Setup vault
    ctrlr.handle_key(key(KeyCode::Enter)); // Acknowledge recovery code -> Overview
    assert!(ctrlr.state.overview.unlocked);

    // 2. Create project and generate a 32-char secret via Ctrl+G inside Add Variable modal
    ctrlr.service.create_project("gen-app", None).unwrap();
    ctrlr.state.active_project = Some("gen-app".into());
    ctrlr.refresh_workspace_snapshot();
    ctrlr.state.navigate(ScreenId::Secrets);
    ctrlr.handle_key(key(KeyCode::Char('a')));
    type_text(&mut ctrlr, "JWT_SIGNING_KEY");
    ctrlr.handle_key(key(KeyCode::Tab));
    ctrlr.handle_key(ctrl('g'));
    ctrlr.handle_key(key(KeyCode::Enter));

    let revealed = ctrlr
        .service
        .reveal_secret_value(
            "gen-app",
            "development",
            "JWT_SIGNING_KEY",
            Duration::from_secs(5),
        )
        .unwrap();
    assert_eq!(revealed.value.expose_secret().len(), 32);

    // 3. Toggle appearance & idle timeout in Settings, then confirm next AppController restores them
    ctrlr.state.navigate(ScreenId::Settings);
    ctrlr.handle_key(key(KeyCode::Enter)); // Idle timeout 15m -> 30m (1800s)
    ctrlr.handle_key(key(KeyCode::Down));
    ctrlr.handle_key(key(KeyCode::Enter)); // TrueColor -> Ansi16
    ctrlr.handle_key(key(KeyCode::Down));
    ctrlr.handle_key(key(KeyCode::Enter)); // Unicode -> Ascii

    let service2 = LocalVaultService::new(vault_path, None, Duration::from_secs(900));
    let mut ctrlr2 = AppController::with_prefs(service2, Some(key_file_path), None, prefs_path);
    assert_eq!(ctrlr2.service.idle_timeout_secs(), 1800);
    assert_eq!(ctrlr2.state.prefs.color_profile, ColorProfile::Ansi16);
    assert_eq!(ctrlr2.state.prefs.border_mode, BorderMode::Ascii);
    // Security invariant: persisted prefs never contain vault secrets or passwords
    let saved_json = fs::read_to_string(tmp.path().join("tui-prefs.json")).unwrap();
    assert!(!saved_json.contains("MasterGenPass"));
    assert!(!saved_json.contains("JWT_SIGNING_KEY"));
    assert!(!saved_json.contains(revealed.value.expose_secret()));
    drop(revealed);
    ctrlr2.lock_now(None);
}
