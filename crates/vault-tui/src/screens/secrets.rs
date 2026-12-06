use std::time::Instant;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use crate::components::table::render_clean_table;
use crate::components::text_input::render_text_field;
use crate::error::format_timestamp_utc;
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, SecretsFocus, ShellFocus};
use crate::theme::Theme;

pub fn render_secrets_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // env pills
            Constraint::Length(3), // search input
            Constraint::Min(6),    // table
            Constraint::Length(4), // active reveal / action bar
        ])
        .split(area);

    render_env_bar(frame, chunks[0], state, theme);

    render_text_field(
        frame,
        chunks[1],
        theme,
        "Search Key or Category Metadata (/ to focus)",
        &state.secrets_view.search,
        "Search variable names or categories (never searches plaintext values)...",
        state.secrets_view.search_cursor,
        focused && state.secrets_view.focus == SecretsFocus::Search,
    );

    let proj_title = match &state.active_project {
        Some(p) => format!(
            "Secrets · {} [{}]",
            sanitize_terminal_text(p),
            sanitize_terminal_text(&state.active_env)
        ),
        None => "Secrets".to_string(),
    };

    let table_block = theme.panel_block(
        &proj_title,
        focused && state.secrets_view.focus == SecretsFocus::Table,
    );
    let inner = table_block.inner(chunks[2]);
    frame.render_widget(table_block, chunks[2]);

    if state.active_project.is_none() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "  No project selected. Press 'n' to create one, or open [5] Import to import a .env file.",
                theme.muted(),
            )),
            inner,
        );
    } else {
        let filtered = state.filtered_secrets();
        if filtered.is_empty() {
            let msg = if state.secrets.is_empty() {
                "  No variables in this environment. Press 'a' to add a secret or open [5] Import."
            } else {
                "  No variable keys or categories match your search."
            };
            frame.render_widget(Paragraph::new(Span::styled(msg, theme.muted())), inner);
        } else {
            let selected = state
                .secrets_view
                .selected_index
                .min(filtered.len().saturating_sub(1));

            let now = Instant::now();
            let active_reveal = state.secrets_view.revealed.as_ref().filter(|rev| {
                rev.expires_at > now
                    && Some(rev.project.as_str()) == state.active_project.as_deref()
                    && rev.env == state.active_env
            });

            let rows: Vec<Vec<String>> = filtered
                .iter()
                .map(|row| {
                    let is_revealed = active_reveal.is_some_and(|r| r.key == row.key);
                    let value_cell = if is_revealed {
                        let rev = active_reveal.unwrap();
                        let secs = rev.expires_at.saturating_duration_since(now).as_secs();
                        format!(
                            "{}  [visible {}s]",
                            sanitize_terminal_text(rev.value.expose_secret()),
                            secs + 1
                        )
                    } else {
                        theme.glyphs.fixed_mask.to_string()
                    };
                    let cat_cell = row
                        .category
                        .as_deref()
                        .map(sanitize_terminal_text)
                        .unwrap_or_else(|| {
                            if row.is_secret {
                                "secret".to_string()
                            } else {
                                "config".to_string()
                            }
                        });
                    vec![
                        sanitize_terminal_text(&row.key),
                        value_cell,
                        cat_cell,
                        format_timestamp_utc(row.updated_at),
                    ]
                })
                .collect();

            render_clean_table(
                frame,
                inner,
                theme,
                vec!["KEY", "VALUE (FIXED MASK)", "TAG / KIND", "UPDATED"],
                rows,
                vec![
                    Constraint::Percentage(26),
                    Constraint::Percentage(34),
                    Constraint::Percentage(18),
                    Constraint::Percentage(22),
                ],
                Some(selected),
            );
        }
    }

    render_secrets_footer(frame, chunks[3], state, theme);
}

fn render_env_bar(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let envs = state.available_envs_for_active_project();
    let mut spans = vec![Span::styled("  Environment (v): ", theme.muted())];
    for env in envs {
        let active = env == state.active_env;
        let style = if active {
            theme.selected_row()
        } else {
            theme.subtitle()
        };
        spans.push(Span::styled(
            format!(" {} ", sanitize_terminal_text(&env)),
            style,
        ));
        spans.push(Span::raw(" "));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_secrets_footer(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let mut lines = Vec::new();
    if let Some(rev) = &state.secrets_view.revealed {
        let secs = rev
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs();
        lines.push(Line::from(vec![
            Span::styled("  Revealing ", theme.warning()),
            Span::styled(sanitize_terminal_text(&rev.key), theme.title()),
            Span::styled(
                format!(" ({}s, press r to hide): ", secs + 1),
                theme.warning(),
            ),
            Span::styled(
                sanitize_terminal_text(rev.value.expose_secret()),
                theme.accent(),
            ),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            "  Values use fixed-length masks to conceal length. Reveal one secret temporarily with 'r'.",
            theme.muted(),
        )));
    }

    lines.push(Line::from(vec![
        Span::styled("  a ", theme.key_cap()),
        Span::styled(" Add   ", theme.subtitle()),
        Span::styled(" e ", theme.key_cap()),
        Span::styled(" Edit   ", theme.subtitle()),
        Span::styled(" r ", theme.key_cap()),
        Span::styled(" Reveal/Hide   ", theme.subtitle()),
        Span::styled(" d ", theme.key_cap()),
        Span::styled(" Delete   ", theme.error()),
        Span::styled(" v ", theme.key_cap()),
        Span::styled(" Switch Env", theme.subtitle()),
    ]));
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}
