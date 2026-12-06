use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use vault_common::{SecretString, VaultError, VaultId, VaultResult};
use vault_core::env_parser::EnvParser;
use vault_core::format::{EnvelopeHeader, VaultHeader};
use vault_core::lifecycle::Lifecycle;
use vault_core::models::{Project, Vault};
use vault_crypto::DataEncryptionKey;
use vault_session::SessionManager;
use vault_storage::StorageEngine;
use zeroize::{Zeroize, Zeroizing};

use crate::error::sanitize_vault_error;
use crate::security::{sanitize_terminal_text, RevealedSecret};

pub const MIN_PASSWORD_LEN: usize = 12;
const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultOverview {
    pub vault_path: PathBuf,
    pub vault_exists: bool,
    pub unlocked: bool,
    pub vault_id: Option<VaultId>,
    pub format_version: Option<u16>,
    pub generation: Option<u64>,
    pub created_at: Option<u64>,
    pub updated_at: Option<u64>,
    pub file_size_bytes: u64,
    pub kdf_memory_kib: Option<u32>,
    pub kdf_iterations: Option<u32>,
    pub kdf_parallelism: Option<u32>,
    pub windows_hello_enrolled: bool,
    pub project_count: usize,
    pub secret_count: usize,
    pub idle_remaining_secs: u64,
    pub idle_timeout_secs: u64,
    pub key_file_configured: bool,
    pub header_valid: bool,
    pub header_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectSummary {
    pub name: String,
    pub description: Option<String>,
    pub environments: Vec<(String, usize)>,
    pub total_secrets: usize,
    pub updated_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretMetadataRow {
    pub id: vault_common::SecretId,
    pub key: String,
    pub is_secret: bool,
    pub category: Option<String>,
    pub updated_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictStrategy {
    Overwrite,
    SkipExisting,
}

impl ConflictStrategy {
    pub fn label(self) -> &'static str {
        match self {
            ConflictStrategy::Overwrite => "Overwrite existing",
            ConflictStrategy::SkipExisting => "Skip existing",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ConflictStrategy::Overwrite => ConflictStrategy::SkipExisting,
            ConflictStrategy::SkipExisting => ConflictStrategy::Overwrite,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportEntry {
    pub key: String,
    pub is_conflict: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvImportPreview {
    pub path: PathBuf,
    pub entries: Vec<ImportEntry>,
    pub new_count: usize,
    pub conflict_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupDetails {
    pub path: PathBuf,
    pub vault_id: VaultId,
    pub format_version: u16,
    pub generation: u64,
    pub updated_at: u64,
    pub file_size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOutcome {
    pub exit_code: i32,
    pub duration_ms: u128,
    pub injected_count: usize,
}

pub struct UnlockSuccess {
    pub vault_id: VaultId,
    pub dek: DataEncryptionKey,
    pub vault: Vault,
    pub header: VaultHeader,
    pub envelope: EnvelopeHeader,
    pub recovery_code: Option<Zeroizing<String>>,
}

impl std::fmt::Debug for UnlockSuccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockSuccess")
            .field("vault_id", &self.vault_id)
            .field("dek", &"[REDACTED]")
            .field(
                "recovery_code",
                &self.recovery_code.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

/// Core local vault application service backed directly by Keepr's workspace crates.
pub struct LocalVaultService {
    engine: StorageEngine,
    session: SessionManager,
    key_file: Option<PathBuf>,
    last_payload_nonce: Option<[u8; 24]>,
    cached_envelope: Option<EnvelopeHeader>,
    cached_header: Option<VaultHeader>,
}

impl LocalVaultService {
    pub fn new(vault_path: PathBuf, key_file: Option<PathBuf>, idle_timeout: Duration) -> Self {
        let engine = StorageEngine::new(&vault_path);
        let _ = engine.cleanup_stale_temp_files();
        Self {
            engine,
            session: SessionManager::new(idle_timeout),
            key_file,
            last_payload_nonce: None,
            cached_envelope: None,
            cached_header: None,
        }
    }

    pub fn vault_path(&self) -> &Path {
        self.engine.vault_path()
    }

    pub fn key_file_path(&self) -> Option<&Path> {
        self.key_file.as_deref()
    }

    pub fn set_key_file(&mut self, path: Option<PathBuf>) {
        self.key_file = path;
    }

    pub fn vault_exists(&self) -> bool {
        self.engine.exists()
    }

    pub fn is_unlocked(&mut self) -> bool {
        self.session.is_unlocked()
    }

    /// Expires session when idle timeout elapsed; returns `true` if a live session just expired.
    pub fn poll_idle_expiry(&mut self) -> bool {
        if self.session.lock_if_expired() {
            self.last_payload_nonce = None;
            return true;
        }
        false
    }

    pub fn idle_timeout_secs(&self) -> u64 {
        self.session.idle_timeout().as_secs()
    }

    pub fn set_idle_timeout_secs(&mut self, secs: u64) {
        self.session
            .set_idle_timeout(Duration::from_secs(secs.max(60)));
    }

    pub fn remaining_idle_secs(&self) -> u64 {
        self.session.remaining_idle_secs()
    }

    pub fn touch(&mut self) {
        let _ = self.session.touch();
    }

    pub fn lock(&mut self) {
        self.session.lock();
        self.last_payload_nonce = None;
    }

    pub fn apply_unlock_success(&mut self, payload: UnlockSuccess) -> VaultResult<()> {
        let nonce = payload.header.payload_nonce;
        self.cached_envelope = Some(payload.envelope);
        self.cached_header = Some(payload.header);
        self.last_payload_nonce = Some(nonce);
        self.session
            .unlock(payload.vault_id, payload.dek, payload.vault)
    }

    pub fn unlock_with_password_blocking(
        vault_path: &Path,
        key_file: Option<&Path>,
        password: Zeroizing<String>,
    ) -> VaultResult<UnlockSuccess> {
        let engine = StorageEngine::new(vault_path);
        let kf_bytes = read_optional_key_file(key_file)?;
        let (envelope, header, payload) = engine.load()?;
        let (dek, vault) = Lifecycle::unlock_with_password(
            &header,
            &envelope.vault_id,
            envelope.format_version,
            &password,
            kf_bytes.as_deref().map(|v| v.as_slice()),
            &payload,
        )?;
        Ok(UnlockSuccess {
            vault_id: envelope.vault_id,
            dek,
            vault,
            header,
            envelope,
            recovery_code: None,
        })
    }

    pub fn unlock_with_recovery_blocking(
        vault_path: &Path,
        recovery_code: Zeroizing<String>,
    ) -> VaultResult<UnlockSuccess> {
        let engine = StorageEngine::new(vault_path);
        let (envelope, header, payload) = engine.load()?;
        let (dek, vault) = Lifecycle::unlock_with_recovery(
            &header,
            &envelope.vault_id,
            envelope.format_version,
            recovery_code.trim(),
            &payload,
        )?;
        Ok(UnlockSuccess {
            vault_id: envelope.vault_id,
            dek,
            vault,
            header,
            envelope,
            recovery_code: None,
        })
    }

    pub fn setup_vault_blocking(
        vault_path: &Path,
        key_file: Option<&Path>,
        password: Zeroizing<String>,
    ) -> VaultResult<UnlockSuccess> {
        if password.chars().count() < MIN_PASSWORD_LEN {
            return Err(VaultError::Storage(format!(
                "Master password must be at least {} characters",
                MIN_PASSWORD_LEN
            )));
        }
        let engine = StorageEngine::new(vault_path);
        let _writer = engine.lock_writer()?;
        if engine.exists() {
            return Err(VaultError::Storage(format!(
                "Vault already exists at {}",
                sanitize_terminal_text(&vault_path.display().to_string())
            )));
        }

        let kf_bytes = read_optional_key_file(key_file)?;
        let now = now_epoch_secs();
        let (vid, header, dek, recovery_secret, ciphertext) =
            Lifecycle::initialize_vault(&password, kf_bytes.as_deref().map(|v| v.as_slice()), now)?;

        engine.commit_atomic(&vid, &header, &ciphertext)?;
        let (envelope, loaded_header, _) = engine.load()?;
        let code = Zeroizing::new(recovery_secret.to_formatted_code());

        Ok(UnlockSuccess {
            vault_id: vid,
            dek,
            vault: Vault::new(vid),
            header: loaded_header,
            envelope,
            recovery_code: Some(code),
        })
    }

    pub fn overview(&mut self) -> VaultOverview {
        let vault_exists = self.engine.exists();
        let file_size_bytes = fs::metadata(self.engine.vault_path())
            .map(|m| m.len())
            .unwrap_or(0);
        let unlocked = self.session.is_unlocked();
        let idle_remaining_secs = self.session.remaining_idle_secs();
        let idle_timeout_secs = self.session.idle_timeout().as_secs();

        let (header_valid, header_error) = if !vault_exists {
            (false, None)
        } else if let (Some(_), Some(_)) = (&self.cached_envelope, &self.cached_header) {
            (true, None)
        } else {
            match self.engine.load() {
                Ok((env, header, _)) => {
                    self.cached_envelope = Some(env);
                    self.cached_header = Some(header);
                    (true, None)
                }
                Err(e) => (false, Some(sanitize_vault_error(&e))),
            }
        };

        let (project_count, secret_count) = if unlocked {
            match self.session.vault_peek() {
                Ok(v) => {
                    let p_cnt = v.projects.len();
                    let s_cnt = v
                        .projects
                        .values()
                        .flat_map(|p| p.environments.values())
                        .map(|vars| vars.len())
                        .sum();
                    (p_cnt, s_cnt)
                }
                Err(_) => (0, 0),
            }
        } else {
            (0, 0)
        };

        VaultOverview {
            vault_path: self.engine.vault_path().to_path_buf(),
            vault_exists,
            unlocked,
            vault_id: self.cached_envelope.as_ref().map(|e| e.vault_id),
            format_version: self.cached_envelope.as_ref().map(|e| e.format_version),
            generation: self.cached_header.as_ref().map(|h| h.generation),
            created_at: self.cached_header.as_ref().map(|h| h.created_at),
            updated_at: self.cached_header.as_ref().map(|h| h.updated_at),
            file_size_bytes,
            kdf_memory_kib: self.cached_header.as_ref().map(|h| h.kdf_params.memory_kib),
            kdf_iterations: self.cached_header.as_ref().map(|h| h.kdf_params.iterations),
            kdf_parallelism: self
                .cached_header
                .as_ref()
                .map(|h| h.kdf_params.parallelism),
            windows_hello_enrolled: self
                .cached_header
                .as_ref()
                .and_then(|h| h.windows_hello_slot.as_ref())
                .is_some(),
            project_count,
            secret_count,
            idle_remaining_secs,
            idle_timeout_secs,
            key_file_configured: self.key_file.is_some(),
            header_valid,
            header_error,
        }
    }

    pub fn sync_from_disk(&mut self) -> VaultResult<()> {
        let (env, header, ciphertext) = self.engine.load()?;
        if self.last_payload_nonce != Some(header.payload_nonce) {
            let aad = header.payload_aad(&env.vault_id, env.format_version)?;
            let plaintext = Zeroizing::new(vault_crypto::decrypt_payload(
                self.session.dek()?,
                &header.payload_nonce,
                &ciphertext,
                &aad,
            )?);
            let latest = Vault::from_payload_bytes(&plaintext)?;
            if latest.id != self.session.vault()?.id || latest.id != env.vault_id {
                return Err(VaultError::Storage(
                    "Vault file changed on disk; lock and reopen the session.".into(),
                ));
            }
            *self.session.vault_mut()? = latest;
            self.last_payload_nonce = Some(header.payload_nonce);
        }
        self.cached_envelope = Some(env);
        self.cached_header = Some(header);
        Ok(())
    }

    pub fn list_projects(&mut self) -> VaultResult<Vec<ProjectSummary>> {
        let vault = self.session.vault()?;
        let mut projects: Vec<ProjectSummary> = vault
            .projects
            .values()
            .map(|p| {
                let mut envs: Vec<(String, usize)> = p
                    .environments
                    .iter()
                    .map(|(k, v)| (sanitize_terminal_text(k), v.len()))
                    .collect();
                envs.sort_by_key(|a| env_sort_key(&a.0));
                let total_secrets = envs.iter().map(|(_, c)| *c).sum();
                ProjectSummary {
                    name: sanitize_terminal_text(&p.name),
                    description: p.description.as_deref().map(sanitize_terminal_text),
                    environments: envs,
                    total_secrets,
                    updated_at: p.updated_at,
                }
            })
            .collect();
        projects.sort_by_key(|a| a.name.to_lowercase());
        Ok(projects)
    }

    pub fn list_secret_metadata(
        &mut self,
        project_name: &str,
        env_name: &str,
    ) -> VaultResult<Vec<SecretMetadataRow>> {
        let vault = self.session.vault()?;
        let proj = vault
            .get_project_by_name(project_name)
            .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;

        let vars = proj.get_environment_variables(env_name).unwrap_or(&[]);
        let mut rows: Vec<SecretMetadataRow> = vars
            .iter()
            .map(|v| SecretMetadataRow {
                id: v.id,
                key: sanitize_terminal_text(&v.key),
                is_secret: v.is_secret,
                category: v.category.as_deref().map(sanitize_terminal_text),
                updated_at: v.updated_at,
            })
            .collect();
        rows.sort_by_key(|a| a.key.to_lowercase());
        Ok(rows)
    }

    pub fn reveal_secret_value(
        &mut self,
        project_name: &str,
        env_name: &str,
        key: &str,
        ttl: Duration,
    ) -> VaultResult<RevealedSecret> {
        let vault = self.session.vault()?;
        let proj = vault
            .get_project_by_name(project_name)
            .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;
        let vars = proj
            .get_environment_variables(env_name)
            .ok_or_else(|| VaultError::SecretNotFound(key.to_string()))?;
        let item = vars
            .iter()
            .find(|v| v.key == key)
            .ok_or_else(|| VaultError::SecretNotFound(key.to_string()))?;

        Ok(RevealedSecret {
            project: project_name.to_string(),
            env: env_name.to_string(),
            key: key.to_string(),
            value: item.value.clone(),
            expires_at: Instant::now() + ttl,
        })
    }

    pub fn create_project(&mut self, name: &str, description: Option<String>) -> VaultResult<()> {
        let trimmed = name.trim().to_string();
        let desc = description
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty());
        self.mutate_vault(|vault, now| {
            let proj = Project::new(&trimmed, desc, now)?;
            vault.add_project(proj)
        })
    }

    pub fn rename_project(&mut self, current_name: &str, new_name: &str) -> VaultResult<()> {
        let target = new_name.trim().to_string();
        self.mutate_vault(|vault, now| vault.rename_project(current_name, &target, now))
    }

    pub fn delete_project(&mut self, name: &str) -> VaultResult<()> {
        self.mutate_vault(|vault, _now| {
            let id = vault
                .get_project_by_name(name)
                .map(|p| p.id)
                .ok_or_else(|| VaultError::ProjectNotFound(name.to_string()))?;
            vault.remove_project(&id);
            Ok(())
        })
    }

    pub fn create_environment(&mut self, project_name: &str, env_name: &str) -> VaultResult<()> {
        let env_trimmed = env_name.trim().to_string();
        self.mutate_vault(|vault, now| {
            let proj = vault
                .get_project_by_name_mut(project_name)
                .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;
            proj.ensure_environment(&env_trimmed, now)?;
            Ok(())
        })
    }

    pub fn upsert_secret(
        &mut self,
        project_name: &str,
        env_name: &str,
        key: &str,
        value: SecretString,
        is_secret: bool,
        category: Option<String>,
    ) -> VaultResult<()> {
        let key_clean = key.trim().to_string();
        let cat = category
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        self.mutate_vault(|vault, now| {
            let proj = vault
                .get_project_by_name_mut(project_name)
                .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;
            proj.set_variable(env_name, &key_clean, value, is_secret, cat, now)
        })
    }

    pub fn update_secret_metadata_or_value(
        &mut self,
        project_name: &str,
        env_name: &str,
        key: &str,
        new_value: Option<SecretString>,
        is_secret: bool,
        category: Option<String>,
    ) -> VaultResult<()> {
        let cat = category
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        self.mutate_vault(|vault, now| {
            let proj = vault
                .get_project_by_name_mut(project_name)
                .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;
            let existing_val = match new_value {
                Some(v) => v,
                None => proj
                    .get_environment_variables(env_name)
                    .and_then(|vars| vars.iter().find(|v| v.key == key))
                    .map(|v| v.value.clone())
                    .ok_or_else(|| VaultError::SecretNotFound(key.to_string()))?,
            };
            proj.set_variable(env_name, key, existing_val, is_secret, cat, now)
        })
    }

    pub fn delete_secret(
        &mut self,
        project_name: &str,
        env_name: &str,
        key: &str,
    ) -> VaultResult<bool> {
        self.mutate_vault(|vault, now| {
            let proj = vault
                .get_project_by_name_mut(project_name)
                .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;
            proj.remove_variable(env_name, key, now)
        })
    }

    pub fn preview_env_import(
        &mut self,
        project_name: &str,
        env_name: &str,
        file_path: &Path,
    ) -> VaultResult<(EnvImportPreview, Vec<(String, SecretString)>)> {
        let meta = fs::metadata(file_path).map_err(|e| {
            VaultError::Storage(format!(
                "Cannot access '{}': {}",
                sanitize_terminal_text(&file_path.display().to_string()),
                e
            ))
        })?;
        if !meta.is_file() {
            return Err(VaultError::Storage(
                "Import path must be a regular file".into(),
            ));
        }
        if meta.len() > MAX_IMPORT_BYTES {
            return Err(VaultError::Storage(format!(
                "Import file exceeds maximum allowed size ({} MiB)",
                MAX_IMPORT_BYTES / (1024 * 1024)
            )));
        }

        let content = Zeroizing::new(fs::read_to_string(file_path)?);
        let parsed = EnvParser::parse(&content)?;

        let existing_keys: HashSet<String> = {
            let vault = self.session.vault()?;
            vault
                .get_project_by_name(project_name)
                .and_then(|p| p.get_environment_variables(env_name))
                .map(|vars| vars.iter().map(|v| v.key.clone()).collect())
                .unwrap_or_default()
        };

        let mut new_count = 0usize;
        let mut conflict_count = 0usize;
        let entries = parsed
            .iter()
            .map(|(k, _)| {
                let is_conflict = existing_keys.contains(k);
                if is_conflict {
                    conflict_count += 1;
                } else {
                    new_count += 1;
                }
                ImportEntry {
                    key: sanitize_terminal_text(k),
                    is_conflict,
                }
            })
            .collect();

        Ok((
            EnvImportPreview {
                path: file_path.to_path_buf(),
                entries,
                new_count,
                conflict_count,
            },
            parsed,
        ))
    }

    pub fn apply_env_import(
        &mut self,
        project_name: &str,
        env_name: &str,
        parsed_vars: Vec<(String, SecretString)>,
        strategy: ConflictStrategy,
    ) -> VaultResult<(usize, usize)> {
        self.mutate_vault(|vault, now| {
            if vault.get_project_by_name(project_name).is_none() {
                vault.add_project(Project::new(project_name, None, now)?)?;
            }
            let proj = vault
                .get_project_by_name_mut(project_name)
                .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;

            let existing_keys: HashSet<String> = proj
                .get_environment_variables(env_name)
                .map(|vars| vars.iter().map(|v| v.key.clone()).collect())
                .unwrap_or_default();

            let mut imported = 0usize;
            let mut skipped = 0usize;
            for (k, v) in parsed_vars {
                if strategy == ConflictStrategy::SkipExisting && existing_keys.contains(&k) {
                    skipped += 1;
                    continue;
                }
                proj.set_variable(env_name, &k, v, true, None, now)?;
                imported += 1;
            }
            Ok((imported, skipped))
        })
    }

    pub fn export_env_file(
        &mut self,
        project_name: &str,
        env_name: &str,
        dest_path: &Path,
        allow_overwrite: bool,
    ) -> VaultResult<usize> {
        let vars = {
            let vault = self.session.vault()?;
            let proj = vault
                .get_project_by_name(project_name)
                .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;
            let list = proj.get_environment_variables(env_name).unwrap_or(&[]);
            list.iter()
                .map(|v| (v.key.clone(), v.value.clone()))
                .collect::<Vec<_>>()
        };

        let count = vars.len();
        let serialized = Zeroizing::new(EnvParser::serialize(&vars));

        if dest_path.exists() && !allow_overwrite {
            return Err(VaultError::Storage(
                "Destination file already exists; confirm overwrite to replace it".into(),
            ));
        }

        if let Some(parent) = dest_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        if dest_path.exists() {
            let temp_name = format!(".keepr-export-{}.tmp", uuid::Uuid::new_v4().simple());
            let temp_path = dest_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(temp_name);
            let write_result = (|| -> VaultResult<()> {
                let mut file = vault_platform::create_private_file(&temp_path)?;
                file.write_all(serialized.as_bytes())?;
                file.sync_all()?;
                drop(file);
                fs::rename(&temp_path, dest_path)?;
                Ok(())
            })();
            if write_result.is_err() {
                let _ = fs::remove_file(&temp_path);
            }
            write_result?;
        } else {
            let mut file = vault_platform::create_private_file(dest_path)?;
            file.write_all(serialized.as_bytes())?;
            file.sync_all()?;
        }

        Ok(count)
    }

    pub fn prepare_run_environment(
        &mut self,
        project_name: &str,
        env_name: &str,
    ) -> VaultResult<Vec<(String, SecretString)>> {
        self.sync_from_disk()?;
        self.session.get_process_environment(project_name, env_name)
    }

    pub fn create_backup(&self, dest_path: &Path) -> VaultResult<PathBuf> {
        if let Some(parent) = dest_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        self.engine.create_backup(dest_path)?;
        Ok(dest_path.to_path_buf())
    }

    pub fn inspect_backup(backup_path: &Path) -> VaultResult<BackupDetails> {
        let engine = StorageEngine::new(backup_path);
        let (env, header, _) = engine.load()?;
        let size = fs::metadata(backup_path).map(|m| m.len()).unwrap_or(0);
        Ok(BackupDetails {
            path: backup_path.to_path_buf(),
            vault_id: env.vault_id,
            format_version: env.format_version,
            generation: header.generation,
            updated_at: header.updated_at,
            file_size_bytes: size,
        })
    }

    pub fn restore_from_backup(&mut self, backup_path: &Path) -> VaultResult<()> {
        let _writer = self.engine.lock_writer()?;
        self.engine.restore_from_backup(backup_path)?;
        self.lock();
        self.cached_envelope = None;
        self.cached_header = None;
        Ok(())
    }

    pub fn rotate_recovery_code(&mut self) -> VaultResult<Zeroizing<String>> {
        let _writer = self.engine.lock_writer()?;
        self.sync_from_disk()?;
        let (env, mut header, _) = self.engine.load()?;
        let now = now_epoch_secs();
        let dek = self.session.dek()?.clone();
        let vault_snapshot = self.session.vault()?.clone();
        let (new_secret, ciphertext) = Lifecycle::rotate_recovery_code(
            &mut header,
            &env.vault_id,
            &dek,
            &vault_snapshot,
            now,
        )?;
        self.engine
            .commit_atomic(&env.vault_id, &header, &ciphertext)?;
        self.last_payload_nonce = Some(header.payload_nonce);
        self.cached_header = Some(header);
        Ok(Zeroizing::new(new_secret.to_formatted_code()))
    }

    pub fn change_master_password(&mut self, new_password: Zeroizing<String>) -> VaultResult<()> {
        if new_password.chars().count() < MIN_PASSWORD_LEN {
            return Err(VaultError::Storage(format!(
                "Master password must be at least {} characters",
                MIN_PASSWORD_LEN
            )));
        }
        let _writer = self.engine.lock_writer()?;
        self.sync_from_disk()?;
        let kf_bytes = read_optional_key_file(self.key_file.as_deref())?;
        let (env, mut header, _) = self.engine.load()?;
        let now = now_epoch_secs();
        let dek = self.session.dek()?.clone();
        let vault_snapshot = self.session.vault()?.clone();
        let ciphertext = Lifecycle::change_master_password(
            &mut header,
            &env.vault_id,
            &dek,
            &vault_snapshot,
            &new_password,
            kf_bytes.as_deref().map(|v| v.as_slice()),
            now,
        )?;
        self.engine
            .commit_atomic(&env.vault_id, &header, &ciphertext)?;
        self.last_payload_nonce = Some(header.payload_nonce);
        self.cached_header = Some(header);
        Ok(())
    }

    pub fn default_backup_path(&self) -> PathBuf {
        let parent = self
            .engine
            .vault_path()
            .parent()
            .unwrap_or_else(|| Path::new("."));
        parent.join(format!("vault-backup-{}.devvault", now_epoch_secs()))
    }

    fn mutate_vault<F, R>(&mut self, mutate: F) -> VaultResult<R>
    where
        F: FnOnce(&mut Vault, u64) -> VaultResult<R>,
    {
        let _writer = self.engine.lock_writer()?;
        self.last_payload_nonce = None;
        self.sync_from_disk()?;
        let (env, mut header, _) = self.engine.load()?;
        let now = now_epoch_secs();
        let result = {
            let vault = self.session.vault_mut()?;
            mutate(vault, now)?
        };
        let dek = self.session.dek()?.clone();
        let vault_snapshot = self.session.vault()?.clone();
        let ciphertext =
            Lifecycle::seal_payload_v2(&mut header, &env.vault_id, &dek, &vault_snapshot, now)?;
        self.engine
            .commit_atomic(&env.vault_id, &header, &ciphertext)?;
        self.last_payload_nonce = Some(header.payload_nonce);
        self.cached_envelope = Some(env);
        self.cached_header = Some(header);
        Ok(result)
    }
}

/// Executes a child command in cooked terminal mode with decrypted RAM-only env variables.
pub fn execute_injected_command(
    project: &str,
    env_name: &str,
    mut vars: Vec<(String, SecretString)>,
    argv: &[String],
) -> VaultResult<RunOutcome> {
    if argv.is_empty() {
        return Err(VaultError::Storage("No command specified".into()));
    }

    let injected_count = vars.len();
    let mut cmd = Command::new(&argv[0]);
    if argv.len() > 1 {
        cmd.args(&argv[1..]);
    }

    cmd.env_remove("KEEPR_PASSWORD");
    cmd.env_remove("DEVVAULT_PASSWORD");
    cmd.env_remove("KEEPR_KEY_FILE");

    let mut env_map: HashMap<String, SecretString> = HashMap::with_capacity(vars.len());
    for (k, v) in vars.drain(..) {
        env_map.insert(k, v);
    }
    for (k, v) in &env_map {
        cmd.env(k, v.expose_secret());
    }

    eprintln!(
        "\nKeepr: running `{}` for {} [{}] ({} variables injected)\n",
        sanitize_terminal_text(&argv.join(" ")),
        sanitize_terminal_text(project),
        sanitize_terminal_text(env_name),
        injected_count
    );

    cmd.stdin(Stdio::inherit());
    cmd.stdout(Stdio::inherit());
    cmd.stderr(Stdio::inherit());

    let started = Instant::now();
    let spawn_res = cmd.spawn();
    for (_, mut val) in env_map {
        val.zeroize();
    }

    let mut child = spawn_res.map_err(|e| {
        VaultError::Storage(format!(
            "Failed to launch '{}': {}",
            sanitize_terminal_text(&argv[0]),
            sanitize_terminal_text(&e.to_string())
        ))
    })?;
    let status = child.wait()?;
    let duration_ms = started.elapsed().as_millis();

    Ok(RunOutcome {
        exit_code: status.code().unwrap_or(1),
        duration_ms,
        injected_count,
    })
}

fn read_optional_key_file(path: Option<&Path>) -> VaultResult<Option<Zeroizing<Vec<u8>>>> {
    match path {
        Some(p) => {
            let bytes = fs::read(p).map_err(|e| {
                VaultError::Storage(format!(
                    "Failed to read key file '{}': {}",
                    sanitize_terminal_text(&p.display().to_string()),
                    e
                ))
            })?;
            Ok(Some(Zeroizing::new(bytes)))
        }
        None => Ok(None),
    }
}

fn env_sort_key(name: &str) -> (u8, String) {
    match name {
        "development" => (0, name.to_string()),
        "staging" => (1, name.to_string()),
        "production" => (2, name.to_string()),
        other => (3, other.to_lowercase()),
    }
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
