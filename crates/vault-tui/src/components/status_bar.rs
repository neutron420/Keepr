use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::action::NotificationLevel;
use crate::router::ScreenId;
use crate::security::sanitize_terminal_text;
use crate::state::AppState;
use crate::theme::Theme;

pub fn render_status_bar(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.height == 0 {
        return;
    }

    if area.height >= 2 {
        let top_row = Rect::new(area.x, area.y, area.width, 1);
        if let Some(toast) = &state.toast {
            let (badge, style) = match toast.level {
                NotificationLevel::Info => (" INFO ", theme.accent()),
                NotificationLevel::Success => (" OK ", theme.success()),
                NotificationLevel::Warning => (" WARN ", theme.warning()),
                NotificationLevel::Error => (" ERR ", theme.error()),
            };
            let line = Line::from(vec![
                Span::styled(format!(" {} ", badge.trim()), style),
                Span::raw(" "),
                Span::styled(sanitize_terminal_text(&toast.message), theme.title()),
            ]);
            frame.render_widget(
                Paragraph::new(line).style(Style::default().bg(theme.palette.elevated)),
                top_row,
            );
        } else {
            let rule = theme.glyphs.rule.repeat(area.width as usize);
            frame.render_widget(
                Paragraph::new(Span::styled(
                    rule,
                    Style::default().fg(theme.palette.border),
                ))
                .style(Style::default().bg(theme.palette.bg)),
                top_row,
            );
        }
    }

    let hint_row = Rect::new(
        area.x,
        area.y + area.height.saturating_sub(1),
        area.width,
        1,
    );
    let context_hint = match state.screen {
        ScreenId::Unlock => "Tab: Field  F2: Auth Mode  Ctrl+H: Peek  Enter: Submit  Esc: Quit",
        ScreenId::Overview => {
            "1-8: Screens  n: New Project  r: Reload  Ctrl+K: Palette  ?: Help  L: Lock"
        }
        ScreenId::Projects => {
            "/: Filter  n: New  r: Rename  e: Add Env  d: Delete  Enter: Open Secrets"
        }
        ScreenId::Secrets => "/: Search  v: Env  a: Add  e: Edit  r: Reveal (10s)  d: Delete",
        ScreenId::Run => "Tab: Command/Launch  v: Env  Enter: Run Child Command",
        ScreenId::Import => "Tab: Field  Enter: Action  v: Env  Ctrl+K: Palette",
        ScreenId::Export => "Tab: Field  Space: Overwrite  v: Env  Enter: Export",
        ScreenId::Backup => "Tab: Field  Enter: Action  Ctrl+R: Rotate Recovery Code",
        ScreenId::Settings => "Up/Down: Select  Enter/Space: Toggle/Edit  L: Lock  q: Quit",
    };

    let global = "  Ctrl+K Commands   ? Help   q Quit ";
    let line = Line::from(vec![
        Span::styled(format!("  {}", context_hint), theme.muted()),
        Span::styled(global, theme.subtitle()),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.palette.bg)),
        hint_row,
    );
}
