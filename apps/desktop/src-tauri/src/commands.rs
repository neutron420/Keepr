use crate::state::{AppState, LatencySnapshot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::State;

fn timed<F, R>(state: &State<'_, AppState>, op: F) -> R
where
    F: FnOnce() -> R,
{
    let started = Instant::now();
    let result = op();
    state.record_latency(started);
    result
}
use vault_common::{SecretString, VaultError, VaultId, VaultResult};
use vault_core::env_parser::EnvParser;
use vault_core::format::VaultHeader;
use vault_core::lifecycle::Lifecycle;
use vault_core::models::{Project, Vault};
use vault_crypto::DataEncryptionKey;
use vault_storage::StorageEngine;

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_key_file(path: Option<&str>) -> VaultResult<Option<Vec<u8>>> {
    match path {
        Some(p) if !p.trim().is_empty() => {
            let bytes = fs::read(Path::new(p)).map_err(|e| {
                VaultError::Storage(format!("Failed to read key file at {}: {}", p, e))
            })?;
            Ok(Some(bytes))
        }
        _ => Ok(None),
    }
}

fn commit_active_vault(
    storage: &StorageEngine,
    vault_id: &VaultId,
    header: &mut VaultHeader,
    dek: &DataEncryptionKey,
    vault: &Vault,
    now: u64,
) -> VaultResult<()> {
    let payload_bytes = vault.to_payload_bytes()?;
    let p_nonce = vault_crypto::generate_nonce();
    header.payload_nonce = p_nonce;
    header.payload_len = payload_bytes.len() as u64;
    header.updated_at = now;

    let p_aad =
        vault_crypto::payload_aad(vault_id, 1, header.schema_version, header.generation);
    let p_ciphertext =
        vault_crypto::encrypt_payload_with_nonce(dek, &p_nonce, &payload_bytes, &p_aad)?;

    storage.commit_atomic(vault_id, header, &p_ciphertext)?;
    Ok(())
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
    pub valid_header_hash: bool,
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
        });
    }

    let load_res = storage.load();
    match load_res {
        Ok((env, header, _)) => {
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
                auto_lock_seconds: 900,
            })
        }
        Err(e) => Err(format!("Corrupt or unreadable vault: {}", e)),
    }
}

#[tauri::command]
pub fn setup_vault(
    state: State<'_, AppState>,
    password: String,
    key_file_path: Option<String>,
) -> Result<SetupResultDto, String> {
    timed(&state, || {
        if password.len() < 12 {
            return Err("Master password must be at least 12 characters long for cryptographic security".into());
        }

        let storage = state.storage.lock();
        if storage.exists() {
            return Err("A vault already exists at the configured path".into());
        }

        let kf_bytes = read_key_file(key_file_path.as_deref()).map_err(|e| e.to_string())?;
        let now = now_epoch_secs();

        let (vid, header, dek, rec_secret, ciphertext) =
            Lifecycle::initialize_vault(&password, kf_bytes.as_deref(), now)
                .map_err(|e| e.to_string())?;

        storage
            .commit_atomic(&vid, &header, &ciphertext)
            .map_err(|e| e.to_string())?;

        let _ = vault_platform::secure_file_permissions(storage.vault_path());

        // Unlock session automatically
        let empty_vault = Vault::new(vid);
        let mut session = state.session.lock();
        session.unlock(vid, dek, empty_vault);

        Ok(SetupResultDto {
            vault_id: vid.to_string(),
            recovery_code: rec_secret.to_formatted_code(),
        })
    })
}

