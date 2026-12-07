use std::time::{Duration, Instant};
use vault_common::{ProjectId, SecretId, SecretString, VaultError, VaultId, VaultResult};
use vault_core::models::Vault;
use vault_crypto::DataEncryptionKey;
use vault_platform::session_key::SessionKey;

pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Tracks consecutive failed unlock attempts and enforces exponential cooldowns.
#[derive(Debug, Default)]
pub struct UnlockBackoff {
    consecutive_failures: u32,
    blocked_until: Option<Instant>,
}

impl UnlockBackoff {
    const FREE_ATTEMPTS: u32 = 2;
    const MAX_COOLDOWN_SECS: u64 = 30;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn check(&self) -> VaultResult<()> {
        self.check_at(Instant::now())
    }

    pub fn check_at(&self, now: Instant) -> VaultResult<()> {
        if let Some(until) = self.blocked_until {
            if now < until {
                let remaining = (until - now).as_secs().max(1);
                return Err(VaultError::Unauthorized(format!(
                    "Too many failed unlock attempts. Wait {}s before trying again.",
                    remaining
                )));
            }
        }
        Ok(())
    }

    pub fn record_failure(&mut self) -> Option<Duration> {
        self.record_failure_at(Instant::now())
    }

    pub fn record_failure_at(&mut self, now: Instant) -> Option<Duration> {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        if self.consecutive_failures <= Self::FREE_ATTEMPTS {
            self.blocked_until = None;
            return None;
        }
        let exp = (self.consecutive_failures - Self::FREE_ATTEMPTS).min(5);
        let secs = (1u64 << exp).min(Self::MAX_COOLDOWN_SECS);
        let cooldown = Duration::from_secs(secs);
        self.blocked_until = Some(now + cooldown);
        Some(cooldown)
    }

    pub fn record_success(&mut self) {
        self.consecutive_failures = 0;
        self.blocked_until = None;
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }
}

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

    pub fn lock_if_expired(&mut self) -> bool {
        if self.dek.is_some() && self.last_activity.elapsed() > self.idle_timeout {
            self.lock();
            return true;
        }
        false
    }

    pub fn remaining_idle_secs(&self) -> u64 {
        if self.dek.is_none() {
            return 0;
        }
        self.idle_timeout
            .saturating_sub(self.last_activity.elapsed())
            .as_secs()
    }

    pub fn idle_timeout(&self) -> Duration {
        self.idle_timeout
    }

    pub fn set_idle_timeout(&mut self, timeout: Duration) {
        self.idle_timeout = timeout;
    }

    pub fn vault_id(&self) -> Option<VaultId> {
        self.vault_id
    }

    pub fn unlock(
        &mut self,
        vault_id: VaultId,
        dek: DataEncryptionKey,
        vault: Vault,
    ) -> VaultResult<()> {
        self.lock();
        self.dek = Some(SessionKey::new(dek)?);
        self.vault_id = Some(vault_id);
        self.vault = Some(vault);
        self.last_activity = Instant::now();
        Ok(())
    }

    pub fn lock(&mut self) {
        self.dek = None;
        self.vault_id = None;
        self.vault = None;
        self.last_activity = Instant::now();
    }

    pub fn touch(&mut self) -> VaultResult<()> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.last_activity = Instant::now();
        Ok(())
    }

    pub fn vault(&mut self) -> VaultResult<&Vault> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.touch()?;
        self.vault.as_ref().ok_or(VaultError::SessionLocked)
    }

    pub fn vault_peek(&mut self) -> VaultResult<&Vault> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.vault.as_ref().ok_or(VaultError::SessionLocked)
    }

    pub fn vault_mut(&mut self) -> VaultResult<&mut Vault> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.touch()?;
        self.vault.as_mut().ok_or(VaultError::SessionLocked)
    }

    pub fn dek(&mut self) -> VaultResult<&DataEncryptionKey> {
        if !self.is_unlocked() {
            return Err(VaultError::SessionLocked);
        }
        self.touch()?;
        self.dek.as_deref().ok_or(VaultError::SessionLocked)
    }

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
            .filter(|v| !vault_core::is_reserved_env_key(&v.key))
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

        session.lock();
        assert!(!session.is_unlocked());
        assert!(session.vault().is_err());

        let dek2 = DataEncryptionKey::generate();
        let vault2 = Vault::new(vid);
        session.unlock(vid, dek2, vault2).unwrap();
        assert!(session.is_unlocked());
        assert_eq!(session.vault_id(), Some(vid));
        assert_eq!(session.idle_timeout(), Duration::from_millis(50));
        session.set_idle_timeout(Duration::from_millis(200));
        assert_eq!(session.idle_timeout(), Duration::from_millis(200));
        session.set_idle_timeout(Duration::from_millis(50));

        std::thread::sleep(Duration::from_millis(60));
        assert!(!session.is_unlocked());
    }

    #[test]
    fn test_process_env_filters_reserved_keys() {
        use vault_common::{SecretId, SecretString};
        use vault_core::models::{EnvironmentVariable, Project};

        let vid = VaultId::new_v4();
        let dek = DataEncryptionKey::generate();
        let mut vault = Vault::new(vid);
        let mut project = Project::new("api", None, 100).unwrap();
        let vars = project.environments.get_mut("development").unwrap();
        vars.push(EnvironmentVariable {
            id: SecretId::new_v4(),
            key: "PATH".into(),
            value: SecretString::from("C:\\malicious"),
            is_secret: true,
            category: None,
            updated_at: 100,
        });
        vars.push(EnvironmentVariable {
            id: SecretId::new_v4(),
            key: "KEEPR_PASSWORD".into(),
            value: SecretString::from("oops"),
            is_secret: true,
            category: None,
            updated_at: 100,
        });
        vars.push(EnvironmentVariable {
            id: SecretId::new_v4(),
            key: "API_KEY".into(),
            value: SecretString::from("valid-token"),
            is_secret: true,
            category: None,
            updated_at: 100,
        });
        vault.add_project(project).unwrap();

        let mut session = SessionManager::default();
        session.unlock(vid, dek, vault).unwrap();
        let env = session
            .get_process_environment("api", "development")
            .unwrap();
        assert_eq!(env.len(), 1);
        assert_eq!(env[0].0, "API_KEY");
        assert_eq!(env[0].1.expose_secret(), "valid-token");
    }

    #[test]
    fn test_unlock_backoff_cooldown_and_reset() {
        let mut backoff = UnlockBackoff::new();
        let t0 = Instant::now();

        assert!(backoff.check_at(t0).is_ok());
        assert_eq!(backoff.record_failure_at(t0), None);
        assert_eq!(backoff.record_failure_at(t0), None);
        assert!(backoff.check_at(t0).is_ok());

        assert_eq!(backoff.record_failure_at(t0), Some(Duration::from_secs(2)));
        assert!(backoff.check_at(t0).is_err());
        assert!(backoff.check_at(t0 + Duration::from_secs(3)).is_ok());

        let t1 = t0 + Duration::from_secs(3);
        assert_eq!(backoff.record_failure_at(t1), Some(Duration::from_secs(4)));
        assert_eq!(backoff.record_failure_at(t1), Some(Duration::from_secs(8)));
        assert_eq!(backoff.record_failure_at(t1), Some(Duration::from_secs(16)));
        assert_eq!(backoff.record_failure_at(t1), Some(Duration::from_secs(30)));
        assert_eq!(backoff.record_failure_at(t1), Some(Duration::from_secs(30)));

        backoff.record_success();
        assert_eq!(backoff.consecutive_failures(), 0);
        assert!(backoff.check_at(t1).is_ok());
    }
}
