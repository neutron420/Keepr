use std::time::{Duration, Instant};
use vault_common::{ProjectId, SecretId, SecretString, VaultError, VaultId, VaultResult};
use vault_core::models::Vault;
use vault_crypto::DataEncryptionKey;
use vault_platform::session_key::SessionKey;

pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(15 * 60); // 15 minutes

/// Centralized Session Manager that is the sole owner of the in-memory unsealed DEK.
pub struct SessionManager {
    vault_id: Option<VaultId>,
    dek: Option<SessionKey>,
    vault: Option<Vault>,
    last_activity: Instant,
    idle_timeout: Duration,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new(DEFAULT_IDLE_TIMEOUT)
    }
}

impl SessionManager {
    pub fn new(idle_timeout: Duration) -> Self {
        Self {
            vault_id: None,
            dek: None,
            vault: None,
            last_activity: Instant::now(),
            idle_timeout,
        }
    }

    /// Check if the vault is currently unlocked and within idle timeout.
    pub fn is_unlocked(&mut self) -> bool {
        if self.dek.is_none() {
            return false;
        }
        if self.last_activity.elapsed() > self.idle_timeout {
            self.lock();
            return false;
        }
        true
    }

    /// Actively lock the session if idle timeout has elapsed. Returns `true` if a transition to locked occurred.
    pub fn lock_if_expired(&mut self) -> bool {
        if self.dek.is_some() && self.last_activity.elapsed() > self.idle_timeout {
            self.lock();
            return true;
        }
        false
    }

    /// Remaining seconds before idle auto-lock, or 0 if locked.
    pub fn remaining_idle_secs(&self) -> u64 {
        if self.dek.is_none() {
            return 0;
        }
        self.idle_timeout
            .saturating_sub(self.last_activity.elapsed())
            .as_secs()
    }

    /// Unlock the session with authenticated DEK and decrypted Vault data.
    pub fn unlock(&mut self, vault_id: VaultId, dek: DataEncryptionKey, vault: Vault) -> VaultResult<()> {
        self.lock();
        self.dek = Some(SessionKey::new(dek)?);
        self.vault_id = Some(vault_id);
        self.vault = Some(vault);
        self.last_activity = Instant::now();
        Ok(())
    }

    /// Invalidate the session, securely zeroize the DEK, and drop unsealed vault data.
    pub fn lock(&mut self) {
        self.dek = None;
        self.vault_id = None;
        self.vault = None;
        self.last_activity = Instant::now();
    }

    /// Touch session to refresh idle timer.
    pub fn touch(&mut self) -> VaultResult<()> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.last_activity = Instant::now();
        Ok(())
    }

    /// Access active vault model with authorization check.
    pub fn vault(&mut self) -> VaultResult<&Vault> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.touch()?;
        self.vault.as_ref().ok_or(VaultError::SessionLocked)
    }

    /// Access mutable vault model with authorization check.
    pub fn vault_mut(&mut self) -> VaultResult<&mut Vault> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.touch()?;
        self.vault.as_mut().ok_or(VaultError::SessionLocked)
    }

    /// Access active DEK for atomic commit re-encryption.
    pub fn dek(&mut self) -> VaultResult<&DataEncryptionKey> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.touch()?;
        self.dek.as_deref().ok_or(VaultError::SessionLocked)
    }

    /// Reveal a single secret value by ProjectId and SecretId.
    pub fn reveal_secret(
        &mut self,
        project_id: &ProjectId,
        secret_id: &SecretId,
    ) -> VaultResult<SecretString> {
        let vault = self.vault()?;
        let project = vault
            .get_project(project_id)
            .ok_or_else(|| VaultError::ProjectNotFound(project_id.to_string()))?;

        for vars in project.environments.values() {
            if let Some(v) = vars.iter().find(|item| item.id == *secret_id) {
                return Ok(v.value.clone());
            }
        }

        Err(VaultError::SecretNotFound(secret_id.to_string()))
    }

    /// Retrieve all environment variables for child process injection.
    pub fn get_process_environment(
        &mut self,
        project_name: &str,
        env_name: &str,
    ) -> VaultResult<Vec<(String, SecretString)>> {
        let vault = self.vault()?;
        let project = vault
            .get_project_by_name(project_name)
            .ok_or_else(|| VaultError::ProjectNotFound(project_name.to_string()))?;

        let vars = project.get_environment_variables(env_name).unwrap_or(&[]);

        Ok(vars
            .iter()
            .map(|v| (v.key.clone(), v.value.clone()))
            .collect())
    }
}

impl Drop for SessionManager {
    fn drop(&mut self) {
        self.lock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_lifecycle_and_timeout() {
        let mut session = SessionManager::new(Duration::from_millis(50));
        assert!(!session.is_unlocked());

        let vid = VaultId::new_v4();
        let dek = DataEncryptionKey::generate();
        let vault = Vault::new(vid);

        session.unlock(vid, dek, vault).unwrap();
        assert!(session.is_unlocked());
        assert!(session.vault().is_ok());

        // Explicit lock
        session.lock();
        assert!(!session.is_unlocked());
        assert!(session.vault().is_err());

        // Re-unlock and test idle timeout
        let dek2 = DataEncryptionKey::generate();
        let vault2 = Vault::new(vid);
        session.unlock(vid, dek2, vault2).unwrap();
        assert!(session.is_unlocked());

        std::thread::sleep(Duration::from_millis(60));
        assert!(!session.is_unlocked()); // Auto-locked on timeout
    }
}