#[tauri::command]
pub fn unlock_vault(
    state: State<'_, AppState>,
    password: Option<String>,
    key_file_path: Option<String>,
    recovery_code: Option<String>,
) -> Result<(), String> {
    timed(&state, || {
        let storage = state.storage.lock();
        if !storage.exists() {
            return Err("No vault found to unlock. Please initialize one first.".into());
        }

        let (env, header, payload_ciphertext) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

        if let Some(rec) = recovery_code {
            if !rec.trim().is_empty() {
                let (dek, vault) = Lifecycle::unlock_with_recovery(
                    &header,
                    &env.vault_id,
                    rec.trim(),
                    &payload_ciphertext,
                )
                .map_err(|e| format!("Recovery unlock failed: {}", e))?;

                session.unlock(env.vault_id, dek, vault);
                return Ok(());
            }
        }

        let pwd = password.ok_or_else(|| "Master password is required".to_string())?;
        let kf_bytes = read_key_file(key_file_path.as_deref()).map_err(|e| e.to_string())?;

        let (dek, vault) = Lifecycle::unlock_with_password(
            &header,
            &env.vault_id,
            &pwd,
            kf_bytes.as_deref(),
            &payload_ciphertext,
        )
        .map_err(|e| format!("Invalid password or credentials: {}", e))?;

        session.unlock(env.vault_id, dek, vault);
        Ok(())
    })
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> Result<(), String> {
    let mut session = state.session.lock();
    session.lock();
    Ok(())
}

#[tauri::command]
pub fn get_projects(state: State<'_, AppState>) -> Result<Vec<ProjectDto>, String> {
    timed(&state, || {
        let mut session = state.session.lock();
        let vault = session.vault().map_err(|e| e.to_string())?;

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

        projects.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(projects)
    })
}

#[tauri::command]
pub fn create_project(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> Result<(), String> {
    timed(&state, || {
        let storage = state.storage.lock();
        let (env, mut header, _) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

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
        let storage = state.storage.lock();
        let (env, mut header, _) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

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
        let mut session = state.session.lock();
        let vault = session.vault().map_err(|e| e.to_string())?;

        let project = vault
            .get_project_by_name(&project_name)
            .ok_or_else(|| format!("Project '{}' not found", project_name))?;

        let vars = project
            .get_environment_variables(&env_name)
            .unwrap_or(&[]);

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
}

#[tauri::command]
pub fn reveal_secret(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    key: String,
) -> Result<String, String> {
    timed(&state, || {
        let mut session = state.session.lock();
        let vault = session.vault().map_err(|e| e.to_string())?;

        let project = vault
            .get_project_by_name(&project_name)
            .ok_or_else(|| format!("Project '{}' not found", project_name))?;

        let vars = project
            .get_environment_variables(&env_name)
            .unwrap_or(&[]);

        let v = vars
            .iter()
            .find(|item| item.key == key)
            .ok_or_else(|| format!("Secret key '{}' not found", key))?;

        Ok(v.value.expose_secret().to_string())
    })
}

#[tauri::command]
pub fn set_secret(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    key: String,
    value: String,
    is_secret: bool,
    category: Option<String>,
) -> Result<(), String> {
    timed(&state, || {
        let storage = state.storage.lock();
        let (env, mut header, _) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

        let now = now_epoch_secs();
        {
            let vault = session.vault_mut().map_err(|e| e.to_string())?;
            if vault.get_project_by_name(&project_name).is_none() {
                let new_proj = Project::new(&project_name, None, now).map_err(|e| e.to_string())?;
                vault.add_project(new_proj).map_err(|e| e.to_string())?;
            }

            let proj = vault.get_project_by_name_mut(&project_name).unwrap();
            proj.set_variable(
                &env_name,
                &key,
                SecretString::from(value),
                is_secret,
                category,
                now,
            )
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
pub fn delete_secret(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
    key: String,
) -> Result<(), String> {
    timed(&state, || {
        let storage = state.storage.lock();
        let (env, mut header, _) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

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
    content: String,
    overwrite: bool,
) -> Result<usize, String> {
    timed(&state, || {
        let storage = state.storage.lock();
        let (env, mut header, _) = storage.load().map_err(|e| e.to_string())?;
        let mut session = state.session.lock();

        let parsed_vars = EnvParser::parse(&content).map_err(|e| e.to_string())?;
        let count = parsed_vars.len();
        let now = now_epoch_secs();

        {
            let vault = session.vault_mut().map_err(|e| e.to_string())?;
            if vault.get_project_by_name(&project_name).is_none() {
                let new_proj = Project::new(&project_name, None, now).map_err(|e| e.to_string())?;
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
    })
}

#[tauri::command]
pub fn export_env(
    state: State<'_, AppState>,
    project_name: String,
    env_name: String,
) -> Result<String, String> {
    timed(&state, || {
        let mut session = state.session.lock();
        let vault = session.vault().map_err(|e| e.to_string())?;

        let project = vault
            .get_project_by_name(&project_name)
            .ok_or_else(|| format!("Project '{}' not found", project_name))?;

        let vars = project
            .get_environment_variables(&env_name)
            .unwrap_or(&[]);

        let list: Vec<(String, SecretString)> = vars
            .iter()
            .map(|v| (v.key.clone(), v.value.clone()))
            .collect();

        let serialized = EnvParser::serialize(&list);
        Ok(serialized)
    })
}

#[tauri::command]
pub fn change_master_password(
    state: State<'_, AppState>,
    old_password: String,
    new_password: String,
) -> Result<(), String> {
    if new_password.len() < 12 {
        return Err("New master password must be at least 12 characters long".into());
    }

    let storage = state.storage.lock();
    let (env, mut header, payload_ciphertext) = storage.load().map_err(|e| e.to_string())?;
    let mut session = state.session.lock();

    // Verify old password
    let (current_dek, _) = Lifecycle::unlock_with_password(
        &header,
        &env.vault_id,
        &old_password,
        None,
        &payload_ciphertext,
    )
    .map_err(|_| "Current master password verification failed".to_string())?;

    let now = now_epoch_secs();
    Lifecycle::change_master_password(
        &mut header,
        &env.vault_id,
        &current_dek,
        &new_password,
        None,
        now,
    )
    .map_err(|e| e.to_string())?;

    storage
        .commit_atomic(&env.vault_id, &header, &payload_ciphertext)
        .map_err(|e| e.to_string())?;

    session.touch().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn rotate_recovery_code(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state.storage.lock();
    let (env, mut header, payload_ciphertext) = storage.load().map_err(|e| e.to_string())?;
    let mut session = state.session.lock();

    let dek = session.dek().map_err(|e| e.to_string())?.clone();
    let now = now_epoch_secs();

    let new_secret = Lifecycle::rotate_recovery_code(&mut header, &env.vault_id, &dek, now)
        .map_err(|e| e.to_string())?;

    storage
        .commit_atomic(&env.vault_id, &header, &payload_ciphertext)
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
            let parent = storage.vault_path().parent().unwrap_or_else(|| Path::new("."));
            let now = now_epoch_secs();
            parent.join(format!("vault.devvault.{}.bak", now))
        }
    };
    storage
        .create_backup(&dest)
        .map_err(|e| e.to_string())?;

    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub fn reset_vault(state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut session = state.session.lock();
        session.lock();
    }

    let storage = state.storage.lock();
    if storage.exists() {
        let vault_path = storage.vault_path();
        let parent = vault_path.parent().unwrap_or_else(|| Path::new("."));
        let backup_path = parent.join(format!("vault.devvault.{}.reset.bak", now_epoch_secs()));
        let _ = storage.create_backup(&backup_path);
        fs::remove_file(vault_path)
            .map_err(|e| format!("Failed to remove existing vault file: {}", e))?;
    }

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
            valid_header_hash: false,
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
                    let p_aad = vault_crypto::payload_aad(
                        &env.vault_id,
                        1,
                        header.schema_version,
                        header.generation,
                    );
                    valid_payload = Some(
                        vault_crypto::decrypt_payload(
                            dek,
                            &header.payload_nonce,
                            &payload,
                            &p_aad,
                        )
                        .is_ok(),
                    );
                }
            }

            Ok(IntegrityReportDto {
                valid_magic: true,
                valid_envelope: true,
                valid_header_cbor: true,
                valid_header_hash: true,
                valid_payload_auth: valid_payload,
                error_message: None,
            })
        }
        Err(e) => Ok(IntegrityReportDto {
            valid_magic: false,
            valid_envelope: false,
            valid_header_cbor: false,
            valid_header_hash: false,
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
    drop(storage);

    let mut session = state.session.lock();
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
