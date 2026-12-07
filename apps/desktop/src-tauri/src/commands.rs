use crate::state::{AppState, LatencySnapshot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use vault_common::{SecretString, VaultError, VaultId, VaultResult};
use vault_core::env_parser::EnvParser;
use vault_core::format::VaultHeader;
use vault_core::lifecycle::Lifecycle;
use vault_core::models::{Project, Vault};
use vault_crypto::DataEncryptionKey;
use vault_platform::hello::HelloAvailability;
use vault_storage::StorageEngine;
use zeroize::{Zeroize, Zeroizing};

fn timed<F, R>(state: &State<'_, AppState>, op: F) -> R
where
    F: FnOnce() -> R,
{
    let started = Instant::now();
    let result = op();
    state.record_latency(started);
    result
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_key_file(path: Option<&str>) -> VaultResult<Option<Zeroizing<Vec<u8>>>> {
    match path {
        Some(p) if !p.trim().is_empty() => {
            let bytes = fs::read(Path::new(p)).map_err(|e| {
                VaultError::Storage(format!("Failed to read key file at {}: {}", p, e))
            })?;
            Ok(Some(Zeroizing::new(bytes)))
        }
        _ => Ok(None),
    }
}

fn require_unlocked(state: &AppState) -> Result<(), String> {
    let mut session = state.session.lock();
    if !session.is_unlocked() {
        return Err(VaultError::SessionLocked.to_string());
    }
    Ok(())
}

fn parent_hwnd_for_app(app: &AppHandle) -> Option<isize> {
    #[cfg(windows)]
    {
        app.get_webview_window("main")
            .and_then(|win| win.hwnd().ok())
            .map(|h| h.0 as isize)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        None
    }
}

fn reload_from_disk_inner(
    storage: &StorageEngine,
    session: &mut vault_session::SessionManager,
    last_nonce: &mut Option<[u8; 24]>,
    force_decrypt: bool,
) -> VaultResult<(vault_core::format::EnvelopeHeader, VaultHeader)> {
    let (env, header, ciphertext) = storage.load()?;
    if force_decrypt || *last_nonce != Some(header.payload_nonce) {
        let aad = header.payload_aad(&env.vault_id, env.format_version)?;
        let plaintext = Zeroizing::new(vault_crypto::decrypt_payload(
            session.dek()?,
            &header.payload_nonce,
            &ciphertext,
            &aad,
        )?);
        let latest = Vault::from_payload_bytes(&plaintext)?;
        if latest.id != session.vault()?.id || latest.id != env.vault_id {
            return Err(VaultError::Storage(
                "Vault changed. Lock and reopen it before editing.".into(),
            ));
        }
        *session.vault_mut()? = latest;
        *last_nonce = Some(header.payload_nonce);
    }
    Ok((env, header))
}

fn sync_session_if_disk_changed(
    storage: &StorageEngine,
    session: &mut vault_session::SessionManager,
    last_nonce: &mut Option<[u8; 24]>,
) -> VaultResult<()> {
    if !session.is_unlocked() {
        *last_nonce = None;
        return Err(VaultError::SessionLocked);
    }
    let _ = reload_from_disk_inner(storage, session, last_nonce, false)?;
    Ok(())
}

fn reload_for_edit(
    storage: &StorageEngine,
    session: &mut vault_session::SessionManager,
) -> VaultResult<(vault_core::format::EnvelopeHeader, VaultHeader)> {
    let mut unused_nonce = None;
    reload_from_disk_inner(storage, session, &mut unused_nonce, true)
}

fn with_synced_vault<F, R>(state: &AppState, op: F) -> Result<R, String>
where
    F: FnOnce(&Vault) -> Result<R, String>,
{
    let storage = state.storage.lock();
    let mut session = state.session.lock();
    let mut last_nonce = state.last_payload_nonce.lock();
    sync_session_if_disk_changed(&storage, &mut session, &mut last_nonce)
        .map_err(|e| e.to_string())?;
    let vault = session.vault().map_err(|e| e.to_string())?;
    op(vault)
}

fn commit_active_vault(
    storage: &StorageEngine,
    vault_id: &VaultId,
    header: &mut VaultHeader,
    dek: &DataEncryptionKey,
    vault: &Vault,
    now: u64,
) -> VaultResult<()> {
    let p_ciphertext = Lifecycle::seal_payload_v2(header, vault_id, dek, vault, now)?;
    storage.commit_atomic(vault_id, header, &p_ciphertext)?;
    Ok(())
}

fn map_hello_availability(avail: HelloAvailability) -> (bool, Option<String>, Option<String>) {
    match avail {
        HelloAvailability::Available { provider_name } => (true, Some(provider_name), None),
        HelloAvailability::Unavailable { reason } => (false, None, Some(reason)),
        HelloAvailability::Unsupported => (
            false,
            None,
            Some("Windows Hello is only available on Windows".into()),
        ),
    }
}

#[derive(Serialize, Deserialize)]
pub struct VaultStatusDto {
    pub exists: bool,
    pub vault_path: String,
    pub is_unlocked: bool,
    pub format_version: Option<u16>,
    pub schema_version: Option<u32>,
    pub generation: Option<u64>,
    pub created_at: Option<u64>,
    pub updated_at: Option<u64>,
    pub project_count: usize,
    pub auto_lock_seconds: u64,
    pub windows_hello_enabled: bool,
    pub windows_hello_available: bool,
    pub windows_hello_provider: Option<String>,
    pub windows_hello_reason: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct WindowsHelloStatusDto {
    pub available: bool,
    pub enabled: bool,
    pub enrolled_at: Option<u64>,
    pub provider_name: Option<String>,
    pub unavailable_reason: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct SetupResultDto {
    pub vault_id: String,
    pub recovery_code: String,
}

#[derive(Serialize, Deserialize)]
pub struct ProjectDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    pub environments: Vec<String>,
    pub env_counts: BTreeMap<String, usize>,
    pub secret_count: usize,
}

#[derive(Serialize, Deserialize)]
pub struct SecretSummaryDto {
    pub id: String,
    pub key: String,
    pub is_secret: bool,
    pub category: Option<String>,
    pub updated_at: u64,
    pub masked_value: String,
    pub raw_length: usize,
}

#[derive(Serialize, Deserialize)]
pub struct IntegrityReportDto {
    pub valid_magic: bool,
    pub valid_envelope: bool,
    pub valid_header_cbor: bool,
    pub valid_header_hash: Option<bool>,
    pub valid_payload_auth: Option<bool>,
    pub error_message: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct EnvironmentTierDto {
    pub name: String,
    pub label: String,
    pub count: usize,
}

#[derive(Serialize, Deserialize)]
pub struct VaultGrowthPointDto {
    pub timestamp: u64,
    pub actual: usize,
    pub target: usize,
}

#[derive(Serialize, Deserialize)]
pub struct DashboardMetricsDto {
    pub latency_series: Vec<LatencySnapshot>,
    pub total_variables: usize,
    pub total_secrets: usize,
    pub total_configs: usize,
    pub project_count: usize,
    pub vault_generation: u64,
    pub vault_size_bytes: u64,
    pub environment_tiers: Vec<EnvironmentTierDto>,
    pub growth_series: Vec<VaultGrowthPointDto>,
}

#[tauri::command]
pub fn get_vault_status(state: State<'_, AppState>) -> Result<VaultStatusDto, String> {
    let storage = state.storage.lock();
    let mut session = state.session.lock();
    let exists = storage.exists();
    let is_unlocked = session.is_unlocked();
    let vault_path = state.vault_path.to_string_lossy().to_string();
    let (wh_available, wh_provider, wh_reason) =
        map_hello_availability(state.hello_provider.check_availability());

    if !exists {
        return Ok(VaultStatusDto {
            exists: false,
            vault_path,
            is_unlocked: false,
            format_version: None,
            schema_version: None,
            generation: None,
            created_at: None,
            updated_at: None,
            project_count: 0,
            auto_lock_seconds: 900,
            windows_hello_enabled: false,
            windows_hello_available: wh_available,
            windows_hello_provider: wh_provider,
            windows_hello_reason: wh_reason,
        });
    }

    let load_res = storage.load();
    match load_res {
        Ok((env, header, _)) => {
            if is_unlocked {
                let mut last_nonce = state.last_payload_nonce.lock();
                let _ = sync_session_if_disk_changed(&storage, &mut session, &mut last_nonce);
            } else {
                *state.last_payload_nonce.lock() = None;
            }
            let remaining = if is_unlocked {
                session.remaining_idle_secs()
            } else {
                900
            };
            let project_count = if is_unlocked {
                session.vault().map(|v| v.projects.len()).unwrap_or(0)
            } else {
                0
            };

            Ok(VaultStatusDto {
                exists: true,
                vault_path,
                is_unlocked,
                format_version: Some(env.format_version),
                schema_version: Some(header.schema_version),
                generation: Some(header.generation),
                created_at: Some(header.created_at),
                updated_at: Some(header.updated_at),
                project_count,
                auto_lock_seconds: remaining,
                windows_hello_enabled: header.windows_hello_slot.is_some(),
                windows_hello_available: wh_available,
                windows_hello_provider: wh_provider,
                windows_hello_reason: wh_reason,
            })
        }
        Err(e) => Err(format!("Corrupt or unreadable vault: {}", e)),
    }
}

#[tauri::command]
pub async fn get_windows_hello_status(
    state: State<'_, AppState>,
) -> Result<WindowsHelloStatusDto, String> {
    let provider = Arc::clone(&state.hello_provider);
    let availability = tauri::async_runtime::spawn_blocking(move || provider.check_availability())
        .await
        .map_err(|e| format!("Failed to query Windows Hello status: {}", e))?;
    let (available, provider_name, unavailable_reason) = map_hello_availability(availability);

    let storage = state.storage.lock();
    let (enabled, enrolled_at) = if storage.exists() {
        match storage.load() {
            Ok((_, header, _)) => match &header.windows_hello_slot {
                Some(slot) => (true, Some(slot.enrolled_at)),
                None => (false, None),
            },
            Err(_) => (false, None),
        }
    } else {
        (false, None)
    };

    Ok(WindowsHelloStatusDto {
        available,
        enabled,
        enrolled_at,
        provider_name,
        unavailable_reason,
    })
}

#[tauri::command]
pub fn setup_vault(
    state: State<'_, AppState>,
    mut password: String,
    key_file_path: Option<String>,
) -> Result<SetupResultDto, String> {
    timed(&state, || {
        let res = (|| {
            vault_core::validate_master_password_strength(&password).map_err(|e| e.to_string())?;

            let storage = state.storage.lock();
            let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
            if storage.exists() {
                return Err("A vault already exists at the configured path".into());
            }

            let kf_bytes = read_key_file(key_file_path.as_deref()).map_err(|e| e.to_string())?;
            let now = now_epoch_secs();

            let (vid, header, dek, rec_secret, ciphertext) = Lifecycle::initialize_vault(
                &password,
                kf_bytes.as_deref().map(|v| v.as_slice()),
                now,
            )
            .map_err(|e| e.to_string())?;

            let mut session = state.session.lock();
            session
                .unlock(vid, dek, Vault::new(vid))
                .map_err(|e| e.to_string())?;
            if let Err(error) = storage.commit_atomic(&vid, &header, &ciphertext) {
                session.lock();
                return Err(error.to_string());
            }
            *state.last_payload_nonce.lock() = Some(header.payload_nonce);

            Ok(SetupResultDto {
                vault_id: vid.to_string(),
                recovery_code: rec_secret.to_formatted_code(),
            })
        })();
        password.zeroize();
        res
    })
}

#[tauri::command]
pub fn unlock_vault(
    state: State<'_, AppState>,
    mut password: Option<String>,
    key_file_path: Option<String>,
    mut recovery_code: Option<String>,
) -> Result<(), String> {
    timed(&state, || {
        if let Err(err) = state.unlock_backoff.lock().check() {
            return Err(err.to_string());
        }
        let mut attempted_auth = false;
        let res = (|| {
            let storage = state.storage.lock();
            if !storage.exists() {
                return Err("No vault found to unlock. Please initialize one first.".into());
            }

            let (env, header, payload_ciphertext) = storage.load().map_err(|e| e.to_string())?;
            let mut session = state.session.lock();

            if let Some(ref rec) = recovery_code {
                if !rec.trim().is_empty() {
                    attempted_auth = true;
                    let (dek, vault) = Lifecycle::unlock_with_recovery(
                        &header,
                        &env.vault_id,
                        env.format_version,
                        rec.trim(),
                        &payload_ciphertext,
                    )
                    .map_err(|e| format!("Recovery unlock failed: {}", e))?;

                    session
                        .unlock(env.vault_id, dek, vault)
                        .map_err(|e| e.to_string())?;
                    *state.last_payload_nonce.lock() = Some(header.payload_nonce);
                    return Ok(());
                }
            }

            let pwd = password
                .as_deref()
                .ok_or_else(|| "Master password is required".to_string())?;
            let kf_bytes = read_key_file(key_file_path.as_deref()).map_err(|e| e.to_string())?;

            attempted_auth = true;
            let (dek, vault) = Lifecycle::unlock_with_password(
                &header,
                &env.vault_id,
                env.format_version,
                pwd,
                kf_bytes.as_deref().map(|v| v.as_slice()),
                &payload_ciphertext,
            )
            .map_err(|_| "Invalid password or credentials".to_string())?;

            session
                .unlock(env.vault_id, dek, vault)
                .map_err(|e| e.to_string())?;
            *state.last_payload_nonce.lock() = Some(header.payload_nonce);
            Ok(())
        })();

        if let Some(ref mut p) = password {
            p.zeroize();
        }
        if let Some(ref mut r) = recovery_code {
            r.zeroize();
        }
        match res {
            Ok(()) => {
                state.unlock_backoff.lock().record_success();
                Ok(())
            }
            Err(err) => {
                if attempted_auth {
                    if let Some(wait) = state.unlock_backoff.lock().record_failure() {
                        return Err(format!(
                            "{} (Cooldown {}s before retry.)",
                            err,
                            wait.as_secs()
                        ));
                    }
                }
                Err(err)
            }
        }
    })
}

#[tauri::command]
pub async fn unlock_with_windows_hello(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let started = Instant::now();
    if let Err(err) = state.unlock_backoff.lock().check() {
        state.record_latency(started);
        return Err(err.to_string());
    }
    let mut attempted_auth = false;
    let res = (async {
        let (env, header, payload_ciphertext) = {
            let storage = state.storage.lock();
            if !storage.exists() {
                return Err("No vault found to unlock. Please initialize one first.".into());
            }
            storage.load().map_err(|e| e.to_string())?
        };

        if header.windows_hello_slot.is_none() {
            return Err("Windows Hello unlock is not enabled for this vault.".into());
        }

        let parent_hwnd = parent_hwnd_for_app(&app);
        let provider = Arc::clone(&state.hello_provider);
        let vault_id = env.vault_id;
        let format_version = env.format_version;
        let loaded_nonce = header.payload_nonce;

        attempted_auth = true;
        let (dek, vault) = tauri::async_runtime::spawn_blocking(move || {
            Lifecycle::unlock_with_windows_hello(
                &header,
                &vault_id,
                format_version,
                provider.as_ref(),
                parent_hwnd,
                &payload_ciphertext,
            )
        })
        .await
        .map_err(|e| format!("Windows Hello worker failed: {}", e))?
        .map_err(|e| e.to_string())?;

        let mut session = state.session.lock();
        session
            .unlock(vault_id, dek, vault)
            .map_err(|e| e.to_string())?;
        *state.last_payload_nonce.lock() = Some(loaded_nonce);
        Ok(())
    })
    .await;

    state.record_latency(started);
    match res {
        Ok(()) => {
            state.unlock_backoff.lock().record_success();
            Ok(())
        }
        Err(err) => {
            if attempted_auth {
                if let Some(wait) = state.unlock_backoff.lock().record_failure() {
                    return Err(format!(
                        "{} (Cooldown {}s before retry.)",
                        err,
                        wait.as_secs()
                    ));
                }
            }
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn enable_windows_hello(
    app: AppHandle,
    state: State<'_, AppState>,
    mut master_password: String,
    key_file_path: Option<String>,
) -> Result<(), String> {
    require_unlocked(&state)?;

    let verified = (|| -> Result<(VaultId, VaultHeader, DataEncryptionKey, Vault), String> {
        let storage = state.storage.lock();
        let (env, header, payload_ciphertext) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

        let kf_bytes = read_key_file(key_file_path.as_deref()).map_err(|e| e.to_string())?;
        let (verified_dek, _) = Lifecycle::unlock_with_password(
            &header,
            &env.vault_id,
            env.format_version,
            &master_password,
            kf_bytes.as_deref().map(|v| v.as_slice()),
            &payload_ciphertext,
        )
        .map_err(|_| "Master password verification failed".to_string())?;

        let session_dek = session.dek().map_err(|e| e.to_string())?;
        if verified_dek.as_bytes() != session_dek.as_bytes() {
            return Err("Session key mismatch; please lock and re-unlock vault".into());
        }

        let vault = session.vault().map_err(|e| e.to_string())?.clone();
        Ok((env.vault_id, header, verified_dek, vault))
    })();
    master_password.zeroize();

    let (vault_id, mut working_header, dek, vault) = verified?;
    let initial_generation = working_header.generation;
    let parent_hwnd = parent_hwnd_for_app(&app);
    let provider = Arc::clone(&state.hello_provider);
    let provider_cleanup = Arc::clone(&state.hello_provider);

    let now = now_epoch_secs();
    let (previous_cred, new_wh_slot) = tauri::async_runtime::spawn_blocking(move || {
        let (prev_cred, _ciphertext) = Lifecycle::enroll_windows_hello(
            &mut working_header,
            &vault_id,
            &dek,
            &vault,
            provider.as_ref(),
            parent_hwnd,
            now,
        )?;
        Ok::<_, VaultError>((prev_cred, working_header.windows_hello_slot))
    })
    .await
    .map_err(|e| format!("Windows Hello enrollment worker failed: {}", e))?
    .map_err(|e| e.to_string())?;

    let enrolled_slot = new_wh_slot.ok_or_else(|| "Enrollment produced empty slot".to_string())?;
    let new_cred_name = enrolled_slot.credential_name(&vault_id);

    let commit_res = (|| -> Result<(), String> {
        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();
        let (env, mut latest_header) =
            reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;
        if !session.is_unlocked() {
            return Err("Session locked before Windows Hello enrollment could finish".into());
        }
        if env.vault_id != vault_id || latest_header.generation != initial_generation {
            return Err("Vault changed concurrently during enrollment; please try again".into());
        }

        latest_header.windows_hello_slot = Some(enrolled_slot);
        let active_dek = session.dek().map_err(|e| e.to_string())?.clone();
        let active_vault = session.vault().map_err(|e| e.to_string())?.clone();

        commit_active_vault(
            &storage,
            &env.vault_id,
            &mut latest_header,
            &active_dek,
            &active_vault,
            now_epoch_secs(),
        )
        .map_err(|e| e.to_string())
    })();

    if commit_res.is_err() {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = provider_cleanup.delete_key(&new_cred_name);
        })
        .await;
        return commit_res;
    }

    if let Some(old_name) = previous_cred {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = provider_cleanup.delete_key(&old_name);
        })
        .await;
    }

    Ok(())
}

#[tauri::command]
pub async fn disable_windows_hello(state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;

    let old_cred = {
        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();
        let (env, mut header) =
            reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

        let dek = session.dek().map_err(|e| e.to_string())?.clone();
        let vault = session.vault().map_err(|e| e.to_string())?.clone();
        let now = now_epoch_secs();

        let (removed_cred, p_ciphertext) =
            Lifecycle::disable_windows_hello(&mut header, &env.vault_id, &dek, &vault, now)
                .map_err(|e| e.to_string())?;

        storage
            .commit_atomic(&env.vault_id, &header, &p_ciphertext)
            .map_err(|e| e.to_string())?;

        removed_cred
    };

    if let Some(cred_name) = old_cred {
        let provider = Arc::clone(&state.hello_provider);
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = provider.delete_key(&cred_name);
        })
        .await;
    }

    Ok(())
}

#[tauri::command]
pub fn lock_vault(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut session = state.session.lock();
        session.lock();
        *state.last_payload_nonce.lock() = None;
    }
    let _ = app.emit("vault://locked", "manual");
    Ok(())
}

#[tauri::command]
pub fn get_projects(state: State<'_, AppState>) -> Result<Vec<ProjectDto>, String> {
    timed(&state, || {
        with_synced_vault(&state, |vault| {
            let mut projects: Vec<ProjectDto> = vault
                .projects
                .values()
                .map(|p| {
                    let mut env_names: Vec<String> = p.environments.keys().cloned().collect();
                    env_names.sort();
                    let mut env_counts = BTreeMap::new();
                    for name in &env_names {
                        let count = p.environments.get(name).map(|v| v.len()).unwrap_or(0);
                        env_counts.insert(name.clone(), count);
                    }
                    let total_secrets: usize = p.environments.values().map(|v| v.len()).sum();

                    ProjectDto {
                        id: p.id.to_string(),
                        name: p.name.clone(),
                        description: p.description.clone(),
                        created_at: p.created_at,
                        updated_at: p.updated_at,
                        environments: env_names,
                        env_counts,
                        secret_count: total_secrets,
                    }
                })
                .collect();

            projects.sort_by_key(|a| a.name.to_lowercase());
            Ok(projects)
        })
    })
}

#[tauri::command]
pub fn create_project(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> Result<(), String> {
    timed(&state, || {
        require_unlocked(&state)?;

        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();
        let (env, mut header) =
            reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

        let now = now_epoch_secs();
        let project = Project::new(&name, description, now).map_err(|e| e.to_string())?;

        {
            let vault = session.vault_mut().map_err(|e| e.to_string())?;
            vault.add_project(project).map_err(|e| e.to_string())?;
        }

        let dek = session.dek().map_err(|e| e.to_string())?.clone();
        let vault = session.vault().map_err(|e| e.to_string())?.clone();

        commit_active_vault(&storage, &env.vault_id, &mut header, &dek, &vault, now)
            .map_err(|e| e.to_string())?;

        Ok(())
    })
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, project_name: String) -> Result<(), String> {
    timed(&state, || {
        require_unlocked(&state)?;

        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();
        let (env, mut header) =
            reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

        let now = now_epoch_secs();
        {
            let vault = session.vault_mut().map_err(|e| e.to_string())?;
            let proj_id = vault
                .get_project_by_name(&project_name)
                .ok_or_else(|| format!("Project '{}' not found", project_name))?
                .id;
            vault.remove_project(&proj_id);
        }

        let dek = session.dek().map_err(|e| e.to_string())?.clone();
        let vault = session.vault().map_err(|e| e.to_string())?.clone();

        commit_active_vault(&storage, &env.vault_id, &mut header, &dek, &vault, now)
            .map_err(|e| e.to_string())?;

        Ok(())
    })
}

#[tauri::command]
pub fn get_secrets(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
) -> Result<Vec<SecretSummaryDto>, String> {
    timed(&state, || {
        with_synced_vault(&state, |vault| {
            let project = vault
                .get_project_by_name(&project_name)
                .ok_or_else(|| format!("Project '{}' not found", project_name))?;

            let vars = project.get_environment_variables(&env_name).unwrap_or(&[]);

            let summaries: Vec<SecretSummaryDto> = vars
                .iter()
                .map(|v| {
                    let raw_len = v.value.expose_secret().len();
                    let masked = if v.is_secret {
                        "••••••••••••".to_string()
                    } else {
                        v.value.expose_secret().to_string()
                    };

                    SecretSummaryDto {
                        id: v.id.to_string(),
                        key: v.key.clone(),
                        is_secret: v.is_secret,
                        category: v.category.clone(),
                        updated_at: v.updated_at,
                        masked_value: masked,
                        raw_length: raw_len,
                    }
                })
                .collect();

            Ok(summaries)
        })
    })
}

#[tauri::command]
pub fn reveal_secret(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    key: String,
) -> Result<String, String> {
    timed(&state, || {
        with_synced_vault(&state, |vault| {
            let project = vault
                .get_project_by_name(&project_name)
                .ok_or_else(|| format!("Project '{}' not found", project_name))?;

            let vars = project.get_environment_variables(&env_name).unwrap_or(&[]);

            let v = vars
                .iter()
                .find(|item| item.key == key)
                .ok_or_else(|| format!("Secret key '{}' not found", key))?;

            Ok(v.value.expose_secret().to_string())
        })
    })
}

#[tauri::command]
pub fn set_secret(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    key: String,
    mut value: String,
    is_secret: bool,
    category: Option<String>,
) -> Result<(), String> {
    timed(&state, || {
        let res = (|| {
            require_unlocked(&state)?;

            let storage = state.storage.lock();
            let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
            let mut session = state.session.lock();
            let (env, mut header) =
                reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

            let secret_val = SecretString::from(std::mem::take(&mut value));
            let now = now_epoch_secs();
            {
                let vault = session.vault_mut().map_err(|e| e.to_string())?;
                if vault.get_project_by_name(&project_name).is_none() {
                    let new_proj =
                        Project::new(&project_name, None, now).map_err(|e| e.to_string())?;
                    vault.add_project(new_proj).map_err(|e| e.to_string())?;
                }

                let proj = vault.get_project_by_name_mut(&project_name).unwrap();
                proj.set_variable(&env_name, &key, secret_val, is_secret, category, now)
                    .map_err(|e| e.to_string())?;
            }

            let dek = session.dek().map_err(|e| e.to_string())?.clone();
            let vault = session.vault().map_err(|e| e.to_string())?.clone();

            commit_active_vault(&storage, &env.vault_id, &mut header, &dek, &vault, now)
                .map_err(|e| e.to_string())?;

            Ok(())
        })();
        value.zeroize();
        res
    })
}

#[tauri::command]
pub fn delete_secret(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    key: String,
) -> Result<(), String> {
    timed(&state, || {
        require_unlocked(&state)?;

        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();
        let (env, mut header) =
            reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

        let now = now_epoch_secs();
        {
            let vault = session.vault_mut().map_err(|e| e.to_string())?;
            let proj = vault
                .get_project_by_name_mut(&project_name)
                .ok_or_else(|| format!("Project '{}' not found", project_name))?;

            proj.remove_variable(&env_name, &key, now)
                .map_err(|e| e.to_string())?;
        }

        let dek = session.dek().map_err(|e| e.to_string())?.clone();
        let vault = session.vault().map_err(|e| e.to_string())?.clone();

        commit_active_vault(&storage, &env.vault_id, &mut header, &dek, &vault, now)
            .map_err(|e| e.to_string())?;

        Ok(())
    })
}

#[tauri::command]
pub fn import_env(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    mut content: String,
    overwrite: bool,
) -> Result<usize, String> {
    timed(&state, || {
        let res = (|| {
            require_unlocked(&state)?;

            let storage = state.storage.lock();
            let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
            let mut session = state.session.lock();
            let (env, mut header) =
                reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

            let parsed_vars = EnvParser::parse(&content).map_err(|e| e.to_string())?;
            let count = parsed_vars.len();
            let now = now_epoch_secs();

            {
                let vault = session.vault_mut().map_err(|e| e.to_string())?;
                if vault.get_project_by_name(&project_name).is_none() {
                    let new_proj =
                        Project::new(&project_name, None, now).map_err(|e| e.to_string())?;
                    vault.add_project(new_proj).map_err(|e| e.to_string())?;
                }

                let proj = vault.get_project_by_name_mut(&project_name).unwrap();
                for (k, v) in parsed_vars {
                    let existing = proj
                        .get_environment_variables(&env_name)
                        .and_then(|list| list.iter().find(|item| item.key == k));

                    if existing.is_none() || overwrite {
                        proj.set_variable(&env_name, &k, v, true, None, now)
                            .map_err(|e| e.to_string())?;
                    }
                }
            }

            let dek = session.dek().map_err(|e| e.to_string())?.clone();
            let vault = session.vault().map_err(|e| e.to_string())?.clone();

            commit_active_vault(&storage, &env.vault_id, &mut header, &dek, &vault, now)
                .map_err(|e| e.to_string())?;

            Ok(count)
        })();
        content.zeroize();
        res
    })
}

#[tauri::command]
pub fn export_env(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
) -> Result<String, String> {
    timed(&state, || {
        with_synced_vault(&state, |vault| {
            let project = vault
                .get_project_by_name(&project_name)
                .ok_or_else(|| format!("Project '{}' not found", project_name))?;

            let vars = project.get_environment_variables(&env_name).unwrap_or(&[]);

            let list: Vec<(String, SecretString)> = vars
                .iter()
                .map(|v| (v.key.clone(), v.value.clone()))
                .collect();

            let serialized = EnvParser::serialize(&list);
            Ok(serialized)
        })
    })
}

#[tauri::command]
pub fn change_master_password(
    state: State<'_, AppState>,
    mut old_password: String,
    mut new_password: String,
    old_key_file_path: Option<String>,
    new_key_file_path: Option<String>,
) -> Result<(), String> {
    let res = (|| {
        require_unlocked(&state)?;
        vault_core::validate_master_password_strength(&new_password).map_err(|e| e.to_string())?;

        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let (env, mut header, payload_ciphertext) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

        let old_kf = read_key_file(old_key_file_path.as_deref()).map_err(|e| e.to_string())?;
        let new_kf = match new_key_file_path.as_deref() {
            Some(p) if !p.trim().is_empty() => read_key_file(Some(p)).map_err(|e| e.to_string())?,
            _ => old_kf.clone(),
        };

        let (current_dek, current_vault) = Lifecycle::unlock_with_password(
            &header,
            &env.vault_id,
            env.format_version,
            &old_password,
            old_kf.as_deref().map(|v| v.as_slice()),
            &payload_ciphertext,
        )
        .map_err(|_| "Current master password verification failed".to_string())?;

        let now = now_epoch_secs();
        let new_ciphertext = Lifecycle::change_master_password(
            &mut header,
            &env.vault_id,
            &current_dek,
            &current_vault,
            &new_password,
            new_kf.as_deref().map(|v| v.as_slice()),
            now,
        )
        .map_err(|e| e.to_string())?;

        storage
            .commit_atomic(&env.vault_id, &header, &new_ciphertext)
            .map_err(|e| e.to_string())?;

        session.touch().map_err(|e| e.to_string())?;
        Ok(())
    })();

    old_password.zeroize();
    new_password.zeroize();
    res
}

#[tauri::command]
pub fn rotate_recovery_code(state: State<'_, AppState>) -> Result<String, String> {
    require_unlocked(&state)?;

    let storage = state.storage.lock();
    let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
    let mut session = state.session.lock();
    let (env, mut header) = reload_for_edit(&storage, &mut session).map_err(|e| e.to_string())?;

    let dek = session.dek().map_err(|e| e.to_string())?.clone();
    let vault = session.vault().map_err(|e| e.to_string())?.clone();
    let now = now_epoch_secs();

    let (new_secret, new_ciphertext) =
        Lifecycle::rotate_recovery_code(&mut header, &env.vault_id, &dek, &vault, now)
            .map_err(|e| e.to_string())?;

    storage
        .commit_atomic(&env.vault_id, &header, &new_ciphertext)
        .map_err(|e| e.to_string())?;

    Ok(new_secret.to_formatted_code())
}

#[tauri::command]
pub fn create_backup(
    state: State<'_, AppState>,
    backup_path: Option<String>,
) -> Result<String, String> {
    let storage = state.storage.lock();
    let dest = match backup_path {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            let parent = storage
                .vault_path()
                .parent()
                .unwrap_or_else(|| Path::new("."));
            let now = now_epoch_secs();
            parent.join(format!("vault.devvault.{}.bak", now))
        }
    };
    storage.create_backup(&dest).map_err(|e| e.to_string())?;

    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn reset_vault(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut session = state.session.lock();
        session.lock();
    }

    let wh_cred_to_delete = {
        let storage = state.storage.lock();
        let _writer = storage.lock_writer().map_err(|e| e.to_string())?;
        let cred = if storage.exists() {
            match storage.load() {
                Ok((env, header, _)) => header
                    .windows_hello_slot
                    .as_ref()
                    .map(|s| s.credential_name(&env.vault_id)),
                Err(_) => None,
            }
        } else {
            None
        };

        if storage.exists() {
            let vault_path = storage.vault_path();
            let parent = vault_path.parent().unwrap_or_else(|| Path::new("."));
            let backup_path = parent.join(format!(
                "vault.devvault.{}.reset.bak",
                vault_common::VaultId::new_v4()
            ));
            storage
                .backup_and_remove(&backup_path)
                .map_err(|e| format!("Could not complete vault reset: {}", e))?;
        }
        cred
    };

    if let Some(cred_name) = wh_cred_to_delete {
        let provider = Arc::clone(&state.hello_provider);
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = provider.delete_key(&cred_name);
        })
        .await;
    }

    let _ = app.emit("vault://locked", "reset");
    Ok(())
}

