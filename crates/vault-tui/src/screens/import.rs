use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::components::table::render_clean_table;
use crate::components::text_input::render_text_field;
use crate::security::sanitize_terminal_text;
use crate::services::ConflictStrategy;
use crate::state::{AppState, ImportFocus, ShellFocus};
use crate::theme::Theme;

pub fn render_import_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // target project/env
            Constraint::Length(3), // file path input
            Constraint::Length(3), // strategy + buttons
            Constraint::Min(6),    // preview keys only
            Constraint::Length(2), // status/error
        ])
        .split(area);

    let proj_display = state
        .active_project
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| "default (will be created)".to_string());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("  Target Workspace: ", theme.muted()),
            Span::styled(proj_display, theme.title()),
            Span::styled(" / ", theme.muted()),
            Span::styled(sanitize_terminal_text(&state.active_env), theme.accent()),
            Span::styled("   (Switch project in [2], env via Alt+V)", theme.muted()),
        ])),
        chunks[0],
    );

    render_text_field(
        frame,
        chunks[1],
        theme,
        "Source .env File Path",
        &state.import_view.path_input,
        "C:\\path\\to\\.env.local",
        state.import_view.cursor,
        focused && state.import_view.focus == ImportFocus::PathInput,
    );

    let strat_style = if focused && state.import_view.focus == ImportFocus::StrategyToggle {
        theme.selected_row()
    } else {
        theme.key_cap()
    };
    let preview_style = if focused && state.import_view.focus == ImportFocus::PreviewButton {
        Style::default()
            .bg(theme.palette.accent)
            .fg(theme.palette.bg)
    } else {
        theme.key_cap()
    };
    let confirm_style = if focused && state.import_view.focus == ImportFocus::ConfirmButton {
        Style::default()
            .bg(theme.palette.success)
            .fg(theme.palette.bg)
    } else if state.import_view.preview.is_some() {
        theme.key_cap()
    } else {
        theme.muted()
    };

    let controls = Line::from(vec![
        Span::styled("  Conflicts: ", theme.muted()),
        Span::styled(
            format!(" {} ", state.import_view.strategy.label()),
            strat_style,
        ),
        Span::raw("   "),
        Span::styled(" Preview .env Keys ", preview_style),
        Span::raw("   "),
        Span::styled(" Confirm & Import ", confirm_style),
    ]);
    frame.render_widget(Paragraph::new(controls), chunks[2]);

    let preview_block = theme.panel_block("Import Preview (Variable Names Only)", false);
    let inner = preview_block.inner(chunks[3]);
    frame.render_widget(preview_block, chunks[3]);

    if let Some(preview) = &state.import_view.preview {
        if preview.entries.is_empty() {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    "  Parsed file contains 0 key-value entries.",
                    theme.muted(),
                )),
                inner,
            );
        } else {
            let rows: Vec<Vec<String>> = preview
                .entries
                .iter()
                .map(|entry| {
                    let action = if entry.is_conflict {
                        match state.import_view.strategy {
                            ConflictStrategy::Overwrite => "CONFLICT -> Overwrite",
                            ConflictStrategy::SkipExisting => "CONFLICT -> Skip",
                        }
                    } else {
                        "NEW -> Import"
                    };
                    vec![
                        sanitize_terminal_text(&entry.key),
                        action.to_string(),
                        theme.glyphs.fixed_mask.to_string(),
                    ]
                })
                .collect();

            let sel = state
                .import_view
                .selected_row
                .min(preview.entries.len().saturating_sub(1));
            render_clean_table(
                frame,
                inner,
                theme,
                vec!["KEY NAME", "RESOLUTION", "VALUE PREVIEW"],
                rows,
                vec![
                    Constraint::Percentage(40),
                    Constraint::Percentage(35),
                    Constraint::Percentage(25),
                ],
                Some(sel),
            );
        }
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "  Enter a .env file path above and run Preview to inspect keys without exposing secret values.",
                theme.muted(),
            )),
            inner,
        );
    }

    let status_line = if let Some(err) = &state.import_view.error {
        Line::from(Span::styled(
            format!("  {} {}", theme.glyphs.fail, sanitize_terminal_text(err)),
            theme.error(),
        ))
    } else if let Some((imp, skp)) = state.import_view.last_result {
        Line::from(Span::styled(
            format!(
                "  {} Imported {} variable(s), skipped {} existing.",
                theme.glyphs.ok, imp, skp
            ),
            theme.success(),
        ))
    } else if let Some(p) = &state.import_view.preview {
        Line::from(Span::styled(
            format!(
                "  Ready: {} new, {} existing conflict(s). Tab to Confirm & Import.",
                p.new_count, p.conflict_count
            ),
            theme.accent(),
        ))
    } else {
        Line::from(Span::styled(
            "  Tab: move between Path, Conflict mode, Preview, and Confirm.",
            theme.muted(),
        ))
    };
    frame.render_widget(Paragraph::new(status_line), chunks[4]);
}
