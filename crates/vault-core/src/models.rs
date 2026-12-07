use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use vault_common::{ProjectId, SecretId, SecretString, VaultError, VaultId, VaultResult};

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub description: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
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

    pub fn get_environment_variables(&self, env_name: &str) -> Option<&[EnvironmentVariable]> {
        self.environments.get(env_name).map(|v| v.as_slice())
    }

    pub fn ensure_environment(&mut self, env_name: &str, now: u64) -> VaultResult<bool> {
        validate_slug(env_name, "Environment name")?;
        if self.environments.contains_key(env_name) {
            return Ok(false);
        }
        self.environments.insert(env_name.to_string(), Vec::new());
        self.updated_at = now;
        Ok(true)
    }

    pub fn remove_environment(&mut self, env_name: &str, now: u64) -> bool {
        if self.environments.remove(env_name).is_some() {
            self.updated_at = now;
            return true;
        }
        false
    }
}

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

    pub fn rename_project(
        &mut self,
        current_name: &str,
        new_name: &str,
        now: u64,
    ) -> VaultResult<()> {
        validate_slug(new_name, "Project name")?;
        if current_name == new_name {
            return Ok(());
        }
        if self.projects.values().any(|p| p.name == new_name) {
            return Err(VaultError::ProjectAlreadyExists(new_name.to_string()));
        }
        let project = self
            .get_project_by_name_mut(current_name)
            .ok_or_else(|| VaultError::ProjectNotFound(current_name.to_string()))?;
        project.name = new_name.to_string();
        project.updated_at = now;
        Ok(())
    }

    pub fn to_payload_bytes(&self) -> VaultResult<Vec<u8>> {
        serde_json::to_vec(self).map_err(|e| VaultError::Serialization(e.to_string()))
    }

    pub fn from_payload_bytes(bytes: &[u8]) -> VaultResult<Self> {
        serde_json::from_slice(bytes).map_err(|e| VaultError::Serialization(e.to_string()))
    }
}

fn validate_slug(name: &str, label: &str) -> VaultResult<()> {
    if name.is_empty() || name.len() > 64 {
        return Err(VaultError::Storage(format!(
            "{} must be 1-64 characters",
            label
        )));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(VaultError::Storage(format!(
            "{} must contain only alphanumeric characters, '-', or '_'",
            label
        )));
    }
    Ok(())
}

fn validate_name(name: &str) -> VaultResult<()> {
    validate_slug(name, "Project name")
}

/// Host environment variables used by Keepr that must never be inherited by child commands.
pub const KEEPR_HOST_CREDENTIAL_ENV_VARS: &[&str] = &[
    "KEEPR_PASSWORD",
    "DEVVAULT_PASSWORD",
    "KEEPR_KEY_FILE",
    "DEVVAULT_KEY_FILE",
];

const RESERVED_EXECUTION_ENV_KEYS: &[&str] = &[
    "PATH",
    "PATHEXT",
    "COMSPEC",
    "SYSTEMROOT",
    "WINDIR",
    "PSMODULEPATH",
    "SHELL",
    "IFS",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "NODE_OPTIONS",
    "PYTHONHOME",
    "PYTHONPATH",
    "RUBYOPT",
    "PERL5OPT",
    "RUSTC_WRAPPER",
    "ENV",
    "BASH_ENV",
];

/// Returns `true` if `key` shadows Keepr credentials or host execution-control variables.
pub fn is_reserved_env_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    if upper.starts_with("KEEPR_") || upper.starts_with("DEVVAULT_") {
        return true;
    }
    RESERVED_EXECUTION_ENV_KEYS
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(key))
}

