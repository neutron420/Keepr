use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event as CrosstermEvent, KeyEvent, MouseEvent};
use vault_common::VaultResult;
use vault_platform::SessionLockTrigger;

use crate::services::UnlockSuccess;

#[derive(Debug)]
pub enum WorkerPayload {
    AuthResult(VaultResult<UnlockSuccess>),
}

pub enum AppEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(u16, u16),
    Tick,
    OsSessionLock(SessionLockTrigger),
    WorkerDone {
        request_id: u64,
        auth_generation: u64,
        payload: Box<WorkerPayload>,
    },
}

/// Coordinates terminal events, periodic ticks, OS lock hooks, and background crypto jobs.
pub struct EventBus {
    tx: mpsc::Sender<AppEvent>,
    rx: mpsc::Receiver<AppEvent>,
    _input_thread: thread::JoinHandle<()>,
}

impl EventBus {
    pub fn start(tick_rate: Duration) -> Self {
        let (tx, rx) = mpsc::channel();

        let monitor_tx = tx.clone();
        let _ = vault_platform::spawn_session_lock_monitor(move |trigger| {
            let _ = monitor_tx.send(AppEvent::OsSessionLock(trigger));
        });

        let input_tx = tx.clone();
        let input_thread = thread::Builder::new()
            .name("keepr-tui-events".to_string())
            .spawn(move || loop {
                match event::poll(tick_rate) {
                    Ok(true) => match event::read() {
                        Ok(CrosstermEvent::Key(k)) => {
                            if input_tx.send(AppEvent::Key(k)).is_err() {
                                break;
                            }
                        }
                        Ok(CrosstermEvent::Mouse(m)) => {
                            if input_tx.send(AppEvent::Mouse(m)).is_err() {
                                break;
                            }
                        }
                        Ok(CrosstermEvent::Resize(w, h)) => {
                            if input_tx.send(AppEvent::Resize(w, h)).is_err() {
                                break;
                            }
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    },
                    Ok(false) => {
                        if input_tx.send(AppEvent::Tick).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            })
            .expect("spawn TUI event loop thread");

        Self {
            tx,
            rx,
            _input_thread: input_thread,
        }
    }

    pub fn sender(&self) -> mpsc::Sender<AppEvent> {
        self.tx.clone()
    }

    pub fn recv(&self) -> Result<AppEvent, mpsc::RecvError> {
        self.rx.recv()
    }

    pub fn try_recv(&self) -> Result<AppEvent, mpsc::TryRecvError> {
        self.rx.try_recv()
    }
}
