use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use ratatui::Frame;

use crate::router::NAV_SCREENS;
use crate::state::{AppState, ShellFocus};
use crate::theme::Theme;

pub fn render_sidebar(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Sidebar;
    let border_color = if focused {
        theme.palette.accent
    } else {
        theme.palette.border
    };

    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(theme.palette.surface));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let items: Vec<ListItem> = NAV_SCREENS
        .iter()
        .enumerate()
        .map(|(idx, screen)| {
            let is_current = state.screen == *screen;
            let is_cursor = focused && state.sidebar_index == idx;
            let marker = if is_current || is_cursor {
                format!(" {} ", theme.glyphs.pointer)
            } else {
                "   ".to_string()
            };
            let key_hint = format!("{} ", idx + 1);

            let (style, text_style) = if is_cursor {
                (theme.selected_row(), theme.accent())
            } else if is_current {
                (
                    Style::default().bg(theme.palette.selected_surface),
                    theme.title(),
                )
            } else {
                (Style::default().bg(theme.palette.surface), theme.subtitle())
            };

            ListItem::new(Line::from(vec![
                Span::styled(
                    marker,
                    if is_current || is_cursor {
                        theme.accent()
                    } else {
                        theme.muted()
                    },
                ),
                Span::styled(key_hint, theme.muted()),
                Span::styled(screen.label(), text_style),
            ]))
            .style(style)
        })
        .collect();

    frame.render_widget(List::new(items), inner);
}

/// Compact single-line navigation strip used automatically on narrow terminals (< 78 cols).
pub fn render_compact_nav(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let mut spans = vec![Span::raw(" ")];
    for (idx, screen) in NAV_SCREENS.iter().enumerate() {
        let active = state.screen == *screen;
        let style = if active {
            theme.selected_row()
        } else {
            theme.muted()
        };
        spans.push(Span::styled(
            format!(" {}:{} ", idx + 1, screen.label()),
            style,
        ));
        spans.push(Span::raw(" "));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(theme.palette.surface)),
        area,
    );
}