/// Returns `true` if `program` and `args` launch an interactive or persistent shell session.
pub fn is_interactive_shell_invocation(program: &std::path::Path, args: &[String]) -> bool {
    let Some(stem) = program.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let lower_stem = stem.to_ascii_lowercase();
    match lower_stem.as_str() {
        "cmd" => {
            let has_run_once = args.iter().any(|a| a.eq_ignore_ascii_case("/c"));
            let has_keep = args.iter().any(|a| a.eq_ignore_ascii_case("/k"));
            !has_run_once || has_keep
        }
        "powershell" | "pwsh" => {
            let has_no_exit = args.iter().any(|a| a.eq_ignore_ascii_case("-noexit"));
            let has_batch_exec = args.iter().any(|a| {
                a.eq_ignore_ascii_case("-c")
                    || a.eq_ignore_ascii_case("-command")
                    || a.eq_ignore_ascii_case("-f")
                    || a.eq_ignore_ascii_case("-file")
                    || a.eq_ignore_ascii_case("-enc")
                    || a.eq_ignore_ascii_case("-encodedcommand")
            });
            has_no_exit || !has_batch_exec
        }
        "sh" | "bash" | "zsh" | "fish" | "ksh" => {
            !args.iter().any(|a| a == "-c" || a.starts_with("-c"))
        }
        _ => false,
    }
}

/// Validates secret key characters and prevents shadowing Keepr or host execution variables.
pub fn validate_env_key(key: &str) -> VaultResult<()> {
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
    if is_reserved_env_key(key) {
        return Err(VaultError::Storage(format!(
            "Secret key '{}' is reserved and cannot overwrite Keepr or host execution variables",
            key
        )));
    }
    Ok(())
}

/// Minimum accepted master password length across CLI, TUI, and Desktop.
pub const MIN_MASTER_PASSWORD_LEN: usize = 12;

const COMMON_WEAK_PASSWORDS: &[&str] = &[
    "password",
    "passphrase",
    "qwerty",
    "letmein",
    "welcome",
    "admin",
    "changeme",
    "devvault",
    "keepr",
    "secret",
    "masterkey",
];

fn is_cyclic_sequential_run(password: &str) -> bool {
    let bytes = password.as_bytes();
    if bytes.len() < 2 || !bytes.iter().all(|b| b.is_ascii()) {
        return false;
    }
    let asc = bytes.windows(2).all(|w| {
        let (a, b) = (w[0], w[1]);
        b as i16 - a as i16 == 1 || (a == b'9' && b == b'0')
    });
    let desc = bytes.windows(2).all(|w| {
        let (a, b) = (w[0], w[1]);
        b as i16 - a as i16 == -1 || (a == b'0' && b == b'9')
    });
    asc || desc
}

/// Validates minimum master password length and rejects trivial repeated, sequential, or common passwords.
pub fn validate_master_password_strength(password: &str) -> VaultResult<()> {
    let char_len = password.chars().count();
    if char_len < MIN_MASTER_PASSWORD_LEN {
        return Err(VaultError::Storage(format!(
            "Master password must be at least {} characters (got {})",
            MIN_MASTER_PASSWORD_LEN, char_len
        )));
    }

    if password.trim().chars().count() < 8 {
        return Err(VaultError::Storage(
            "Master password cannot consist mainly of whitespace".into(),
        ));
    }

    let mut unique_chars: Vec<char> = password.chars().filter(|c| !c.is_whitespace()).collect();
    unique_chars.sort_unstable();
    unique_chars.dedup();
    if unique_chars.len() < 4 {
        return Err(VaultError::Storage(
            "Master password is too weak; use at least 4 distinct characters".into(),
        ));
    }

    if is_cyclic_sequential_run(password) {
        return Err(VaultError::Storage(
            "Master password cannot be a simple sequential run".into(),
        ));
    }

    let stripped_core: String = password
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let alpha_prefix = stripped_core.trim_end_matches(|c: char| c.is_ascii_digit());
    if COMMON_WEAK_PASSWORDS.contains(&alpha_prefix) {
        return Err(VaultError::Storage(
            "Master password uses a common weak word; choose a stronger passphrase".into(),
        ));
    }

    Ok(())
}

