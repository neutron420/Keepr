use ratatui::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorProfile {
    TrueColor,
    Ansi16,
}

impl ColorProfile {
    pub fn label(self) -> &'static str {
        match self {
            ColorProfile::TrueColor => "TrueColor (Dark Slate)",
            ColorProfile::Ansi16 => "ANSI-16 Fallback",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ColorProfile::TrueColor => ColorProfile::Ansi16,
            ColorProfile::Ansi16 => ColorProfile::TrueColor,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BorderMode {
    Unicode,
    Ascii,
}

impl BorderMode {
    pub fn label(self) -> &'static str {
        match self {
            BorderMode::Unicode => "Unicode Box",
            BorderMode::Ascii => "ASCII Compatible",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            BorderMode::Unicode => BorderMode::Ascii,
            BorderMode::Ascii => BorderMode::Unicode,
        }
    }
}

/// Restrained dark-first palette tuned for readability in Windows Terminal.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub elevated: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub selected_surface: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
}

impl Palette {
    pub fn from_profile(profile: ColorProfile) -> Self {
        match profile {
            ColorProfile::TrueColor => Self {
                bg: Color::Rgb(0x11, 0x13, 0x15),
                surface: Color::Rgb(0x18, 0x1B, 0x1F),
                elevated: Color::Rgb(0x20, 0x24, 0x2A),
                border: Color::Rgb(0x30, 0x36, 0x3D),
                text_primary: Color::Rgb(0xE6, 0xED, 0xF3),
                text_secondary: Color::Rgb(0xA0, 0xA8, 0xB3),
                text_muted: Color::Rgb(0x6E, 0x76, 0x81),
                accent: Color::Rgb(0x80, 0xB8, 0xA3),
                selected_surface: Color::Rgb(0x20, 0x34, 0x2E),
                success: Color::Rgb(0x7C, 0xB8, 0x9A),
                warning: Color::Rgb(0xD4, 0xB2, 0x76),
                error: Color::Rgb(0xD9, 0x82, 0x82),
            },
            ColorProfile::Ansi16 => Self {
                bg: Color::Reset,
                surface: Color::Black,
                elevated: Color::DarkGray,
                border: Color::DarkGray,
                text_primary: Color::White,
                text_secondary: Color::Gray,
                text_muted: Color::DarkGray,
                accent: Color::Cyan,
                selected_surface: Color::DarkGray,
                success: Color::Green,
                warning: Color::Yellow,
                error: Color::Red,
            },
        }
    }
}
