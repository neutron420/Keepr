use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::components::text_input::render_text_field;
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, RunFocus, ShellFocus};
use crate::theme::Theme;

pub fn render_runner_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // context + security policy
            Constraint::Length(3), // command input
            Constraint::Length(3), // launch button + outcome
            Constraint::Min(5),    // recent session commands / tips
        ])
        .split(area);

    let info_block = theme.panel_block("Injected Command Runner", false);
    let info_inner = info_block.inner(chunks[0]);
    frame.render_widget(info_block, chunks[0]);

    let proj_display = state
        .active_project
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| "None selected".to_string());
    let info_lines = vec![
        Line::from(vec![
            Span::styled("  Target Scope: ", theme.muted()),
            Span::styled(proj_display, theme.title()),
            Span::styled(" / ", theme.muted()),
            Span::styled(sanitize_terminal_text(&state.active_env), theme.accent()),
            Span::styled(
                format!(" ({} variables available)", state.secrets.len()),
                theme.subtitle(),
            ),
            Span::styled("   [Alt+V / v on Launch: Switch Env]", theme.muted()),
        ]),
        Line::from(Span::styled(
            "  Security: Executed directly without shell interpolation. TUI suspends cleanly and re-syncs session on return.",
            theme.muted(),
        )),
    ];
    frame.render_widget(
        Paragraph::new(info_lines).wrap(Wrap { trim: true }),
        info_inner,
    );

    render_text_field(
        frame,
        chunks[1],
        theme,
        "Command & Arguments (e.g. npm.cmd run dev, python app.py, cmd /c echo READY)",
        &state.run_view.command_input,
        "Type executable and arguments...",
        state.run_view.cursor,
        focused && state.run_view.focus == RunFocus::CommandInput,
    );

    let btn_style = if focused && state.run_view.focus == RunFocus::LaunchButton {
        Style::default()
            .bg(theme.palette.accent)
            .fg(theme.palette.bg)
    } else {
        theme.key_cap()
    };

    let mut action_lines = vec![Line::from(vec![
        Span::raw(" "),
        Span::styled(" Enter: Run Command With Injected Secrets ", btn_style),
        Span::raw("   "),
        Span::styled("Tab: Switch focus", theme.muted()),
    ])];

    if let Some(err) = &state.run_view.error {
        action_lines.push(Line::from(Span::styled(
            format!(" {} {}", theme.glyphs.fail, sanitize_terminal_text(err)),
            theme.error(),
        )));
    } else if let Some(out) = &state.run_view.last_outcome {
        let style = if out.exit_code == 0 {
            theme.success()
        } else {
            theme.warning()
        };
        action_lines.push(Line::from(Span::styled(
            format!(
                " Last Run: exit code {} · {} ms · {} variables injected",
                out.exit_code, out.duration_ms, out.injected_count
            ),
            style,
        )));
    }
    frame.render_widget(Paragraph::new(action_lines), chunks[2]);

    let hist_block = theme.panel_block("Recent Commands (This Session)", false);
    let hist_inner = hist_block.inner(chunks[3]);
    frame.render_widget(hist_block, chunks[3]);

    if state.run_view.history.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled("  Examples:", theme.subtitle())),
                Line::from(Span::styled("    npm.cmd run dev", theme.muted())),
                Line::from(Span::styled("    cargo test", theme.muted())),
                Line::from(Span::styled("    cmd /c \"echo READY\"", theme.muted())),
            ]),
            hist_inner,
        );
    } else {
        let items: Vec<ListItem> = state
            .run_view
            .history
            .iter()
            .rev()
            .take(8)
            .map(|cmd| {
                ListItem::new(Line::from(vec![
                    Span::styled(format!("  {} ", theme.glyphs.pointer), theme.accent()),
                    Span::styled(sanitize_terminal_text(cmd), theme.title()),
                ]))
            })
            .collect();
        frame.render_widget(List::new(items), hist_inner);
    }
}
