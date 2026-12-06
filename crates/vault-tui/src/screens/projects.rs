use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::components::table::render_clean_table;
use crate::components::text_input::render_text_field;
use crate::error::format_timestamp_utc;
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, ShellFocus};
use crate::theme::Theme;

pub fn render_projects_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(6),
            Constraint::Length(2),
        ])
        .split(area);

    render_text_field(
        frame,
        chunks[0],
        theme,
        "Filter Projects (press / to type, Enter/Esc to return)",
        &state.projects_view.filter,
        "Filter by project name or description...",
        state.projects_view.filter_cursor,
        focused && state.projects_view.search_active,
    );

    let list_block = theme.panel_block("Projects", focused && !state.projects_view.search_active);
    let inner = list_block.inner(chunks[1]);
    frame.render_widget(list_block, chunks[1]);

    let filtered = state.filtered_projects();
    if filtered.is_empty() {
        let msg = if state.projects.is_empty() {
            "  No projects in this vault yet. Press 'n' to create one."
        } else {
            "  No projects match the current filter."
        };
        frame.render_widget(Paragraph::new(Span::styled(msg, theme.muted())), inner);
    } else {
        let selected = state
            .projects_view
            .selected_index
            .min(filtered.len().saturating_sub(1));

        let rows: Vec<Vec<String>> = filtered
            .iter()
            .map(|proj| {
                let marker = if state.active_project.as_deref() == Some(proj.name.as_str()) {
                    format!("{} ", theme.glyphs.bullet)
                } else {
                    "  ".to_string()
                };
                let envs_text = proj
                    .environments
                    .iter()
                    .map(|(env, cnt)| format!("{} ({})", env, cnt))
                    .collect::<Vec<_>>()
                    .join(", ");
                vec![
                    format!("{}{}", marker, sanitize_terminal_text(&proj.name)),
                    envs_text,
                    proj.total_secrets.to_string(),
                    format_timestamp_utc(proj.updated_at),
                ]
            })
            .collect();

        render_clean_table(
            frame,
            inner,
            theme,
            vec!["PROJECT", "ENVIRONMENTS", "VARS", "UPDATED"],
            rows,
            vec![
                Constraint::Percentage(24),
                Constraint::Percentage(44),
                Constraint::Length(7),
                Constraint::Percentage(25),
            ],
            Some(selected),
        );
    }

    let footer = Line::from(vec![
        Span::styled("  Enter ", theme.key_cap()),
        Span::styled(" Select & View Secrets   ", theme.subtitle()),
        Span::styled(" n ", theme.key_cap()),
        Span::styled(" New   ", theme.subtitle()),
        Span::styled(" r ", theme.key_cap()),
        Span::styled(" Rename   ", theme.subtitle()),
        Span::styled(" e ", theme.key_cap()),
        Span::styled(" Add Env   ", theme.subtitle()),
        Span::styled(" d ", theme.key_cap()),
        Span::styled(" Delete", theme.error()),
    ]);
    frame.render_widget(Paragraph::new(footer), chunks[2]);
}
