use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::components::dialog::centered_rect;
use crate::components::secure_input::render_secure_field;
use crate::components::spinner::spinner_glyph;
use crate::components::text_input::render_text_field;
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, AuthMode, UnlockField};
use crate::theme::Theme;

pub fn render_unlock_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if let Some(code) = &state.unlock.recovery_code_banner {
        render_recovery_ack_card(frame, area, code.as_str(), theme);
        return;
    }

    let is_setup = state.unlock.mode == AuthMode::SetupNewVault;
    let card_height = if is_setup { 21 } else { 19 };
    let rect = centered_rect(64, card_height, area);
    frame.render_widget(Clear, rect);

    let title = match state.unlock.mode {
        AuthMode::Password => "Unlock Keepr Vault",
        AuthMode::RecoveryCode => "Recover Vault Access",
        AuthMode::SetupNewVault => "Initialize New Vault",
    };

    let block = theme.panel_block(title, true);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let path_str = sanitize_terminal_text(&state.overview.vault_path.display().to_string());
    let mode_tabs = if is_setup {
        Line::from(vec![
            Span::styled(" Mode: ", theme.muted()),
            Span::styled("First-Time Setup (DEVV v2 · Argon2id)", theme.accent()),
        ])
    } else {
        let pwd_style = if state.unlock.mode == AuthMode::Password {
            theme.selected_row()
        } else {
            theme.muted()
        };
        let rec_style = if state.unlock.mode == AuthMode::RecoveryCode {
            theme.selected_row()
        } else {
            theme.muted()
        };
        Line::from(vec![
            Span::styled(" Method (F2): ", theme.muted()),
            Span::styled(" Master Password ", pwd_style),
            Span::raw("  "),
            Span::styled(" Recovery Code ", rec_style),
        ])
    };

    let mut constraints = vec![
        Constraint::Length(1), // path
        Constraint::Length(2), // mode tabs
        Constraint::Length(3), // secret/code input
    ];
    if is_setup {
        constraints.push(Constraint::Length(3)); // confirm password
    }
    if state.unlock.mode != AuthMode::RecoveryCode {
        constraints.push(Constraint::Length(3)); // optional key file
    }
    constraints.push(Constraint::Length(2)); // submit button / spinner
    constraints.push(Constraint::Min(2)); // error or security note

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(constraints)
        .split(inner);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Vault: ", theme.muted()),
            Span::styled(path_str, theme.subtitle()),
        ])),
        chunks[0],
    );
    frame.render_widget(Paragraph::new(mode_tabs), chunks[1]);

    let secret_label = match state.unlock.mode {
        AuthMode::Password => "Master Password",
        AuthMode::RecoveryCode => "Recovery Code (DV1-...)",
        AuthMode::SetupNewVault => "Choose Master Password (min 12 chars)",
    };
    let secret_placeholder = match state.unlock.mode {
        AuthMode::RecoveryCode => "DV1-XXXX-XXXX-...",
        _ => "Enter master password...",
    };
    let mask_secret = state.unlock.mask_input && state.unlock.mode != AuthMode::RecoveryCode;

    render_secure_field(
        frame,
        chunks[2],
        theme,
        secret_label,
        &state.unlock.secret_input,
        mask_secret,
        secret_placeholder,
        state.unlock.focus == UnlockField::PasswordOrCode,
    );

    let mut idx = 3;
    if is_setup {
        render_secure_field(
            frame,
            chunks[idx],
            theme,
            "Confirm Master Password",
            &state.unlock.confirm_input,
            state.unlock.mask_input,
            "Re-enter master password...",
            state.unlock.focus == UnlockField::ConfirmPassword,
        );
        idx += 1;
    }

    if state.unlock.mode != AuthMode::RecoveryCode {
        render_text_field(
            frame,
            chunks[idx],
            theme,
            "Key-File Path (optional)",
            &state.unlock.key_file_input,
            "Leave empty unless vault uses a key file",
            state.unlock.key_file_cursor,
            state.unlock.focus == UnlockField::KeyFilePath,
        );
        idx += 1;
    }

    let action_area = chunks[idx];
    let info_area = chunks[idx + 1];

    if state.unlock.busy {
        let spin = spinner_glyph(
            state.tick_count,
            state.prefs.border_mode,
            state.prefs.reduced_motion,
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!(" {} ", spin), theme.accent()),
                Span::styled(
                    sanitize_terminal_text(&state.unlock.busy_label),
                    theme.title(),
                ),
            ])),
            action_area,
        );
    } else {
        let btn_label = match state.unlock.mode {
            AuthMode::Password => " Unlock Vault ",
            AuthMode::RecoveryCode => " Recover & Unlock ",
            AuthMode::SetupNewVault => " Create Encrypted Vault ",
        };
        let btn_style = if state.unlock.focus == UnlockField::Submit {
            Style::default()
                .bg(theme.palette.accent)
                .fg(theme.palette.bg)
        } else {
            theme.key_cap()
        };
        let extra_hint = if state.unlock.mode == AuthMode::SetupNewVault
            && state.unlock.focus == UnlockField::KeyFilePath
        {
            "Ctrl+G: create key-file   Ctrl+H: peek"
        } else {
            "Ctrl+H: toggle visibility"
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw(" "),
                Span::styled(btn_label, btn_style),
                Span::raw("   "),
                Span::styled(extra_hint, theme.muted()),
            ])),
            action_area,
        );
    }

    if let Some(err) = &state.unlock.error {
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!(" {} {}", theme.glyphs.fail, sanitize_terminal_text(err)),
                theme.error(),
            ))
            .wrap(Wrap { trim: true }),
            info_area,
        );
    } else if !state.overview.vault_exists {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Local Argon2id + XChaCha20-Poly1305 vault. Generates a one-time recovery code.",
                theme.muted(),
            ))
            .wrap(Wrap { trim: true }),
            info_area,
        );
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Direct encrypted file access (works standalone without desktop app).",
                theme.muted(),
            ))
            .wrap(Wrap { trim: true }),
            info_area,
        );
    }
}

fn render_recovery_ack_card(frame: &mut Frame, area: Rect, recovery_code: &str, theme: &Theme) {
    let rect = centered_rect(86, 17, area);
    frame.render_widget(Clear, rect);

    let block = theme.modal_block("Save Your Recovery Code", false);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner);

    frame.render_widget(
        Paragraph::new(Span::styled(
            " Store this one-time recovery code offline in a safe place. It will disappear from memory as soon as you continue.",
            theme.warning(),
        ))
        .wrap(Wrap { trim: true }),
        chunks[0],
    );

    let code_block = theme.panel_block("Recovery Code (Crockford Base32)", true);
    let code_inner = code_block.inner(chunks[1]);
    frame.render_widget(code_block, chunks[1]);
    frame.render_widget(
        Paragraph::new(Span::styled(
            format!(" {}", sanitize_terminal_text(recovery_code)),
            theme.accent(),
        ))
        .wrap(Wrap { trim: false }),
        code_inner,
    );

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                " Enter / Space: I have saved this recovery code -> Enter Vault ",
                Style::default()
                    .bg(theme.palette.accent)
                    .fg(theme.palette.bg),
            ),
        ])),
        chunks[3],
    );
}
