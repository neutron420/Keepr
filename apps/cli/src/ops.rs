use crate::style;
use crate::{BRAND, MIN_PASSWORD_LEN};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use vault_common::{SecretString, VaultError, VaultResult};
use vault_core::env_parser::EnvParser;
use vault_core::format::{EnvelopeHeader, VaultHeader};
use vault_core::lifecycle::Lifecycle;
use vault_core::models::{Project, Vault};
use vault_crypto::{DataEncryptionKey, RecoverySecret};
use vault_session::SessionManager;
use vault_storage::StorageEngine;
use zeroize::{Zeroize, Zeroizing};

pub fn get_default_vault_path() -> PathBuf {
    if let Ok(path) = env::var("KEEPR_PATH") {
        return PathBuf::from(path);
    }
    if let Ok(path) = env::var("DEVVAULT_PATH") {
        eprintln!(
            "{}{}warning:{} $DEVVAULT_PATH is deprecated, use $KEEPR_PATH instead{}",
            style::BOLD,
            style::YELLOW,
            style::RESET,
            style::RESET
        );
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

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn read_key_file(path: Option<&Path>) -> VaultResult<Option<Zeroizing<Vec<u8>>>> {
    match path {
        Some(p) => {
            if let Ok(Some(warn)) = vault_platform::audit_private_file_acl(p) {
                style::print_warn(&warn);
            }
            let bytes = fs::read(p).map_err(|e| {
                VaultError::Storage(format!("Failed to read key file at {:?}: {}", p, e))
            })?;
            Ok(Some(Zeroizing::new(bytes)))
        }
        None => Ok(None),
    }
}

pub fn prompt_password() -> Zeroizing<String> {
    if let Ok(pwd) = env::var("KEEPR_PASSWORD") {
        return Zeroizing::new(pwd);
    }
    if let Ok(pwd) = env::var("DEVVAULT_PASSWORD") {
        return Zeroizing::new(pwd);
    }
    prompt_hidden("Master Password: ")
}

pub fn prompt_hidden(label: &str) -> Zeroizing<String> {
    eprint!("{}{}{}", style::BOLD, label, style::RESET);
    let _ = std::io::stderr().flush();
    Zeroizing::new(rpassword::read_password().unwrap_or_default())
}

pub fn prompt_password_confirmed() -> VaultResult<Zeroizing<String>> {
    let label = format!("Choose Master Password (min {} chars): ", MIN_PASSWORD_LEN);
    let pwd = prompt_hidden(&label);
    let confirm = prompt_hidden("Confirm Master Password: ");

    if *pwd != *confirm {
        return Err(VaultError::Storage("Passwords do not match".into()));
    }
    vault_core::validate_master_password_strength(&pwd)?;
    Ok(pwd)
}

pub fn setup_vault(
    engine: &StorageEngine,
    password: Option<String>,
    key_file: Option<&Path>,
) -> VaultResult<(VaultHeader, DataEncryptionKey, RecoverySecret, Vault)> {
    let _writer = engine.lock_writer()?;
    if engine.exists() {
        return Err(VaultError::Storage(format!(
            "Vault already exists at {:?}",
            engine.vault_path()
        )));
    }

    let pwd = match password {
        Some(p) => {
            let z = Zeroizing::new(p);
            vault_core::validate_master_password_strength(&z)?;
            z
        }
        None => prompt_password_confirmed()?,
    };

    let kf_bytes = read_key_file(key_file)?;
    let now = now_epoch_secs();

    let (vid, header, dek, rec_secret, ciphertext) =
        Lifecycle::initialize_vault(&pwd, kf_bytes.as_deref().map(|v| v.as_slice()), now)?;

    engine.commit_atomic(&vid, &header, &ciphertext)?;
    let vault = Vault::new(vid);
    Ok((header, dek, rec_secret, vault))
}

pub fn unlock_vault(
    engine: &StorageEngine,
    password: Option<String>,
    key_file: Option<&Path>,
) -> VaultResult<(EnvelopeHeader, VaultHeader, DataEncryptionKey, Vault)> {
    let pwd = match password {
        Some(p) => Zeroizing::new(p),
        None => prompt_password(),
    };
    let kf_bytes = read_key_file(key_file)?;
    let (env, header, payload) = engine.load()?;
    let (dek, vault) = Lifecycle::unlock_with_password(
        &header,
        &env.vault_id,
        env.format_version,
        &pwd,
        kf_bytes.as_deref().map(|v| v.as_slice()),
        &payload,
    )?;
    Ok((env, header, dek, vault))
}

pub fn unlock_vault_recovery(
    engine: &StorageEngine,
    recovery_code: &str,
) -> VaultResult<(EnvelopeHeader, VaultHeader, DataEncryptionKey, Vault)> {
    let (env, header, payload) = engine.load()?;
    let (dek, vault) = Lifecycle::unlock_with_recovery(
        &header,
        &env.vault_id,
        env.format_version,
        recovery_code.trim(),
        &payload,
    )?;
    Ok((env, header, dek, vault))
}

pub fn reload_session_from_disk(
    engine: &StorageEngine,
    session: &mut SessionManager,
    last_payload_nonce: &mut Option<[u8; 24]>,
) -> VaultResult<(EnvelopeHeader, VaultHeader)> {
    let (env, header, ciphertext) = engine.load()?;
    if *last_payload_nonce != Some(header.payload_nonce) {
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
                "Vault container changed on disk; lock and reopen the session.".into(),
            ));
        }
        *session.vault_mut()? = latest;
        *last_payload_nonce = Some(header.payload_nonce);
    }
    Ok((env, header))
}