/// Applies Keepr host credential filtering and injects allowed variables into `cmd`.
/// decrypted project variables into child process environment memory.
pub fn apply_injected_process_env(
    cmd: &mut std::process::Command,
    vars: &[(String, SecretString)],
) -> usize {
    for host_var in KEEPR_HOST_CREDENTIAL_ENV_VARS {
        cmd.env_remove(host_var);
    }
    let mut injected = 0usize;
    for (key, value) in vars {
        if is_reserved_env_key(key) {
            continue;
        }
        cmd.env(key, value.expose_secret());
        injected += 1;
    }
    injected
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

        let payload = vault.to_payload_bytes().unwrap();
        let restored = Vault::from_payload_bytes(&payload).unwrap();
        assert_eq!(restored.id, vault.id);

        assert!(restored
            .get_project_by_name("my-service")
            .unwrap()
            .get_environment_variables("development")
            .is_some());

        let mut mutable = restored;
        assert!(mutable
            .rename_project("my-service", "renamed-service", 1005)
            .is_ok());
        assert!(mutable.get_project_by_name("my-service").is_none());
        let renamed = mutable.get_project_by_name_mut("renamed-service").unwrap();
        assert!(renamed.ensure_environment("qa", 1006).unwrap());
        assert!(!renamed.ensure_environment("qa", 1006).unwrap());
        assert!(renamed.remove_environment("qa", 1007));
    }

    #[test]
    fn test_reserved_env_keys_and_shell_detection() {
        for blocked in [
            "PATH",
            "path",
            "ComSpec",
            "NODE_OPTIONS",
            "LD_PRELOAD",
            "PSModulePath",
            "KEEPR_PASSWORD",
            "keepr_key_file",
            "DEVVAULT_PATH",
        ] {
            assert!(is_reserved_env_key(blocked), "expected reserved: {blocked}");
            assert!(
                validate_env_key(blocked).is_err(),
                "expected rejection: {blocked}"
            );
        }

        for allowed in ["API_KEY", "DATABASE_URL", "NODE_ENV", "RUST_LOG", "PORT"] {
            assert!(!is_reserved_env_key(allowed));
            assert!(validate_env_key(allowed).is_ok());
        }

        let mut cmd = std::process::Command::new("cmd");
        let vars = vec![
            ("PATH".into(), SecretString::from("C:\\evil")),
            ("KEEPR_KEY_FILE".into(), SecretString::from("secret.key")),
            ("API_KEY".into(), SecretString::from("ok")),
        ];
        assert_eq!(apply_injected_process_env(&mut cmd, &vars), 1);

        assert!(is_interactive_shell_invocation(
            std::path::Path::new("powershell.exe"),
            &[]
        ));
        assert!(is_interactive_shell_invocation(
            std::path::Path::new("powershell.exe"),
            &["-NoExit".into(), "-Command".into(), "echo hi".into()]
        ));
        assert!(!is_interactive_shell_invocation(
            std::path::Path::new("powershell.exe"),
            &["-Command".into(), "echo hi".into()]
        ));
        assert!(is_interactive_shell_invocation(
            std::path::Path::new("cmd.exe"),
            &[]
        ));
        assert!(!is_interactive_shell_invocation(
            std::path::Path::new("cmd.exe"),
            &["/c".into(), "echo READY".into()]
        ));
        assert!(!is_interactive_shell_invocation(
            std::path::Path::new("npm.cmd"),
            &["run".into(), "dev".into()]
        ));
    }

    #[test]
    fn test_master_password_strength_policy() {
        for weak in [
            "short",
            "            ",
            "aaaaaaaaaaaa",
            "abababababab",
            "123456789012",
            "abcdefghijkl",
            "zyxwvutsrqpo",
            "Password1234",
            "Keepr1234567",
            "devvault2026",
        ] {
            assert!(
                validate_master_password_strength(weak).is_err(),
                "expected weak password rejection: {weak}"
            );
        }

        for strong in [
            "CorrectHorseBattery!99",
            "blue river cedar lamp",
            "Keepr!ProdVault#2026",
        ] {
            assert!(
                validate_master_password_strength(strong).is_ok(),
                "expected strong password acceptance: {strong}"
            );
        }
    }
}
