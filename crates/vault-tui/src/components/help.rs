use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::components::dialog::centered_rect;
use crate::theme::Theme;

pub fn render_help_modal(frame: &mut Frame, area: Rect, theme: &Theme) {
    let rect = centered_rect(76, 22, area);
    frame.render_widget(Clear, rect);

    let block = theme.modal_block("Keepr TUI - Keyboard Shortcuts & Security", false);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Min(8), Constraint::Length(1)])
        .split(inner);

    let rows = vec![
        Line::from(Span::styled("Global Navigation", theme.accent())),
        Line::from("  1-8 / Alt+1-8   Jump to Overview .. Settings (Alt+1-8 works inside inputs)"),
        Line::from("  Tab / Shift+Tab Cycle focus between Sidebar and Screen controls"),
        Line::from(
            "  Ctrl+K / F2     Open Command Palette  ·  ? / F1: Help  ·  L: Lock  ·  q: Quit",
        ),
        Line::from(""),
        Line::from(Span::styled("Workspace & Secrets", theme.accent())),
        Line::from("  v / Alt+V       Switch environment   ·  [ / ]: Cycle active project"),
        Line::from("  /               Search key or category metadata (Projects / Secrets)"),
        Line::from("  a / e / d / r   Add / Edit / Delete / Reveal secret (10s TTL, no clipboard)"),
        Line::from("  n / r / e       Create project / Rename project / Add custom environment"),
        Line::from(""),
        Line::from(Span::styled("Security Safeguards", theme.accent())),
        Line::from(
            "  - Fixed-width masks conceal secret length; values are zeroized on lock/exit.",
        ),
        Line::from("  - Child commands inject RAM-only env directly without shell string parsing."),
        Line::from("  - Windows lock/suspend events & idle timeout automatically lock session."),
    ];

    frame.render_widget(Paragraph::new(rows).wrap(Wrap { trim: false }), chunks[0]);
    frame.render_widget(
        Paragraph::new(Span::styled(" Esc or ? to close ", theme.key_cap())),
        chunks[1],
    );
}