pub fn mutate_session_vault<F, R>(
    engine: &StorageEngine,
    session: &mut SessionManager,
    last_payload_nonce: &mut Option<[u8; 24]>,
    mutate: F,
) -> VaultResult<R>
where
    F: FnOnce(&mut Vault, u64) -> VaultResult<R>,
{
    let _writer = engine.lock_writer()?;
    *last_payload_nonce = None;
    let (env, mut header) = reload_session_from_disk(engine, session, last_payload_nonce)?;
    let now = now_epoch_secs();
    let result = {
        let vault = session.vault_mut()?;
        mutate(vault, now)?
    };
    let dek = session.dek()?.clone();
    let vault_snapshot = session.vault()?.clone();
    let p_ciphertext =
        Lifecycle::seal_payload_v2(&mut header, &env.vault_id, &dek, &vault_snapshot, now)?;
    engine.commit_atomic(&env.vault_id, &header, &p_ciphertext)?;
    *last_payload_nonce = Some(header.payload_nonce);
    Ok(result)
}

pub fn print_status(engine: &StorageEngine, idle_remaining_secs: Option<u64>) -> VaultResult<()> {
    let vault_path = engine.vault_path();
    println!(
        "\n{}{}  {} Vault Status{}\n",
        style::BOLD,
        style::CYAN,
        BRAND,
        style::RESET
    );

    if !engine.exists() {
        style::print_field(
            "State",
            &format!("{}Not Initialized{}", style::YELLOW, style::RESET),
        );
        style::print_field("Path", &format!("{:?}", vault_path));
        println!(
            "\n  {}Run `vault setup` to create a new vault.{}\n",
            style::DIM,
            style::RESET
        );
        return Ok(());
    }

    match engine.load() {
        Ok((env, header, payload)) => {
            let file_size = fs::metadata(vault_path)
                .map(|m| m.len() as usize)
                .unwrap_or(0);

            style::print_field(
                "State",
                &format!("{}● Initialized{}", style::GREEN, style::RESET),
            );
            if let Some(secs) = idle_remaining_secs {
                style::print_field(
                    "Session",
                    &format!(
                        "{}Unlocked{} (auto-lock in {})",
                        style::GREEN,
                        style::RESET,
                        style::format_countdown(secs)
                    ),
                );
            }
            style::print_field("Path", &format!("{:?}", vault_path));
            style::print_field("Access Control", "Current OS user + SYSTEM (NTFS DACL)");
            style::print_field("Vault ID", &env.vault_id.to_string());
            style::print_field("Format", &format!("DEVV v{}", env.format_version));
            style::print_field("Generation", &header.generation.to_string());
            style::print_field("Created", &style::format_timestamp(header.created_at));
            style::print_field("Updated", &style::format_timestamp(header.updated_at));
            style::print_field("File Size", &style::format_bytes(file_size));
            style::print_field(
                "Payload",
                &format!("{} (encrypted)", style::format_bytes(payload.len())),
            );
            style::print_field(
                "KDF",
                &format!(
                    "Argon2id  mem={} KiB  t={}  p={}",
                    header.kdf_params.memory_kib,
                    header.kdf_params.iterations,
                    header.kdf_params.parallelism
                ),
            );
            let wh_status = if header.windows_hello_slot.is_some() {
                format!("{}Enrolled{}", style::GREEN, style::RESET)
            } else {
                format!("{}Not enrolled{}", style::DIM, style::RESET)
            };
            style::print_field("Windows Hello", &wh_status);
            style::print_field("File structure", "Valid");
            println!();
            Ok(())
        }
        Err(e) => {
            style::print_field(
                "State",
                &format!("{}✗ CORRUPTED{}", style::RED, style::RESET),
            );
            style::print_field("Path", &format!("{:?}", vault_path));
            style::print_field("Error", &e.to_string());
            println!();
            Err(e)
        }
    }
}

