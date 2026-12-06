use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::security::{sanitize_terminal_text, SecureTextBuffer};
use crate::theme::Theme;

use super::text_input::window_around_cursor;

/// Handles keystrokes directly on a zeroized `SecureTextBuffer`.
pub fn handle_secure_input_key(buf: &mut SecureTextBuffer, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Char(ch) if !ch.is_control() => {
            buf.insert_char(ch);
            true
        }
        KeyCode::Backspace => {
            buf.backspace();
            true
        }
        KeyCode::Delete => {
            buf.delete();
            true
        }
        KeyCode::Left => {
            buf.move_left();
            true
        }
        KeyCode::Right => {
            buf.move_right();
            true
        }
        KeyCode::Home => {
            buf.move_home();
            true
        }
        KeyCode::End => {
            buf.move_end();
            true
        }
        _ => false,
    }
}

/// Renders a zeroized secret input field with masked glyphs unless explicitly revealed.
#[allow(clippy::too_many_arguments)]
pub fn render_secure_field(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    label: &str,
    buf: &SecureTextBuffer,
    masked: bool,
    placeholder: &str,
    focused: bool,
) {
    let border_color = if focused {
        theme.palette.accent
    } else {
        theme.palette.border
    };
    let label_style = if focused {
        theme.accent()
    } else {
        theme.subtitle()
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(theme.glyphs.border_type)
        .border_style(Style::default().fg(border_color))
        .style(theme.surface())
        .title(Span::styled(format!(" {} ", label), label_style));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if buf.is_empty() && !focused {
        frame.render_widget(
            Paragraph::new(Span::styled(placeholder, theme.muted())),
            inner,
        );
        return;
    }

    let max_width = inner.width.saturating_sub(1) as usize;
    let display = if masked {
        std::iter::repeat_n(theme.glyphs.mask_char, buf.len_chars()).collect::<String>()
    } else {
        sanitize_terminal_text(buf.as_str())
    };
    let (visible, visible_cursor) = window_around_cursor(&display, buf.cursor_chars(), max_width);

    if focused {
        let mut chars: Vec<char> = visible.chars().collect();
        let cur = visible_cursor.min(chars.len());
        let before: String = chars.drain(..cur).collect();
        let (cursor_ch, after): (String, String) = if chars.is_empty() {
            (" ".to_string(), String::new())
        } else {
            let head = chars.remove(0).to_string();
            let rest: String = chars.into_iter().collect();
            (head, rest)
        };
        let line = Line::from(vec![
            Span::styled(before, Style::default().fg(theme.palette.text_primary)),
            Span::styled(
                cursor_ch,
                Style::default()
                    .bg(theme.palette.accent)
                    .fg(theme.palette.bg),
            ),
            Span::styled(after, Style::default().fg(theme.palette.text_primary)),
        ]);
        frame.render_widget(Paragraph::new(line), inner);
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                visible,
                Style::default().fg(theme.palette.text_primary),
            )),
            inner,
        );
    }
}
