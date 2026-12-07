use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use vault_platform::hello::{PlatformHelloProvider, WindowsHelloProvider};
use vault_session::{SessionManager, UnlockBackoff};
use vault_storage::StorageEngine;

#[derive(Clone, Serialize, Deserialize)]
pub struct LatencySnapshot {
    pub timestamp: u64,
    pub p99: u64,
    pub p95: u64,
    pub p75: u64,
    pub p50: u64,
}

fn nearest_rank(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (pct * sorted.len())
        .div_ceil(100)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    sorted[idx]
}

pub struct AppState {
    pub storage: Arc<Mutex<StorageEngine>>,
    pub session: Arc<Mutex<SessionManager>>,
    pub hello_provider: Arc<dyn PlatformHelloProvider>,
    pub vault_path: PathBuf,
    pub latency_samples: Arc<Mutex<Vec<u64>>>,
    pub latency_history: Arc<Mutex<Vec<LatencySnapshot>>>,
    pub last_payload_nonce: Mutex<Option<[u8; 24]>>,
    pub unlock_backoff: Mutex<UnlockBackoff>,
}

impl AppState {
    pub fn new() -> Self {
        let vault_path = resolve_vault_path();
        let storage = StorageEngine::new(&vault_path);
        let session = SessionManager::new(Duration::from_secs(900));

        Self {
            storage: Arc::new(Mutex::new(storage)),
            session: Arc::new(Mutex::new(session)),
            hello_provider: Arc::new(WindowsHelloProvider),
            vault_path,
            latency_samples: Arc::new(Mutex::new(Vec::new())),
            latency_history: Arc::new(Mutex::new(Vec::new())),
            last_payload_nonce: Mutex::new(None),
            unlock_backoff: Mutex::new(UnlockBackoff::new()),
        }
    }

    pub fn record_latency(&self, started: Instant) {
        let elapsed_ms = (started.elapsed().as_secs_f64() * 1000.0).ceil().max(1.0) as u64;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let mut samples = self.latency_samples.lock();
        samples.push(elapsed_ms);
        if samples.len() > 100 {
            let overflow = samples.len() - 100;
            samples.drain(0..overflow);
        }

        let mut sorted = samples.clone();
        sorted.sort_unstable();
        drop(samples);

        let snap = LatencySnapshot {
            timestamp: now,
            p99: nearest_rank(&sorted, 99),
            p95: nearest_rank(&sorted, 95),
            p75: nearest_rank(&sorted, 75),
            p50: nearest_rank(&sorted, 50),
        };

        let mut history = self.latency_history.lock();
        history.push(snap);
        if history.len() > 30 {
            let overflow = history.len() - 30;
            history.drain(0..overflow);
        }
    }
}

pub fn resolve_vault_path() -> PathBuf {
    if let Ok(path) = env::var("KEEPR_PATH") {
        return PathBuf::from(path);
    }
    if let Ok(path) = env::var("DEVVAULT_PATH") {
        return PathBuf::from(path);
    }

    let app_data = env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let keepr_path = PathBuf::from(&app_data)
        .join("Keepr")
        .join("vault.devvault");
    let legacy_path = PathBuf::from(&app_data)
        .join("DevVault")
        .join("vault.devvault");

    if keepr_path.exists() {
        return keepr_path;
    }
    if legacy_path.exists() {
        return legacy_path;
    }

    keepr_path
}
