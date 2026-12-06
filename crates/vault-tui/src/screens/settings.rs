use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::error::format_duration_compact;
use crate::state::{AppState, ShellFocus};
use crate::theme::Theme;

pub fn render_settings_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(11), Constraint::Min(7)])
        .split(area);

    let cfg_block = theme.panel_block("Runtime Security & Interface Preferences", focused);
    let cfg_inner = cfg_block.inner(chunks[0]);
    frame.render_widget(cfg_block, chunks[0]);

    let rows = vec![
        (
            "Session Idle Auto-Lock Timeout",
            format_duration_compact(state.overview.idle_timeout_secs),
            "Cycle 5m / 15m / 30m / 60m",
        ),
        (
            "Color Palette",
            state.prefs.color_profile.label().to_string(),
            "Dark Slate TrueColor or ANSI-16",
        ),
        (
            "Box Drawing Style",
            state.prefs.border_mode.label().to_string(),
            "Unicode rounded or ASCII plain",
        ),
        (
            "Reduced Motion",
            if state.prefs.reduced_motion {
                "Enabled (static)"
            } else {
                "Disabled (spinner)"
            }
            .to_string(),
            "Disables spinner animation",
        ),
        (
            "Mouse Events",
            if state.prefs.mouse_enabled {
                "Enabled"
            } else {
                "Keyboard only"
            }
            .to_string(),
            "Click sidebar / rows cleanly",
        ),
        (
            "Change Master Password",
            "Re-wrap Argon2id slot".to_string(),
            "Enter to open password dialog",
        ),
    ];

    let items: Vec<ListItem> = rows
        .into_iter()
        .enumerate()
        .map(|(idx, (name, val, hint))| {
            let selected = idx == state.settings_view.selected;
            let row_style = if selected {
                theme.selected_row()
            } else {
                theme.surface()
            };
            let pointer = if selected { theme.glyphs.pointer } else { " " };
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {} ", pointer), theme.accent()),
                Span::styled(format!("{:<32}", name), theme.title()),
                Span::styled(format!("{:<24}", val), theme.accent()),
                Span::styled(hint, theme.muted()),
            ]))
            .style(row_style)
        })
        .collect();
    frame.render_widget(List::new(items), cfg_inner);

    let info_block = theme.panel_block("Security Architecture & Compatibility", false);
    let info_inner = info_block.inner(chunks[1]);
    frame.render_widget(info_block, chunks[1]);

    let info = vec![
        Line::from(vec![
            Span::styled("  Version:        ", theme.muted()),
            Span::styled(format!("vault-cli / vault-tui v{}", env!("CARGO_PKG_VERSION")), theme.title()),
        ]),
        Line::from(vec![
            Span::styled("  Encryption:     ", theme.muted()),
            Span::styled("Argon2id + XChaCha20-Poly1305 + HKDF-SHA256 + VirtualLock RAM", theme.subtitle()),
        ]),
        Line::from(vec![
            Span::styled("  Windows Scope:  ", theme.muted()),
            Span::styled("Windows 10 / 11 NTFS owner DACL, locked direct storage access", theme.subtitle()),
        ]),
        Line::from(vec![
            Span::styled("  Windows Hello:  ", theme.muted()),
            Span::styled("Requires MSIX Package Identity (unpackaged CLI uses password / key-file / recovery)", theme.subtitle()),
        ]),
        Line::from(vec![
            Span::styled("  Scrollback:     ", theme.muted()),
            Span::styled("Alternate console screen clears buffer on exit; Ctrl+Shift/Win history cannot be wiped by user processes", theme.muted()),
        ]),
    ];
    frame.render_widget(Paragraph::new(info).wrap(Wrap { trim: true }), info_inner);
}
