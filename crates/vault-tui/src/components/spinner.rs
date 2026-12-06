use crate::theme::BorderMode;

const UNICODE_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const ASCII_FRAMES: [&str; 4] = ["|", "/", "-", "\\"];

pub fn spinner_glyph(tick: u64, border_mode: BorderMode, reduced_motion: bool) -> &'static str {
    if reduced_motion {
        return match border_mode {
            BorderMode::Unicode => "●",
            BorderMode::Ascii => "*",
        };
    }
    match border_mode {
        BorderMode::Unicode => UNICODE_FRAMES[(tick as usize) % UNICODE_FRAMES.len()],
        BorderMode::Ascii => ASCII_FRAMES[(tick as usize) % ASCII_FRAMES.len()],
    }
}
