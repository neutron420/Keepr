use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders};

use super::colors::{BorderMode, ColorProfile, Palette};
use crate::security::{FIXED_MASK_ASCII, FIXED_MASK_UNICODE};

#[derive(Clone, Copy, Debug)]
pub struct GlyphSet {
    pub pointer: &'static str,
    pub bullet: &'static str,
    pub dot: &'static str,
    pub ok: &'static str,
    pub fail: &'static str,
    pub rule: &'static str,
    pub fixed_mask: &'static str,
    pub mask_char: char,
    pub border_type: BorderType,
}

impl GlyphSet {
    pub fn from_mode(mode: BorderMode) -> Self {
        match mode {
            BorderMode::Unicode => Self {
                pointer: "▸",
                bullet: "●",
                dot: "·",
                ok: "✓",
                fail: "✗",
                rule: "─",
                fixed_mask: FIXED_MASK_UNICODE,
                mask_char: '•',
                border_type: BorderType::Rounded,
            },
            BorderMode::Ascii => Self {
                pointer: ">",
                bullet: "*",
                dot: "-",
                ok: "+",
                fail: "x",
                rule: "-",
                fixed_mask: FIXED_MASK_ASCII,
                mask_char: '*',
                border_type: BorderType::Plain,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub palette: Palette,
    pub glyphs: GlyphSet,
    pub border_mode: BorderMode,
    pub color_profile: ColorProfile,
}

impl Theme {
    pub fn new(color_profile: ColorProfile, border_mode: BorderMode) -> Self {
        Self {
            palette: Palette::from_profile(color_profile),
            glyphs: GlyphSet::from_mode(border_mode),
            border_mode,
            color_profile,
        }
    }

    pub fn app_bg(&self) -> Style {
        Style::default()
            .bg(self.palette.bg)
            .fg(self.palette.text_primary)
    }

    pub fn surface(&self) -> Style {
        Style::default()
            .bg(self.palette.surface)
            .fg(self.palette.text_primary)
    }

    pub fn elevated(&self) -> Style {
        Style::default()
            .bg(self.palette.elevated)
            .fg(self.palette.text_primary)
    }

    pub fn title(&self) -> Style {
        Style::default()
            .fg(self.palette.text_primary)
            .add_modifier(Modifier::BOLD)
    }

    pub fn subtitle(&self) -> Style {
        Style::default().fg(self.palette.text_secondary)
    }

    pub fn muted(&self) -> Style {
        Style::default().fg(self.palette.text_muted)
    }

    pub fn accent(&self) -> Style {
        Style::default()
            .fg(self.palette.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn selected_row(&self) -> Style {
        Style::default()
            .bg(self.palette.selected_surface)
            .fg(self.palette.text_primary)
            .add_modifier(Modifier::BOLD)
    }

    pub fn success(&self) -> Style {
        Style::default().fg(self.palette.success)
    }

    pub fn warning(&self) -> Style {
        Style::default().fg(self.palette.warning)
    }

    pub fn error(&self) -> Style {
        Style::default().fg(self.palette.error)
    }

    pub fn key_cap(&self) -> Style {
        Style::default()
            .bg(self.palette.elevated)
            .fg(self.palette.text_secondary)
            .add_modifier(Modifier::BOLD)
    }

    pub fn panel_block<'a>(&self, title: &'a str, focused: bool) -> Block<'a> {
        let border_color = if focused {
            self.palette.accent
        } else {
            self.palette.border
        };
        let title_style = if focused {
            self.accent()
        } else {
            self.subtitle()
        };
        Block::default()
            .borders(Borders::ALL)
            .border_type(self.glyphs.border_type)
            .border_style(Style::default().fg(border_color))
            .style(self.surface())
            .title(ratatui::text::Span::styled(
                format!(" {} ", title),
                title_style,
            ))
    }

    pub fn modal_block<'a>(&self, title: &'a str, danger: bool) -> Block<'a> {
        let border_color = if danger {
            self.palette.error
        } else {
            self.palette.accent
        };
        Block::default()
            .borders(Borders::ALL)
            .border_type(self.glyphs.border_type)
            .border_style(Style::default().fg(border_color))
            .style(self.elevated())
            .title(ratatui::text::Span::styled(
                format!(" {} ", title),
                Style::default()
                    .fg(if danger {
                        self.palette.error
                    } else {
                        self.palette.text_primary
                    })
                    .add_modifier(Modifier::BOLD),
            ))
    }
}
