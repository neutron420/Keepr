use clap::{Parser, Subcommand};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use vault_common::{SecretString, VaultError, VaultResult};
use vault_core::env_parser::EnvParser;
use vault_core::lifecycle::Lifecycle;
use vault_core::models::Project;
use vault_storage::StorageEngine;

#[derive(Parser)]
#[command(name = "vault")]
#[command(author = "DevVault Security Team")]
#[command(version = "0.1.0")]
#[command(about = "DevVault: Local-First Developer Secrets Vault", long_about = None)]
struct Cli {
    #[arg(short, long, global = true)]
    vault_file: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new encrypted vault container
    Setup {
        #[arg(short, long)]
        password: Option<String>,
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },
    /// Show vault status and metadata
    Status,
    /// List all projects in the vault
    Projects {
        #[arg(short, long)]
        password: Option<String>,
    },
    /// List variables in a project
    List {
        project: String,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Retrieve a single secret value
    Get {
        project: String,
        key: String,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Set a secret variable in a project
    Set {
        project: String,
        key: String,
        value: String,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Delete a variable from a project
    Delete {
        project: String,
        key: String,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Import a .env file into a project
    Import {
        project: String,
        file: PathBuf,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Export project environment variables to stdout in .env format
    Export {
        project: String,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Create an authenticated encrypted backup copy
    Backup { dest: PathBuf },
    /// Verify the cryptographic integrity of the vault file
    Verify,
    /// Spawn a command with injected project environment variables
    Run {
        project: String,
        #[arg(short, long, default_value = "development")]
        env: String,
        #[arg(short, long)]
        password: Option<String>,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
}

fn get_default_vault_path() -> PathBuf {
    if let Ok(path) = env::var("DEVVAULT_PATH") {
        return PathBuf::from(path);
    }
    let app_data = env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(app_data)
        .join("DevVault")
        .join("vault.devvault")
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_key_file(path: Option<&Path>) -> VaultResult<Option<Vec<u8>>> {
    match path {
        Some(p) => {
            let bytes = fs::read(p).map_err(|e| {
                VaultError::Storage(format!("Failed to read key file at {:?}: {}", p, e))
            })?;
            Ok(Some(bytes))
        }
        None => Ok(None),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let vault_path = cli.vault_file.unwrap_or_else(get_default_vault_path);
    let engine = StorageEngine::new(&vault_path);

    match cli.command {
        Commands::Setup { password, key_file } => {
            if engine.exists() {
                eprintln!("Error: Vault already exists at {:?}", vault_path);
                std::process::exit(1);
            }

            let pwd = password.unwrap_or_else(|| {
                eprint!("Enter Master Password: ");
                rpassword::read_password().unwrap_or_default()
            });

            if pwd.is_empty() {
                eprintln!("Error: Master password cannot be empty");
                std::process::exit(1);
            }

            let kf_bytes = read_key_file(key_file.as_deref())?;
            let now = now_epoch_secs();

            let (vid, header, _dek, rec_secret, ciphertext) =
                Lifecycle::initialize_vault(&pwd, kf_bytes.as_deref(), now)?;

            engine.commit_atomic(&vid, &header, &ciphertext)?;
            let _ = vault_platform::secure_file_permissions(&vault_path);

            println!("Vault successfully initialized at {:?}", vault_path);
            println!("---------------------------------------------------------------");
            println!("EMERGENCY RECOVERY CODE (STORE THIS SAFELY OFFLINE):");
            println!("{}", rec_secret.to_formatted_code());
            println!("---------------------------------------------------------------");
        }

        Commands::Status => {
            if !engine.exists() {
                println!(
                    "Vault Status: Not Initialized (File not found at {:?})",
                    vault_path
                );
                return Ok(());
            }

            match engine.load() {
                Ok((env, header, payload)) => {
                    println!("Vault Status: Initialized");
                    println!("  Vault ID:           {}", env.vault_id);
                    println!("  Format Version:     {}", env.format_version);
                    println!("  Generation:         {}", header.generation);
                    println!("  Encrypted Payload:  {} bytes", payload.len());
                    println!("  KDF Memory:         {} KiB", header.kdf_params.memory_kib);
                    println!("  KDF Iterations:     {}", header.kdf_params.iterations);
                    println!("  Integrity Check:    PASSED");
                }
                Err(e) => {
                    eprintln!("Vault Status: CORRUPTED ({})", e);
                    std::process::exit(1);
                }
            }
        }

        Commands::Projects { password } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (env, header, payload) = engine.load()?;
            let (_dek, vault) =
                Lifecycle::unlock_with_password(&header, &env.vault_id, &pwd, None, &payload)?;

            println!("Projects in Vault ({}):", vault.projects.len());
            for p in vault.projects.values() {
                println!("  - {} (ID: {})", p.name, p.id);
            }
        }

        Commands::List {
            project,
            env,
            password,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (v_env, header, payload) = engine.load()?;
            let (_dek, vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let proj = vault
                .get_project_by_name(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            let vars = proj.get_environment_variables(&env).unwrap_or(&[]);
            println!(
                "Variables in '{}' [{}] ({} items):",
                project,
                env,
                vars.len()
            );
            for v in vars {
                let mask = if v.is_secret {
                    "[MASKED]"
                } else {
                    v.value.expose_secret()
                };
                println!("  {} = {}", v.key, mask);
            }
        }

        Commands::Get {
            project,
            key,
            env,
            password,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (v_env, header, payload) = engine.load()?;
            let (_dek, vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let proj = vault
                .get_project_by_name(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            let vars = proj.get_environment_variables(&env).unwrap_or(&[]);
            if let Some(v) = vars.iter().find(|item| item.key == key) {
                println!("{}", v.value.expose_secret());
            } else {
                eprintln!(
                    "Error: Key '{}' not found in project '{}' [{}]",
                    key, project, env
                );
                std::process::exit(1);
            }
        }

        Commands::Set {
            project,
            key,
            value,
            env,
            password,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (v_env, mut header, payload) = engine.load()?;
            let (dek, mut vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let now = now_epoch_secs();
            if vault.get_project_by_name(&project).is_none() {
                let new_proj = Project::new(&project, None, now)?;
                vault.add_project(new_proj)?;
            }

            let proj = vault.get_project_by_name_mut(&project).unwrap();
            proj.set_variable(&env, &key, SecretString::from(value), true, None, now)?;

            // Re-encrypt payload and commit
            let new_payload_plaintext = vault.to_payload_bytes()?;
            header.payload_len = new_payload_plaintext.len() as u64;
            header.updated_at = now;

            let p_nonce = vault_crypto::generate_nonce();
            header.payload_nonce = p_nonce;
            let p_aad = vault_crypto::payload_aad(
                &v_env.vault_id,
                1,
                header.schema_version,
                header.generation,
            );
            let p_ciphertext = vault_crypto::encrypt_payload_with_nonce(
                &dek,
                &p_nonce,
                &new_payload_plaintext,
                &p_aad,
            )?;

            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;
            println!(
                "Successfully set '{}' in project '{}' [{}]",
                key, project, env
            );
        }

        Commands::Delete {
            project,
            key,
            env,
            password,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (v_env, mut header, payload) = engine.load()?;
            let (dek, mut vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let now = now_epoch_secs();
            let proj = vault
                .get_project_by_name_mut(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            if !proj.remove_variable(&env, &key, now)? {
                eprintln!("Key '{}' not found in project '{}'", key, project);
                std::process::exit(1);
            }

            let new_payload_plaintext = vault.to_payload_bytes()?;
            header.payload_len = new_payload_plaintext.len() as u64;
            header.updated_at = now;

            let p_nonce = vault_crypto::generate_nonce();
            header.payload_nonce = p_nonce;
            let p_aad = vault_crypto::payload_aad(
                &v_env.vault_id,
                1,
                header.schema_version,
                header.generation,
            );
            let p_ciphertext = vault_crypto::encrypt_payload_with_nonce(
                &dek,
                &p_nonce,
                &new_payload_plaintext,
                &p_aad,
            )?;

            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;
            println!(
                "Successfully removed '{}' from project '{}' [{}]",
                key, project, env
            );
        }

        Commands::Import {
            project,
            file,
            env,
            password,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let content = fs::read_to_string(&file).map_err(|e| {
                VaultError::Storage(format!("Failed to read file {:?}: {}", file, e))
            })?;

            let parsed_vars = EnvParser::parse(&content)?;
            let (v_env, mut header, payload) = engine.load()?;
            let (dek, mut vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let now = now_epoch_secs();
            if vault.get_project_by_name(&project).is_none() {
                let new_proj = Project::new(&project, None, now)?;
                vault.add_project(new_proj)?;
            }

            let count = parsed_vars.len();
            let proj = vault.get_project_by_name_mut(&project).unwrap();
            for (k, v) in parsed_vars {
                proj.set_variable(&env, &k, v, true, None, now)?;
            }

            let new_payload_plaintext = vault.to_payload_bytes()?;
            header.payload_len = new_payload_plaintext.len() as u64;
            header.updated_at = now;

            let p_nonce = vault_crypto::generate_nonce();
            header.payload_nonce = p_nonce;
            let p_aad = vault_crypto::payload_aad(
                &v_env.vault_id,
                1,
                header.schema_version,
                header.generation,
            );
            let p_ciphertext = vault_crypto::encrypt_payload_with_nonce(
                &dek,
                &p_nonce,
                &new_payload_plaintext,
                &p_aad,
            )?;

            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;
            println!(
                "Imported {} variables into project '{}' [{}] from {:?}",
                count, project, env, file
            );
        }

        Commands::Export {
            project,
            env,
            password,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (v_env, header, payload) = engine.load()?;
            let (_dek, vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let proj = vault
                .get_project_by_name(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            let vars = proj.get_environment_variables(&env).unwrap_or(&[]);
            let list: Vec<(String, SecretString)> = vars
                .iter()
                .map(|v| (v.key.clone(), v.value.clone()))
                .collect();
            let exported = EnvParser::serialize(&list);
            print!("{}", exported);
        }

        Commands::Backup { dest } => {
            engine.create_backup(&dest)?;
            println!(
                "Authenticated encrypted backup successfully created at {:?}",
                dest
            );
        }

        Commands::Verify => match engine.load() {
            Ok((env, header, payload)) => {
                println!("Vault verification SUCCESS:");
                println!("  Envelope: Valid (DEVV v{})", env.format_version);
                println!("  Header:   Valid (Generation {})", header.generation);
                println!("  Ciphertext: Valid ({} bytes)", payload.len());
            }
            Err(e) => {
                eprintln!("Vault verification FAILED: {}", e);
                std::process::exit(1);
            }
        },

        Commands::Run {
            project,
            env,
            password,
            command,
        } => {
            let pwd = password.unwrap_or_else(prompt_password);
            let (v_env, header, payload) = engine.load()?;
            let (dek, vault) =
                Lifecycle::unlock_with_password(&header, &v_env.vault_id, &pwd, None, &payload)?;

            let mut session = vault_session::SessionManager::default();
            session.unlock(v_env.vault_id, dek, vault);

            let vars = session.get_process_environment(&project, &env)?;

            // Construct child process command with injected environment variables
            let mut cmd = Command::new(&command[0]);
            if command.len() > 1 {
                cmd.args(&command[1..]);
            }

            // Inject all current system environment variables + vault project secrets
            for (k, v) in env::vars() {
                cmd.env(k, v);
            }
            for (key, secret_val) in vars {
                cmd.env(&key, secret_val.expose_secret());
            }

            // Lock and zeroize session before entering wait loop
            session.lock();

            cmd.stdin(Stdio::inherit());
            cmd.stdout(Stdio::inherit());
            cmd.stderr(Stdio::inherit());

            let mut child = cmd.spawn().map_err(|e| {
                VaultError::Storage(format!("Failed to execute command '{:?}': {}", command, e))
            })?;

            let status = child.wait()?;
            std::process::exit(status.code().unwrap_or(0));
        }
    }

    Ok(())
}

fn prompt_password() -> String {
    if let Ok(pwd) = env::var("DEVVAULT_PASSWORD") {
        return pwd;
    }
    eprint!("Enter Master Password: ");
    rpassword::read_password().unwrap_or_default()
}
