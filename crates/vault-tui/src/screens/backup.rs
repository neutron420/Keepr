use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use crate::components::text_input::render_text_field;
use crate::error::{format_bytes_human, format_timestamp_utc};
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, BackupFocus, ShellFocus};
use crate::theme::Theme;

pub fn render_backup_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // create backup
            Constraint::Length(9), // inspect & restore backup
            Constraint::Min(5),    // recovery code rotation
        ])
        .split(area);

    let create_block = theme.panel_block("Create Verified Encrypted Backup", false);
    let c_inner = create_block.inner(chunks[0]);
    frame.render_widget(create_block, chunks[0]);
    let c_split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Length(1)])
        .split(c_inner);

    render_text_field(
        frame,
        c_split[0],
        theme,
        "Backup Destination File",
        &state.backup_view.create_path,
        "C:\\Users\\...\\Keepr\\vault-backup.devvault",
        state.backup_view.create_cursor,
        focused && state.backup_view.focus == BackupFocus::CreatePath,
    );
    let c_btn_style = if focused && state.backup_view.focus == BackupFocus::CreateButton {
        Style::default()
            .bg(theme.palette.accent)
            .fg(theme.palette.bg)
    } else {
        theme.key_cap()
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" "),
            Span::styled(" Create Backup ", c_btn_style),
            Span::styled(
                "   Copies current encrypted container atomically with header check",
                theme.muted(),
            ),
        ])),
        c_split[1],
    );

    let restore_block = theme.panel_block("Inspect & Restore Backup", false);
    let r_inner = restore_block.inner(chunks[1]);
    frame.render_widget(restore_block, chunks[1]);
    let r_split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Min(2),
        ])
        .split(r_inner);

    render_text_field(
        frame,
        r_split[0],
        theme,
        "Existing Backup File Path",
        &state.backup_view.restore_path,
        "Enter backup .devvault path to verify or restore...",
        state.backup_view.restore_cursor,
        focused && state.backup_view.focus == BackupFocus::RestorePath,
    );

    let insp_style = if focused && state.backup_view.focus == BackupFocus::InspectButton {
        theme.selected_row()
    } else {
        theme.key_cap()
    };
    let rest_style = if focused && state.backup_view.focus == BackupFocus::RestoreButton {
        Style::default()
            .bg(theme.palette.error)
            .fg(theme.palette.bg)
    } else {
        theme.key_cap()
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" "),
            Span::styled(" Inspect Backup Header ", insp_style),
            Span::raw("   "),
            Span::styled(" Restore Vault (Destructive) ", rest_style),
        ])),
        r_split[1],
    );

    if let Some(info) = &state.backup_view.inspected {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" Verified Backup: ", theme.success()),
                Span::styled(
                    format!(
                        "ID={} · DEVV v{} · gen {} · {} · updated {}",
                        info.vault_id,
                        info.format_version,
                        info.generation,
                        format_bytes_human(info.file_size_bytes),
                        format_timestamp_utc(info.updated_at)
                    ),
                    theme.title(),
                ),
            ])),
            r_split[2],
        );
    } else if let Some(err) = &state.backup_view.error {
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!(" {} {}", theme.glyphs.fail, sanitize_terminal_text(err)),
                theme.error(),
            )),
            r_split[2],
        );
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Inspect validates magic bytes, envelope header, and container structure before restoring.",
                theme.muted(),
            )),
            r_split[2],
        );
    }

    let rec_block = theme.panel_block("Recovery Code Rotation", false);
    let rec_inner = rec_block.inner(chunks[2]);
    frame.render_widget(rec_block, chunks[2]);

    let rot_style = if focused && state.backup_view.focus == BackupFocus::RotateRecoveryButton {
        Style::default()
            .bg(theme.palette.accent)
            .fg(theme.palette.bg)
    } else {
        theme.key_cap()
    };

    let mut rec_lines = vec![Line::from(vec![
        Span::raw(" "),
        Span::styled(" Rotate Recovery Code ", rot_style),
        Span::styled(
            "   Invalidates the old recovery code and seals a new DV1 token",
            theme.muted(),
        ),
    ])];

    if let Some(code) = &state.backup_view.new_recovery_code {
        rec_lines.push(Line::from(vec![
            Span::styled(
                " New Code (save now, cleared on leave/lock): ",
                theme.warning(),
            ),
            Span::styled(sanitize_terminal_text(code.as_str()), theme.accent()),
        ]));
    }
    frame.render_widget(
        Paragraph::new(rec_lines).wrap(Wrap { trim: true }),
        rec_inner,
    );
}
