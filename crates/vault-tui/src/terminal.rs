use std::io::{self, IsTerminal, Stdout};
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen, SetTitle,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::error::TuiError;

static MOUSE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Verifies that both stdin and stdout are attached to an interactive Windows console.
pub fn ensure_interactive_terminal() -> Result<(), TuiError> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(TuiError::NotInteractiveTty);
    }
    Ok(())
}

/// Owns raw mode, alternate screen, mouse capture, and panic restoration on Windows.
pub struct TerminalSession {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    mouse_enabled: bool,
    restored: bool,
}

impl TerminalSession {
    pub fn enter(enable_mouse: bool) -> Result<Self, TuiError> {
        ensure_interactive_terminal()?;
        install_panic_hook();

        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, SetTitle("Keepr"))?;
        if enable_mouse && execute!(stdout, EnableMouseCapture).is_ok() {
            MOUSE_ACTIVE.store(true, Ordering::SeqCst);
        }

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        terminal.clear()?;

        Ok(Self {
            terminal,
            mouse_enabled: enable_mouse,
            restored: false,
        })
    }

    pub fn terminal_mut(&mut self) -> &mut Terminal<CrosstermBackend<Stdout>> {
        &mut self.terminal
    }

    /// Temporarily restores cooked console mode to execute an interactive child process.
    pub fn suspend_for_child<F, R>(&mut self, f: F) -> Result<R, TuiError>
    where
        F: FnOnce() -> R,
    {
        self.leave_tui_modes()?;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        let restore_res = self.reenter_tui_modes();
        match result {
            Ok(val) => {
                restore_res?;
                Ok(val)
            }
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    fn leave_tui_modes(&mut self) -> Result<(), TuiError> {
        let _ = disable_raw_mode();
        if self.mouse_enabled {
            let _ = execute!(self.terminal.backend_mut(), DisableMouseCapture);
            MOUSE_ACTIVE.store(false, Ordering::SeqCst);
        }
        execute!(self.terminal.backend_mut(), LeaveAlternateScreen)?;
        self.terminal.show_cursor()?;
        Ok(())
    }

    fn reenter_tui_modes(&mut self) -> Result<(), TuiError> {
        enable_raw_mode()?;
        execute!(
            self.terminal.backend_mut(),
            EnterAlternateScreen,
            SetTitle("Keepr")
        )?;
        if self.mouse_enabled && execute!(self.terminal.backend_mut(), EnableMouseCapture).is_ok() {
            MOUSE_ACTIVE.store(true, Ordering::SeqCst);
        }
        self.terminal.hide_cursor()?;
        self.terminal.clear()?;
        Ok(())
    }

    pub fn restore(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        restore_terminal_best_effort();
        let _ = self.terminal.show_cursor();
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        self.restore();
    }
}

fn restore_terminal_best_effort() {
    let _ = disable_raw_mode();
    let mut stdout = io::stdout();
    if MOUSE_ACTIVE.swap(false, Ordering::SeqCst) {
        let _ = execute!(stdout, DisableMouseCapture);
    }
    let _ = execute!(stdout, LeaveAlternateScreen);
    let _ = crossterm::execute!(stdout, crossterm::cursor::Show);
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal_best_effort();
        previous(info);
    }));
}
