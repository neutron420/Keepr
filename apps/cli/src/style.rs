use crate::BRAND;

pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[2m";
pub const GREEN: &str = "\x1b[32m";
pub const YELLOW: &str = "\x1b[33m";
pub const RED: &str = "\x1b[31m";
pub const CYAN: &str = "\x1b[36m";
pub const MAGENTA: &str = "\x1b[35m";

#[cfg(windows)]
pub fn enable_ansi() {
    use std::os::windows::io::AsRawHandle;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

    unsafe {
        extern "system" {
            fn GetConsoleMode(h: *mut std::ffi::c_void, m: *mut u32) -> i32;
            fn SetConsoleMode(h: *mut std::ffi::c_void, m: u32) -> i32;
        }
        for handle in [
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ] {
            let mut mode: u32 = 0;
            if GetConsoleMode(handle, &mut mode) != 0 {
                let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn enable_ansi() {}

pub fn clear_screen() {
    print!("\x1b[2J\x1b[H");
}

pub fn print_ok(msg: &str) {
    eprintln!("{}{}  ✓{} {}", BOLD, GREEN, RESET, msg);
}

pub fn print_warn(msg: &str) {
    eprintln!("{}{}  !{} {}", BOLD, YELLOW, RESET, msg);
}

pub fn print_err(msg: &str) {
    eprintln!("{}{}  ✗{} {}", BOLD, RED, RESET, msg);
}

pub fn print_field(label: &str, value: &str) {
    println!("  {}{:<20}{} {}", DIM, label, RESET, value);
}

pub fn print_banner(subtitle: &str) {
    println!(
        "\n{}{}  {} CLI{}  {}{}{}",
        BOLD, CYAN, BRAND, RESET, DIM, subtitle, RESET
    );
    println!(
        "  {}────────────────────────────────────────────────────────────{}",
        DIM, RESET
    );
}

pub fn render_recovery_box(recovery_code: &str) {
    eprintln!(
        "\n  {}{}┌─────────────────────────────────────────────────────────────┐{}",
        BOLD, YELLOW, RESET
    );
    eprintln!(
        "  {}{}│  EMERGENCY RECOVERY CODE — STORE THIS SAFELY OFFLINE       │{}",
        BOLD, YELLOW, RESET
    );
    eprintln!(
        "  {}{}├─────────────────────────────────────────────────────────────┤{}",
        BOLD, YELLOW, RESET
    );
    eprintln!(
        "  {}{}│  {}{}{}{}",
        BOLD, YELLOW, RESET, recovery_code, YELLOW, RESET
    );
    eprintln!(
        "  {}{}├─────────────────────────────────────────────────────────────┤{}",
        BOLD, YELLOW, RESET
    );
    eprintln!(
        "  {}{}│  If you lose your password, this is the ONLY way to        │{}",
        BOLD, YELLOW, RESET
    );
    eprintln!(
        "  {}{}│  recover your secrets. Write it down and store it safely.   │{}",
        BOLD, YELLOW, RESET
    );
    eprintln!(
        "  {}{}└─────────────────────────────────────────────────────────────┘{}",
        BOLD, YELLOW, RESET
    );
    eprintln!();
}

pub fn format_timestamp(epoch: u64) -> String {
    let secs = epoch as i64;
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + (if mp < 10 { 3 } else { -9 });
    let y = if m <= 2 { y + 1 } else { y };

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        y, m, d, hours, minutes, seconds
    )
}

pub fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn format_countdown(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}