#[tauri::command]
pub fn verify_integrity(state: State<'_, AppState>) -> Result<IntegrityReportDto, String> {
    let storage = state.storage.lock();
    if !storage.exists() {
        return Ok(IntegrityReportDto {
            valid_magic: false,
            valid_envelope: false,
            valid_header_cbor: false,
            valid_header_hash: None,
            valid_payload_auth: None,
            error_message: Some("Vault file does not exist".into()),
        });
    }

    match storage.load() {
        Ok((env, header, payload)) => {
            let mut session = state.session.lock();
            let mut valid_payload = None;

            if session.is_unlocked() {
                if let Ok(dek) = session.dek() {
                    if let Ok(p_aad) = header.payload_aad(&env.vault_id, env.format_version) {
                        valid_payload = Some(
                            vault_crypto::decrypt_payload(
                                dek,
                                &header.payload_nonce,
                                &payload,
                                &p_aad,
                            )
                            .is_ok(),
                        );
                    } else {
                        valid_payload = Some(false);
                    }
                }
            }

            Ok(IntegrityReportDto {
                valid_magic: true,
                valid_envelope: true,
                valid_header_cbor: true,
                valid_header_hash: if env.format_version >= 2 {
                    valid_payload
                } else {
                    None
                },
                valid_payload_auth: valid_payload,
                error_message: None,
            })
        }
        Err(e) => Ok(IntegrityReportDto {
            valid_magic: false,
            valid_envelope: false,
            valid_header_cbor: false,
            valid_header_hash: None,
            valid_payload_auth: None,
            error_message: Some(e.to_string()),
        }),
    }
}