pub fn sorted_projects(vault: &Vault) -> Vec<&Project> {
    let mut list: Vec<&Project> = vault.projects.values().collect();
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

pub fn print_projects(vault: &Vault, active_project: Option<&str>) {
    let projects = sorted_projects(vault);
    if projects.is_empty() {
        println!(
            "\n  {}No projects yet. Run `create <name>` or `set <project> <KEY>` to add one.{}\n",
            style::DIM,
            style::RESET
        );
        return;
    }

    println!(
        "\n{}{}  Projects{} ({} total)\n",
        style::BOLD,
        style::CYAN,
        style::RESET,
        projects.len()
    );

    for (idx, p) in projects.iter().enumerate() {
        let total_vars: usize = p.environments.values().map(|v| v.len()).sum();
        let mut envs: Vec<String> = p
            .environments
            .keys()
            .filter(|k| !p.environments[k.as_str()].is_empty())
            .cloned()
            .collect();
        envs.sort();

        let is_active = active_project == Some(p.name.as_str());
        let marker = if is_active {
            format!("{}●{}", style::GREEN, style::RESET)
        } else {
            format!("{} {}", style::DIM, style::RESET)
        };

        println!(
            "  {} {}{:>2}.{} {}{}{:<24}{} {}{:>3} vars{}  {}{}{}",
            marker,
            style::DIM,
            idx + 1,
            style::RESET,
            style::BOLD,
            style::MAGENTA,
            p.name,
            style::RESET,
            style::DIM,
            total_vars,
            style::RESET,
            style::DIM,
            if envs.is_empty() {
                String::new()
            } else {
                format!("[{}]", envs.join(", "))
            },
            style::RESET,
        );
    }
    println!();
}

pub fn print_variables(
    vault: &Vault,
    project: &str,
    env_name: &str,
    reveal: bool,
) -> VaultResult<()> {
    let proj = vault
        .get_project_by_name(project)
        .ok_or_else(|| VaultError::ProjectNotFound(project.to_string()))?;

    let vars = proj.get_environment_variables(env_name).unwrap_or(&[]);

    println!(
        "\n{}{}  {}{} → {}  ({} variables)\n",
        style::BOLD,
        style::CYAN,
        project,
        style::RESET,
        env_name,
        vars.len()
    );

    if vars.is_empty() {
        println!(
            "  {}No variables in this environment.{}\n",
            style::DIM,
            style::RESET
        );
        return Ok(());
    }

    let max_key_len = vars.iter().map(|v| v.key.len()).max().unwrap_or(0);

    for v in vars {
        let display_val = if reveal || !v.is_secret {
            v.value.expose_secret().to_string()
        } else {
            format!("{}••••••••{}", style::DIM, style::RESET)
        };

        println!(
            "  {}{:<width$}{}  =  {}",
            style::BOLD,
            v.key,
            style::RESET,
            display_val,
            width = max_key_len
        );
    }

    if !reveal {
        println!(
            "\n  {}Use `--reveal` (or `-r`) to show secret values.{}\n",
            style::DIM,
            style::RESET
        );
    } else {
        println!();
    }
    Ok(())
}

pub fn upsert_variable_with_category(
    vault: &mut Vault,
    project: &str,
    env_name: &str,
    key: &str,
    value: SecretString,
    meta: (bool, Option<String>),
    now: u64,
) -> VaultResult<bool> {
    let (is_secret, category) = meta;
    let created_project = if vault.get_project_by_name(project).is_none() {
        let new_proj = Project::new(project, None, now)?;
        vault.add_project(new_proj)?;
        true
    } else {
        false
    };

    let proj = vault.get_project_by_name_mut(project).unwrap();
    proj.set_variable(env_name, key, value, is_secret, category, now)?;
    Ok(created_project)
}

pub fn import_env_into_vault(
    vault: &mut Vault,
    project: &str,
    env_name: &str,
    content: &str,
    now: u64,
) -> VaultResult<(bool, usize)> {
    let parsed_vars = EnvParser::parse(content)?;
    let created_project = if vault.get_project_by_name(project).is_none() {
        let new_proj = Project::new(project, None, now)?;
        vault.add_project(new_proj)?;
        true
    } else {
        false
    };

    let count = parsed_vars.len();
    let proj = vault.get_project_by_name_mut(project).unwrap();
    for (k, v) in parsed_vars {
        proj.set_variable(env_name, &k, v, true, None, now)?;
    }
    Ok((created_project, count))
}

pub fn export_env_string(
    vault: &Vault,
    project: &str,
    env_name: &str,
) -> VaultResult<Zeroizing<String>> {
    let proj = vault
        .get_project_by_name(project)
        .ok_or_else(|| VaultError::ProjectNotFound(project.to_string()))?;

    let vars = proj.get_environment_variables(env_name).unwrap_or(&[]);
    let list: Vec<(String, SecretString)> = vars
        .iter()
        .map(|v| (v.key.clone(), v.value.clone()))
        .collect();
    Ok(Zeroizing::new(EnvParser::serialize(&list)))
}

pub fn write_private_export_file(path: &Path, content: &str) -> VaultResult<()> {
    vault_platform::write_private_file_atomic(path, content.as_bytes(), false)
}

pub fn export_env_to_private_file(
    path: &Path,
    project: &str,
    env_name: &str,
    exported: &str,
) -> VaultResult<()> {
    write_private_export_file(path, exported)?;
    style::print_warn(
        "Plaintext .env written to disk (owner-only NTFS ACL); delete it once finished.",
    );
    style::print_ok(&format!(
        "Exported [{} / {}] to {:?} with owner-only permissions",
        project, env_name, path
    ));
    Ok(())
}

pub fn spawn_injected_command(
    project: &str,
    env_name: &str,
    mut vars: Vec<(String, SecretString)>,
    command: &[String],
) -> VaultResult<i32> {
    if command.is_empty() {
        return Err(VaultError::Storage("No command specified to run".into()));
    }

    let resolved = vault_platform::resolve_windows_executable(&command[0]);
    let mut cmd = Command::new(&resolved);
    if command.len() > 1 {
        cmd.args(&command[1..]);
    }

    let var_count = vault_core::apply_injected_process_env(&mut cmd, &vars);
    if vault_core::is_interactive_shell_invocation(&resolved, &command[1..]) {
        style::print_warn(
            "Opening a persistent shell with decrypted secrets in RAM; avoid printing env values and type `exit` when finished.",
        );
    }

    eprintln!(
        "{}{}  ▶{} Injecting {} variables from {}{}{} [{}] → {}",
        style::BOLD,
        style::GREEN,
        style::RESET,
        var_count,
        style::MAGENTA,
        project,
        style::RESET,
        env_name,
        command.join(" "),
    );

    cmd.stdin(Stdio::inherit());
    cmd.stdout(Stdio::inherit());
    cmd.stderr(Stdio::inherit());

    let spawn_res = cmd.spawn();
    for (_, mut secret_val) in vars.drain(..) {
        secret_val.zeroize();
    }
    let mut child = spawn_res.map_err(|e| {
        VaultError::Storage(format!("Failed to execute command '{}': {}", command[0], e))
    })?;

    let status = child.wait()?;
    Ok(status.code().unwrap_or(1))
}

pub fn spawn_injected_shell(
    project: &str,
    env_name: &str,
    vars: Vec<(String, SecretString)>,
) -> VaultResult<i32> {
    let shell_cmd = default_user_shell();
    eprintln!(
        "\n{}{}  Keepr Injected Shell{} - {}{}{} [{}] ({} variables loaded in child RAM)",
        style::BOLD,
        style::CYAN,
        style::RESET,
        style::MAGENTA,
        project,
        style::RESET,
        env_name,
        vars.len()
    );
    eprintln!(
        "  {}No .env files written. Type `exit` to close this shell and discard injected env.{}\n",
        style::DIM,
        style::RESET
    );
    spawn_injected_command(project, env_name, vars, &shell_cmd)
}

#[cfg(windows)]
fn default_user_shell() -> Vec<String> {
    vec!["powershell.exe".into(), "-NoLogo".into()]
}

#[cfg(not(windows))]
fn default_user_shell() -> Vec<String> {
    let sh = env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    vec![sh]
}
