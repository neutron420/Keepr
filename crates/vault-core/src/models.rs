use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use vault_common::{ProjectId, SecretId, SecretString, VaultError, VaultId, VaultResult};

/// In-memory representation of an environment variable.
#[derive(Clone, Serialize, Deserialize)]
pub struct EnvironmentVariable {
    pub id: SecretId,
    pub key: String,
    pub value: SecretString,
    pub is_secret: bool,
    pub category: Option<String>,
    pub updated_at: u64,
}

impl std::fmt::Debug for EnvironmentVariable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvironmentVariable")
            .field("id", &self.id)
            .field("key", &self.key)
            .field("value", &"[REDACTED]")
            .field("is_secret", &self.is_secret)
            .field("category", &self.category)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

/// A developer project organizing environments (e.g. dev, staging, prod).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub description: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    /// Map of environment name (e.g. "development", "production") to variables.
    pub environments: HashMap<String, Vec<EnvironmentVariable>>,
}

impl Project {
    pub fn new(name: &str, description: Option<String>, now: u64) -> VaultResult<Self> {
        validate_name(name)?;
        let mut environments = HashMap::new();
        environments.insert("development".to_string(), Vec::new());
        environments.insert("staging".to_string(), Vec::new());
        environments.insert("production".to_string(), Vec::new());

        Ok(Self {
            id: ProjectId::new_v4(),
            name: name.to_string(),
            description,
            created_at: now,
            updated_at: now,
            environments,
        })
    }

    /// Add or update a variable in an environment.
    pub fn set_variable(
        &mut self,
        env_name: &str,
        key: &str,
        value: SecretString,
        is_secret: bool,
        category: Option<String>,
        now: u64,
    ) -> VaultResult<()> {
        validate_env_key(key)?;
        let vars = self.environments.entry(env_name.to_string()).or_default();

        if let Some(existing) = vars.iter_mut().find(|v| v.key == key) {
            existing.value = value;
            existing.is_secret = is_secret;
            existing.category = category;
            existing.updated_at = now;
        } else {
            vars.push(EnvironmentVariable {
                id: SecretId::new_v4(),
                key: key.to_string(),
                value,
                is_secret,
                category,
                updated_at: now,
            });
        }
        self.updated_at = now;
        Ok(())
    }

    /// Remove a variable from an environment.
    pub fn remove_variable(&mut self, env_name: &str, key: &str, now: u64) -> VaultResult<bool> {
        if let Some(vars) = self.environments.get_mut(env_name) {
            let initial_len = vars.len();
            vars.retain(|v| v.key != key);
            if vars.len() < initial_len {
                self.updated_at = now;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Get all variables for a given environment.
    pub fn get_environment_variables(&self, env_name: &str) -> Option<&[EnvironmentVariable]> {
        self.environments.get(env_name).map(|v| v.as_slice())
    }
}

/// The complete unsealed vault payload data model.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vault {
    pub id: VaultId,
    pub generation: u64,
    pub projects: HashMap<ProjectId, Project>,
}

impl Vault {
    pub fn new(id: VaultId) -> Self {
        Self {
            id,
            generation: 1,
            projects: HashMap::new(),
        }
    }

    pub fn add_project(&mut self, project: Project) -> VaultResult<()> {
        if self.projects.values().any(|p| p.name == project.name) {
            return Err(VaultError::ProjectAlreadyExists(project.name));
        }
        self.projects.insert(project.id, project);
        Ok(())
    }

    pub fn get_project(&self, id: &ProjectId) -> Option<&Project> {
        self.projects.get(id)
    }

    pub fn get_project_mut(&mut self, id: &ProjectId) -> Option<&mut Project> {
        self.projects.get_mut(id)
    }

    pub fn get_project_by_name(&self, name: &str) -> Option<&Project> {
        self.projects.values().find(|p| p.name == name)
    }

    pub fn get_project_by_name_mut(&mut self, name: &str) -> Option<&mut Project> {
        self.projects.values_mut().find(|p| p.name == name)
    }

    pub fn remove_project(&mut self, id: &ProjectId) -> Option<Project> {
        self.projects.remove(id)
    }

    /// Serialize unsealed vault data model into JSON bytes for payload encryption.
    pub fn to_payload_bytes(&self) -> VaultResult<Vec<u8>> {
        serde_json::to_vec(self).map_err(|e| VaultError::Serialization(e.to_string()))
    }

    /// Deserialize unsealed vault data model from decrypted plaintext bytes.
    pub fn from_payload_bytes(bytes: &[u8]) -> VaultResult<Self> {
        serde_json::from_slice(bytes).map_err(|e| VaultError::Serialization(e.to_string()))
    }
}

fn validate_name(name: &str) -> VaultResult<()> {
    if name.is_empty() || name.len() > 64 {
        return Err(VaultError::Storage(
            "Project name must be 1-64 characters".into(),
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(VaultError::Storage(
            "Project name must contain only alphanumeric characters, '-', or '_'".into(),
        ));
    }
    Ok(())
}

fn validate_env_key(key: &str) -> VaultResult<()> {
    if key.is_empty() || key.len() > 128 {
        return Err(VaultError::Storage(
            "Secret key name must be 1-128 characters".into(),
        ));
    }
    if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(VaultError::Storage(
            "Secret key must contain only alphanumeric characters or '_'".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_and_variable_management() {
        let mut vault = Vault::new(VaultId::new_v4());
        let mut proj = Project::new("my-service", None, 1000).unwrap();

        proj.set_variable(
            "development",
            "API_KEY",
            SecretString::from("secret-val-123"),
            true,
            Some("Keys".into()),
            1001,
        )
        .unwrap();

        vault.add_project(proj).unwrap();

        let loaded = vault.get_project_by_name("my-service").unwrap();
        let vars = loaded.get_environment_variables("development").unwrap();
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].key, "API_KEY");
        assert_eq!(vars[0].value.expose_secret(), "secret-val-123");

        // Serialize and deserialize roundtrip
        let payload = vault.to_payload_bytes().unwrap();
        let restored = Vault::from_payload_bytes(&payload).unwrap();
        assert_eq!(restored.id, vault.id);
    }
}