#[tauri::command]
pub fn get_dashboard_metrics(state: State<'_, AppState>) -> Result<DashboardMetricsDto, String> {
    let storage = state.storage.lock();
    let vault_size_bytes = fs::metadata(storage.vault_path())
        .map(|m| m.len())
        .unwrap_or(0);
    let (header_created_at, vault_generation) = match storage.load() {
        Ok((_, header, _)) => (header.created_at, header.generation),
        Err(_) => (now_epoch_secs(), 0),
    };

    let mut session = state.session.lock();
    let mut last_nonce = state.last_payload_nonce.lock();
    sync_session_if_disk_changed(&storage, &mut session, &mut last_nonce)
        .map_err(|e| e.to_string())?;
    let vault = session.vault().map_err(|e| e.to_string())?;

    let project_count = vault.projects.len();
    let mut prod_count = 0usize;
    let mut staging_count = 0usize;
    let mut dev_count = 0usize;
    let mut custom_count = 0usize;
    let mut total_secrets = 0usize;
    let mut total_configs = 0usize;
    let mut var_events: Vec<(u64, bool)> = Vec::new();

    for project in vault.projects.values() {
        for (env_name, vars) in &project.environments {
            match env_name.as_str() {
                "production" => prod_count += vars.len(),
                "staging" => staging_count += vars.len(),
                "development" => dev_count += vars.len(),
                _ => custom_count += vars.len(),
            }
            for v in vars {
                if v.is_secret {
                    total_secrets += 1;
                } else {
                    total_configs += 1;
                }
                var_events.push((v.updated_at, v.is_secret));
            }
        }
    }

    let total_variables = total_secrets + total_configs;
    let environment_tiers = vec![
        EnvironmentTierDto {
            name: "production".into(),
            label: "Production".into(),
            count: prod_count,
        },
        EnvironmentTierDto {
            name: "staging".into(),
            label: "Staging".into(),
            count: staging_count,
        },
        EnvironmentTierDto {
            name: "development".into(),
            label: "Development".into(),
            count: dev_count,
        },
        EnvironmentTierDto {
            name: "custom".into(),
            label: "Custom Envs".into(),
            count: custom_count,
        },
    ];

    var_events.sort_by_key(|(ts, _)| *ts);
    let now = now_epoch_secs();
    let mut timestamps = BTreeSet::new();
    if header_created_at > 0 {
        timestamps.insert(header_created_at);
    }
    for (ts, _) in &var_events {
        timestamps.insert(*ts);
    }
    if timestamps.is_empty() || *timestamps.iter().next_back().unwrap_or(&0) < now {
        timestamps.insert(now);
    }

    let mut growth_series = Vec::new();
    let mut idx = 0usize;
    let mut cum_secrets = 0usize;
    let mut cum_total = 0usize;
    for ts in timestamps {
        while idx < var_events.len() && var_events[idx].0 <= ts {
            cum_total += 1;
            if var_events[idx].1 {
                cum_secrets += 1;
            }
            idx += 1;
        }
        growth_series.push(VaultGrowthPointDto {
            timestamp: ts,
            actual: cum_secrets,
            target: cum_total,
        });
    }

    let latency_series = state.latency_history.lock().clone();

    Ok(DashboardMetricsDto {
        latency_series,
        total_variables,
        total_secrets,
        total_configs,
        project_count,
        vault_generation,
        vault_size_bytes,
        environment_tiers,
        growth_series,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_edit_preserves_another_writers_saved_project() {
        let dir = tempfile::tempdir().unwrap();
        let storage = StorageEngine::new(dir.path().join("review.devvault"));
        let other = StorageEngine::new(storage.vault_path());
        let (id, mut header, dek, _, ciphertext) =
            Lifecycle::initialize_vault("disposable-test", None, 1).unwrap();
        storage.commit_atomic(&id, &header, &ciphertext).unwrap();
        let mut session = vault_session::SessionManager::default();
        session.unlock(id, dek.clone(), Vault::new(id)).unwrap();

        {
            let _writer = other.lock_writer().unwrap();
            assert!(storage.lock_writer().is_err());
            let mut current = Vault::new(id);
            current
                .add_project(Project::new("cli", None, 2).unwrap())
                .unwrap();
            commit_active_vault(&other, &id, &mut header, &dek, &current, 2).unwrap();
        }
        {
            let _writer = storage.lock_writer().unwrap();
            let (_, mut header) = reload_for_edit(&storage, &mut session).unwrap();
            let current = session.vault_mut().unwrap();
            current
                .add_project(Project::new("desktop", None, 3).unwrap())
                .unwrap();
            commit_active_vault(&storage, &id, &mut header, &dek, current, 3).unwrap();
        }
        let (env, header, payload) = storage.load().unwrap();
        let (_, reopened) = Lifecycle::unlock_with_password(
            &header,
            &id,
            env.format_version,
            "disposable-test",
            None,
            &payload,
        )
        .unwrap();
        assert!(reopened.get_project_by_name("cli").is_some());
        assert!(reopened.get_project_by_name("desktop").is_some());
    }

    #[test]
    fn desktop_reads_see_external_cli_write_without_reunlock() {
        let dir = tempfile::tempdir().unwrap();
        let storage = StorageEngine::new(dir.path().join("sync.devvault"));
        let cli_storage = StorageEngine::new(storage.vault_path());
        let (id, mut header, dek, _, ciphertext) =
            Lifecycle::initialize_vault("disposable-test", None, 10).unwrap();
        storage.commit_atomic(&id, &header, &ciphertext).unwrap();

        let mut session = vault_session::SessionManager::default();
        session.unlock(id, dek.clone(), Vault::new(id)).unwrap();
        let mut last_nonce = Some(header.payload_nonce);

        {
            let _writer = cli_storage.lock_writer().unwrap();
            let mut cli_vault = Vault::new(id);
            let mut proj = Project::new("from-cli", None, 20).unwrap();
            proj.set_variable(
                "development",
                "CLI_SECRET",
                SecretString::from("val-99"),
                true,
                None,
                20,
            )
            .unwrap();
            cli_vault.add_project(proj).unwrap();
            commit_active_vault(&cli_storage, &id, &mut header, &dek, &cli_vault, 20).unwrap();
        }

        sync_session_if_disk_changed(&storage, &mut session, &mut last_nonce).unwrap();
        let synced = session.vault().unwrap();
        let vars = synced
            .get_project_by_name("from-cli")
            .unwrap()
            .get_environment_variables("development")
            .unwrap();
        assert_eq!(vars[0].key, "CLI_SECRET");
        assert_eq!(vars[0].value.expose_secret(), "val-99");
    }
}
