use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::error::format_duration_compact;
use crate::security::sanitize_terminal_text;
use crate::state::AppState;
use crate::theme::Theme;

pub fn render_header(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.height == 0 {
        return;
    }

    let header_row = Rect::new(area.x, area.y, area.width, 1);
    let workspace_label = if state.overview.unlocked {
        match &state.active_project {
            Some(proj) => format!(
                "{} / {}",
                sanitize_terminal_text(proj),
                sanitize_terminal_text(&state.active_env)
            ),
            None => "no project selected".to_string(),
        }
    } else if state.overview.vault_exists {
        "locked vault".to_string()
    } else {
        "first-time setup".to_string()
    };

    let status_text = if state.overview.unlocked {
        format!(
            " {} Unlocked · {} ",
            theme.glyphs.bullet,
            format_duration_compact(state.overview.idle_remaining_secs)
        )
    } else if state.overview.vault_exists {
        format!(" {} Locked ", theme.glyphs.dot)
    } else {
        " Uninitialized ".to_string()
    };

    let status_style = if state.overview.unlocked {
        if state.overview.idle_remaining_secs <= 60 {
            theme.warning()
        } else {
            theme.success()
        }
    } else {
        theme.warning()
    };

    let left_prefix = "  Keepr   ";
    let used_len =
        left_prefix.len() + workspace_label.chars().count() + status_text.chars().count() + 2;
    let spacer_len = (area.width as usize).saturating_sub(used_len);

    let line = Line::from(vec![
        Span::styled(left_prefix, theme.title()),
        Span::styled(workspace_label, theme.subtitle()),
        Span::raw(" ".repeat(spacer_len)),
        Span::styled(status_text, status_style),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.palette.bg)),
        header_row,
    );

    if area.height >= 2 {
        let rule_row = Rect::new(area.x, area.y + 1, area.width, 1);
        let rule = theme.glyphs.rule.repeat(area.width as usize);
        frame.render_widget(
            Paragraph::new(Span::styled(
                rule,
                Style::default().fg(theme.palette.border),
            ))
            .style(Style::default().bg(theme.palette.bg)),
            rule_row,
        );
    }
}
