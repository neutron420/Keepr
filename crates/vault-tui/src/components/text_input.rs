use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::security::sanitize_terminal_text;
use crate::theme::Theme;

/// Handles line-editing keystrokes on ordinary non-secret text fields.
pub fn handle_plain_text_key(text: &mut String, cursor: &mut usize, key: KeyEvent) -> bool {
    let char_len = text.chars().count();
    if *cursor > char_len {
        *cursor = char_len;
    }

    match key.code {
        KeyCode::Char(ch) if !ch.is_control() => {
            let byte_idx = char_to_byte(text, *cursor);
            text.insert(byte_idx, ch);
            *cursor += 1;
            true
        }
        KeyCode::Backspace => {
            if *cursor > 0 {
                let start = char_to_byte(text, *cursor - 1);
                let end = char_to_byte(text, *cursor);
                text.replace_range(start..end, "");
                *cursor -= 1;
                return true;
            }
            false
        }
        KeyCode::Delete => {
            if *cursor < char_len {
                let start = char_to_byte(text, *cursor);
                let end = char_to_byte(text, *cursor + 1);
                text.replace_range(start..end, "");
                return true;
            }
            false
        }
        KeyCode::Left => {
            if *cursor > 0 {
                *cursor -= 1;
            }
            true
        }
        KeyCode::Right => {
            if *cursor < char_len {
                *cursor += 1;
            }
            true
        }
        KeyCode::Home => {
            *cursor = 0;
            true
        }
        KeyCode::End => {
            *cursor = char_len;
            true
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_text_field(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    label: &str,
    value: &str,
    placeholder: &str,
    cursor_chars: usize,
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

    if value.is_empty() && !focused {
        frame.render_widget(
            Paragraph::new(Span::styled(
                sanitize_terminal_text(placeholder),
                theme.muted(),
            )),
            inner,
        );
        return;
    }

    let safe_text = sanitize_terminal_text(value);
    let max_width = inner.width.saturating_sub(1) as usize;
    let (visible, visible_cursor) = window_around_cursor(&safe_text, cursor_chars, max_width);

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

fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or_else(|| text.len())
}

pub fn window_around_cursor(text: &str, cursor_chars: usize, max_width: usize) -> (String, usize) {
    if max_width == 0 {
        return (String::new(), 0);
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_width {
        return (text.to_string(), cursor_chars.min(chars.len()));
    }
    let start = cursor_chars.saturating_sub(max_width.saturating_sub(1));
    let end = (start + max_width).min(chars.len());
    let slice: String = chars[start..end].iter().collect();
    (slice, cursor_chars.saturating_sub(start))
}
