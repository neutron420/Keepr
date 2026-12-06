use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use crate::components::text_input::render_text_field;
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, ExportFocus, ShellFocus};
use crate::theme::Theme;

pub fn render_export_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // security warning + target
            Constraint::Length(3), // destination path
            Constraint::Length(2), // overwrite toggle
            Constraint::Length(3), // export button + outcome
            Constraint::Min(2),
        ])
        .split(area);

    let warn_block = theme.panel_block("Plaintext Export Security Notice", false);
    let warn_inner = warn_block.inner(chunks[0]);
    frame.render_widget(warn_block, chunks[0]);

    let proj = state
        .active_project
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| "None selected".to_string());
    let warn_lines = vec![
        Line::from(Span::styled(
            "  WARNING: Export writes UNENCRYPTED secrets to disk. Remove exported files after deployment.",
            theme.warning(),
        )),
        Line::from(Span::styled(
            "  Files are created using Windows NTFS owner-only ACLs (Current User + SYSTEM).",
            theme.subtitle(),
        )),
        Line::from(vec![
            Span::styled("  Source Scope: ", theme.muted()),
            Span::styled(format!("{} / {}", proj, sanitize_terminal_text(&state.active_env)), theme.title()),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(warn_lines).wrap(Wrap { trim: true }),
        warn_inner,
    );

    render_text_field(
        frame,
        chunks[1],
        theme,
        "Destination File Path",
        &state.export_view.path_input,
        ".env.export",
        state.export_view.cursor,
        focused && state.export_view.focus == ExportFocus::PathInput,
    );

    let ow_label = if state.export_view.allow_overwrite {
        format!(
            "[{}] Allow overwriting existing file cleanly",
            theme.glyphs.ok
        )
    } else {
        "[ ] Refuse overwriting existing file unless confirmed".to_string()
    };
    let ow_style = if focused && state.export_view.focus == ExportFocus::OverwriteToggle {
        theme.accent()
    } else {
        theme.subtitle()
    };
    frame.render_widget(
        Paragraph::new(Span::styled(format!("  {}", ow_label), ow_style)),
        chunks[2],
    );

    let btn_style = if focused && state.export_view.focus == ExportFocus::ExportButton {
        Style::default()
            .bg(theme.palette.accent)
            .fg(theme.palette.bg)
    } else {
        theme.key_cap()
    };
    let mut lines = vec![Line::from(vec![
        Span::raw(" "),
        Span::styled(" Enter: Write Private .env Export ", btn_style),
        Span::raw("   "),
        Span::styled("Tab: Cycle fields · Space: Toggle overwrite", theme.muted()),
    ])];

    if let Some(err) = &state.export_view.error {
        lines.push(Line::from(Span::styled(
            format!("  {} {}", theme.glyphs.fail, sanitize_terminal_text(err)),
            theme.error(),
        )));
    } else if let Some((path, count)) = &state.export_view.last_exported {
        lines.push(Line::from(Span::styled(
            format!(
                "  {} Exported {} variables to {}",
                theme.glyphs.ok,
                count,
                sanitize_terminal_text(&path.display().to_string())
            ),
            theme.success(),
        )));
    }
    frame.render_widget(Paragraph::new(lines), chunks[3]);
}
