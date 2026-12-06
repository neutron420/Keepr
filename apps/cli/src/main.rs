//! Keepr CLI — Local-First Developer Secrets Vault
//!
//! Zero-cloud, cryptographically sealed vault accessible only to the current OS user.
//! Shares the same vault file and crypto format as the Keepr Desktop app.

use clap::{Args, Parser, Subcommand};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use vault_common::{SecretString, VaultError, VaultResult};
use vault_core::env_parser::EnvParser;
use vault_core::format::{EnvelopeHeader, VaultHeader};
use vault_core::lifecycle::Lifecycle;
use vault_core::models::{Project, Vault};
use vault_crypto::DataEncryptionKey;
use vault_storage::StorageEngine;
use zeroize::Zeroizing;

// ─── Constants ───────────────────────────────────────────────────────────────

const MIN_PASSWORD_LEN: usize = 12;
const BRAND: &str = "Keepr";

// ─── ANSI helpers (Windows 10+ Virtual Terminal) ─────────────────────────────

mod style {
    pub const RESET: &str = "\x1b[0m";
    pub const BOLD: &str = "\x1b[1m";
    pub const DIM: &str = "\x1b[2m";
    pub const GREEN: &str = "\x1b[32m";
    pub const YELLOW: &str = "\x1b[33m";
    pub const RED: &str = "\x1b[31m";
    pub const CYAN: &str = "\x1b[36m";
    pub const MAGENTA: &str = "\x1b[35m";

    /// Enable ANSI virtual-terminal processing on Windows 10+ stdout and stderr.
    #[cfg(windows)]
    pub fn enable_ansi() {
        use std::os::windows::io::AsRawHandle;
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

        unsafe {
            extern "system" {
                fn GetConsoleMode(h: *mut std::ffi::c_void, m: *mut u32) -> i32;
                fn SetConsoleMode(h: *mut std::ffi::c_void, m: u32) -> i32;
            }
            for handle in [
                std::io::stdout().as_raw_handle(),
                std::io::stderr().as_raw_handle(),
            ] {
                let mut mode: u32 = 0;
                if GetConsoleMode(handle, &mut mode) != 0 {
                    let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
                }
            }
        }
    }

    #[cfg(not(windows))]
    pub fn enable_ansi() {}
}

// ─── CLI definition ─────────────────────────────────────────────────────────

#[derive(Args, Debug, Clone)]
struct ProjectArg {
    /// Project name
    #[arg(value_name = "PROJECT", required_unless_present = "project_flag")]
    project_pos: Option<String>,
    /// Project name (explicit flag alternative to positional <PROJECT>)
    #[arg(long = "project", value_name = "NAME", conflicts_with = "project_pos")]
    project_flag: Option<String>,
}

impl ProjectArg {
    fn resolve(self) -> String {
        self.project_flag
            .or(self.project_pos)
            .expect("clap ensures either positional or --project is provided")
    }
}

#[derive(Parser, Debug)]
#[command(name = "vault")]
#[command(author = "Keepr Security Team")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(about = "Keepr — Local-First Developer Secrets Vault")]
#[command(
    long_about = "Keepr is a zero-cloud, cryptographically sealed vault for developer secrets.\n\
    All data stays on your machine, encrypted with XChaCha20-Poly1305 + Argon2id.\n\
    File access is locked to the current OS user via Windows DACLs."
)]
#[command(
    after_help = "\x1b[2mVault location: %APPDATA%\\Keepr\\vault.devvault  (override with --vault-file or $KEEPR_PATH)\x1b[0m"
)]
struct Cli {
    /// Path to vault file (overrides default and $KEEPR_PATH)
    #[arg(short, long, global = true, env = "KEEPR_PATH")]
    vault_file: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Initialize a new encrypted vault container
    #[command(alias = "init")]
    Setup {
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file for two-factor vault protection
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Show vault status and metadata
    Status,

    /// List all projects in the vault
    Projects {
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// List variables in a project environment
    List {
        #[command(flatten)]
        project: ProjectArg,
        /// Environment name (development, staging, production)
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
        /// Reveal secret values instead of masking them
        #[arg(long, default_value_t = false)]
        reveal: bool,
    },

    /// Retrieve a single secret value (outputs raw value for piping)
    Get {
        /// Project name when not passed positionally
        #[arg(long = "project", value_name = "NAME")]
        project_flag: Option<String>,
        /// `<PROJECT> <KEY>` (or `<KEY>` when `--project` is passed)
        #[arg(required = true, num_args = 1..=2, value_name = "PROJECT KEY")]
        args: Vec<String>,
        /// Environment name
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Set or update a secret variable in a project
    Set {
        /// Project name when not passed positionally
        #[arg(long = "project", value_name = "NAME")]
        project_flag: Option<String>,
        /// `<PROJECT> <KEY> <VALUE>` (or `<KEY> <VALUE>` when `--project` is passed)
        #[arg(required = true, num_args = 2..=3, value_name = "PROJECT KEY VALUE")]
        args: Vec<String>,
        /// Environment name
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Delete a variable from a project environment
    Delete {
        /// Project name when not passed positionally
        #[arg(long = "project", value_name = "NAME")]
        project_flag: Option<String>,
        /// `<PROJECT> <KEY>` (or `<KEY>` when `--project` is passed)
        #[arg(required = true, num_args = 1..=2, value_name = "PROJECT KEY")]
        args: Vec<String>,
        /// Environment name
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Import a .env file into a project
    Import {
        /// Project name when not passed positionally
        #[arg(long = "project", value_name = "NAME")]
        project_flag: Option<String>,
        /// `<PROJECT> <FILE>` (or `<FILE>` when `--project` is passed)
        #[arg(required = true, num_args = 1..=2, value_name = "PROJECT FILE")]
        args: Vec<String>,
        /// Environment name
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Export project environment variables to stdout in .env format
    Export {
        #[command(flatten)]
        project: ProjectArg,
        /// Environment name
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Create a private encrypted backup copy of the vault
    Backup {
        /// Destination path for the backup file
        dest: PathBuf,
    },

    /// Verify the cryptographic integrity of the vault file
    Verify {
        /// Inspect the file format without unlocking the vault
        #[arg(long, conflicts_with = "key_file")]
        structure_only: bool,
        /// Key file for vaults protected by a second factor
        #[arg(short, long)]
        key_file: Option<PathBuf>,
    },

    /// Spawn a child command with injected project environment variables
    Run {
        #[command(flatten)]
        project: ProjectArg,
        /// Environment name
        #[arg(short, long, default_value = "development")]
        env: String,
        /// Master password (prompted securely if omitted)
        #[arg(short, long)]
        password: Option<String>,
        /// Optional key-file
        #[arg(short, long)]
        key_file: Option<PathBuf>,
        /// Command and arguments to execute
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Resolve `<PROJECT>` plus trailing arguments whether `--project` or positional form is used.
fn resolve_project_and_tail(
    project_flag: Option<String>,
    mut args: Vec<String>,
    expected_tail: usize,
    usage_hint: &str,
) -> VaultResult<(String, Vec<String>)> {
    match project_flag {
        Some(proj) => {
            if args.len() != expected_tail {
                return Err(VaultError::Storage(format!(
                    "Expected {} argument(s) with --project ({})",
                    expected_tail, usage_hint
                )));
            }
            Ok((proj, args))
        }
        None => {
            if args.len() != expected_tail + 1 {
                return Err(VaultError::Storage(format!(
                    "Expected <PROJECT> followed by {} argument(s) ({})",
                    expected_tail, usage_hint
                )));
            }
            let proj = args.remove(0);
            Ok((proj, args))
        }
    }
}

/// Resolve the vault file path: `--vault-file` flag > `$KEEPR_PATH` > `%APPDATA%\Keepr\vault.devvault`.
fn get_default_vault_path() -> PathBuf {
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
    let keepr_path = PathBuf::from(&app_data).join("Keepr").join("vault.devvault");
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

/// Current UNIX epoch seconds.
fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Read optional key-file bytes into a zeroizing buffer.
fn read_key_file(path: Option<&Path>) -> VaultResult<Option<Zeroizing<Vec<u8>>>> {
    match path {
        Some(p) => {
            let bytes = fs::read(p).map_err(|e| {
                VaultError::Storage(format!("Failed to read key file at {:?}: {}", p, e))
            })?;
            Ok(Some(Zeroizing::new(bytes)))
        }
        None => Ok(None),
    }
}

/// Load and unlock the vault container while zeroizing transient credential buffers.
fn unlock_vault(
    engine: &StorageEngine,
    password: Option<String>,
    key_file: Option<&Path>,
) -> VaultResult<(EnvelopeHeader, VaultHeader, DataEncryptionKey, Vault)> {
    let pwd = Zeroizing::new(password.unwrap_or_else(prompt_password));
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

/// Prompt for master password interactively or via `$KEEPR_PASSWORD` env var.
fn prompt_password() -> String {
    if let Ok(pwd) = env::var("KEEPR_PASSWORD") {
        return pwd;
    }
    if let Ok(pwd) = env::var("DEVVAULT_PASSWORD") {
        return pwd;
    }
    eprint!("{}Master Password:{} ", style::BOLD, style::RESET);
    rpassword::read_password().unwrap_or_default()
}

/// Prompt for password with confirmation (for setup).
fn prompt_password_confirmed() -> String {
    eprint!(
        "{}Choose Master Password (min {} chars):{} ",
        style::BOLD,
        MIN_PASSWORD_LEN,
        style::RESET
    );
    let pwd = rpassword::read_password().unwrap_or_default();

    eprint!("{}Confirm Master Password:{} ", style::BOLD, style::RESET);
    let confirm = rpassword::read_password().unwrap_or_default();

    if pwd != confirm {
        eprintln!(
            "\n{}{}error:{} Passwords do not match",
            style::BOLD,
            style::RED,
            style::RESET
        );
        std::process::exit(1);
    }
    pwd
}

/// Print a success message with green checkmark.
fn print_ok(msg: &str) {
    eprintln!("{}{}  ✓{} {}", style::BOLD, style::GREEN, style::RESET, msg);
}

/// Print an error message with red cross.
fn print_err(msg: &str) {
    eprintln!("{}{}  ✗{} {}", style::BOLD, style::RED, style::RESET, msg);
}

/// Print a labeled key-value pair to stdout.
fn print_field(label: &str, value: &str) {
    println!("  {}{:<20}{} {}", style::DIM, label, style::RESET, value);
}

/// Format a unix timestamp into a human-readable date-time string.
fn format_timestamp(epoch: u64) -> String {
    let secs = epoch as i64;
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + (if mp < 10 { 3 } else { -9 });
    let y = if m <= 2 { y + 1 } else { y };

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        y, m, d, hours, minutes, seconds
    )
}

/// Format byte count human-readably.
fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

// ─── Main ────────────────────────────────────────────────────────────────────

fn main() -> Result<(), Box<dyn std::error::Error>> {
    style::enable_ansi();

    let cli = Cli::parse();
    let vault_path = cli.vault_file.unwrap_or_else(get_default_vault_path);
    let engine = StorageEngine::new(&vault_path);

    match cli.command {
        Commands::Setup { password, key_file } => {
            let _writer = engine.lock_writer()?;
            if engine.exists() {
                print_err(&format!("Vault already exists at {:?}", vault_path));
                eprintln!(
                    "  {}Use a different --vault-file path to create a second vault.{}",
                    style::DIM,
                    style::RESET
                );
                std::process::exit(1);
            }

            eprintln!(
                "\n{}{}  {} Vault Setup{}",
                style::BOLD,
                style::CYAN,
                BRAND,
                style::RESET
            );
            eprintln!(
                "  {}Your vault will be encrypted with XChaCha20-Poly1305 + Argon2id.{}",
                style::DIM,
                style::RESET
            );
            eprintln!(
                "  {}Windows file permissions grant access to the owner and SYSTEM.{}\n",
                style::DIM,
                style::RESET
            );

            let pwd = Zeroizing::new(match password {
                Some(p) => p,
                None => prompt_password_confirmed(),
            });

            if pwd.len() < MIN_PASSWORD_LEN {
                print_err(&format!(
                    "Master password must be at least {} characters (got {})",
                    MIN_PASSWORD_LEN,
                    pwd.len()
                ));
                std::process::exit(1);
            }

            let kf_bytes = read_key_file(key_file.as_deref())?;
            let now = now_epoch_secs();

            let (vid, header, _dek, rec_secret, ciphertext) = Lifecycle::initialize_vault(
                &pwd,
                kf_bytes.as_deref().map(|v| v.as_slice()),
                now,
            )?;

            engine.commit_atomic(&vid, &header, &ciphertext)?;

            eprintln!();
            print_ok(&format!("Vault initialized at {:?}", vault_path));
            if key_file.is_some() {
                print_ok("Key-file enrolled as second factor");
            }

            eprintln!(
                "\n  {}{}┌─────────────────────────────────────────────────────────────┐{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}│  EMERGENCY RECOVERY CODE — STORE THIS SAFELY OFFLINE       │{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}├─────────────────────────────────────────────────────────────┤{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}│  {}{}{}{}",
                style::BOLD,
                style::YELLOW,
                style::RESET,
                rec_secret.to_formatted_code(),
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}├─────────────────────────────────────────────────────────────┤{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}│  If you lose your password, this is the ONLY way to        │{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}│  recover your secrets. Write it down and store it safely.   │{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!(
                "  {}{}└─────────────────────────────────────────────────────────────┘{}",
                style::BOLD,
                style::YELLOW,
                style::RESET
            );
            eprintln!();
        }

        Commands::Status => {
            println!(
                "\n{}{}  {} Vault Status{}\n",
                style::BOLD,
                style::CYAN,
                BRAND,
                style::RESET
            );

            if !engine.exists() {
                print_field(
                    "State",
                    &format!("{}Not Initialized{}", style::YELLOW, style::RESET),
                );
                print_field("Path", &format!("{:?}", vault_path));
                println!(
                    "\n  {}Run `vault setup` to create a new vault.{}\n",
                    style::DIM,
                    style::RESET
                );
                return Ok(());
            }

            match engine.load() {
                Ok((env, header, payload)) => {
                    let file_size = fs::metadata(&vault_path)
                        .map(|m| m.len() as usize)
                        .unwrap_or(0);

                    print_field(
                        "State",
                        &format!("{}● Initialized{}", style::GREEN, style::RESET),
                    );
                    print_field("Path", &format!("{:?}", vault_path));
                    print_field("Vault ID", &env.vault_id.to_string());
                    print_field("Format", &format!("DEVV v{}", env.format_version));
                    print_field("Generation", &header.generation.to_string());
                    print_field("Created", &format_timestamp(header.created_at));
                    print_field("Updated", &format_timestamp(header.updated_at));
                    print_field("File Size", &format_bytes(file_size));
                    print_field(
                        "Payload",
                        &format!("{} (encrypted)", format_bytes(payload.len())),
                    );
                    print_field(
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
                    print_field("Windows Hello", &wh_status);
                    print_field("File structure", "Valid");
                }
                Err(e) => {
                    print_field(
                        "State",
                        &format!("{}✗ CORRUPTED{}", style::RED, style::RESET),
                    );
                    print_field("Path", &format!("{:?}", vault_path));
                    print_field("Error", &e.to_string());
                    std::process::exit(1);
                }
            }
            println!();
        }

        Commands::Projects { password, key_file } => {
            let (_env, _header, _dek, vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let projects: Vec<&Project> = {
                let mut v: Vec<_> = vault.projects.values().collect();
                v.sort_by_key(|p| &p.name);
                v
            };

            if projects.is_empty() {
                println!(
                    "\n  {}No projects yet. Use `vault set <project> <key> <value>` to create one.{}\n",
                    style::DIM,
                    style::RESET
                );
                return Ok(());
            }

            println!(
                "\n{}{}  Projects{} ({} total)\n",
                style::BOLD,
                style::CYAN,
                style::RESET,
                projects.len()
            );

            for p in &projects {
                let total_vars: usize = p.environments.values().map(|v| v.len()).sum();
                let envs: Vec<String> = p
                    .environments
                    .keys()
                    .filter(|k| !p.environments[k.as_str()].is_empty())
                    .cloned()
                    .collect();

                println!(
                    "  {}{}{:<24}{} {}{} vars{}  {}{}{}",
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

        Commands::List {
            project,
            env,
            password,
            key_file,
            reveal,
        } => {
            let project = project.resolve();
            let (_env, _header, _dek, vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let proj = vault
                .get_project_by_name(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            let vars = proj.get_environment_variables(&env).unwrap_or(&[]);

            println!(
                "\n{}{}  {}{} → {}  ({} variables)\n",
                style::BOLD,
                style::CYAN,
                project,
                style::RESET,
                env,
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
                    "\n  {}Use --reveal to show secret values.{}\n",
                    style::DIM,
                    style::RESET
                );
            } else {
                println!();
            }
        }

        Commands::Get {
            project_flag,
            args,
            env,
            password,
            key_file,
        } => {
            let (project, mut tail) =
                resolve_project_and_tail(project_flag, args, 1, "vault get <PROJECT> <KEY>")?;
            let key = tail.remove(0);

            let (_env, _header, _dek, vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let proj = vault
                .get_project_by_name(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            let vars = proj.get_environment_variables(&env).unwrap_or(&[]);
            if let Some(v) = vars.iter().find(|item| item.key == key) {
                print!("{}", v.value.expose_secret());
            } else {
                print_err(&format!(
                    "Key '{}' not found in project '{}' [{}]",
                    key, project, env
                ));
                std::process::exit(1);
            }
        }

        Commands::Set {
            project_flag,
            args,
            env,
            password,
            key_file,
        } => {
            let (project, mut tail) = resolve_project_and_tail(
                project_flag,
                args,
                2,
                "vault set <PROJECT> <KEY> <VALUE>",
            )?;
            let key = tail.remove(0);
            let value = tail.remove(0);

            let _writer = engine.lock_writer()?;
            let (v_env, mut header, dek, mut vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let now = now_epoch_secs();
            let created_project = if vault.get_project_by_name(&project).is_none() {
                let new_proj = Project::new(&project, None, now)?;
                vault.add_project(new_proj)?;
                true
            } else {
                false
            };

            let proj = vault.get_project_by_name_mut(&project).unwrap();
            proj.set_variable(&env, &key, SecretString::from(value), true, None, now)?;

            let p_ciphertext =
                Lifecycle::seal_payload_v2(&mut header, &v_env.vault_id, &dek, &vault, now)?;
            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;

            if created_project {
                print_ok(&format!("Created project '{}'", project));
            }
            print_ok(&format!(
                "Set '{}{}{}' in {}{}{} [{}]",
                style::BOLD,
                key,
                style::RESET,
                style::MAGENTA,
                project,
                style::RESET,
                env
            ));
        }

        Commands::Delete {
            project_flag,
            args,
            env,
            password,
            key_file,
        } => {
            let (project, mut tail) =
                resolve_project_and_tail(project_flag, args, 1, "vault delete <PROJECT> <KEY>")?;
            let key = tail.remove(0);

            let _writer = engine.lock_writer()?;
            let (v_env, mut header, dek, mut vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let now = now_epoch_secs();
            let proj = vault
                .get_project_by_name_mut(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            if !proj.remove_variable(&env, &key, now)? {
                print_err(&format!(
                    "Key '{}' not found in project '{}' [{}]",
                    key, project, env
                ));
                std::process::exit(1);
            }

            let p_ciphertext =
                Lifecycle::seal_payload_v2(&mut header, &v_env.vault_id, &dek, &vault, now)?;
            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;
            print_ok(&format!(
                "Deleted '{}' from {}{}{} [{}]",
                key,
                style::MAGENTA,
                project,
                style::RESET,
                env
            ));
        }

        Commands::Import {
            project_flag,
            args,
            env,
            password,
            key_file,
        } => {
            let (project, mut tail) =
                resolve_project_and_tail(project_flag, args, 1, "vault import <PROJECT> <FILE>")?;
            let file = PathBuf::from(tail.remove(0));

            let content = fs::read_to_string(&file).map_err(|e| {
                VaultError::Storage(format!("Failed to read file {:?}: {}", file, e))
            })?;
            let parsed_vars = EnvParser::parse(&content)?;

            let _writer = engine.lock_writer()?;
            let (v_env, mut header, dek, mut vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let now = now_epoch_secs();
            let created_project = if vault.get_project_by_name(&project).is_none() {
                let new_proj = Project::new(&project, None, now)?;
                vault.add_project(new_proj)?;
                true
            } else {
                false
            };

            let count = parsed_vars.len();
            let proj = vault.get_project_by_name_mut(&project).unwrap();
            for (k, v) in parsed_vars {
                proj.set_variable(&env, &k, v, true, None, now)?;
            }

            let p_ciphertext =
                Lifecycle::seal_payload_v2(&mut header, &v_env.vault_id, &dek, &vault, now)?;
            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;

            if created_project {
                print_ok(&format!("Created project '{}'", project));
            }
            print_ok(&format!(
                "Imported {} variables into {}{}{} [{}] from {:?}",
                count,
                style::MAGENTA,
                project,
                style::RESET,
                env,
                file
            ));
        }

        Commands::Export {
            project,
            env,
            password,
            key_file,
        } => {
            let project = project.resolve();
            let (_env, _header, _dek, vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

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
            print_ok(&format!("Encrypted backup created at {:?}", dest));
        }

        Commands::Verify {
            structure_only,
            key_file,
        } => {
            println!(
                "\n{}{}  {} Vault Integrity Check{}\n",
                style::BOLD,
                style::CYAN,
                BRAND,
                style::RESET
            );

            match engine.load() {
                Ok((env, header, payload)) => {
                    print_field(
                        "Envelope",
                        &format!(
                            "{}Valid{} (DEVV v{})",
                            style::GREEN,
                            style::RESET,
                            env.format_version
                        ),
                    );
                    print_field(
                        "Header",
                        &format!(
                            "{}Valid{} (Generation {})",
                            style::GREEN,
                            style::RESET,
                            header.generation
                        ),
                    );
                    print_field("Encrypted payload", &format_bytes(payload.len()));
                    if structure_only {
                        print_ok("File structure valid. Payload authentication skipped.");
                    } else {
                        let key = read_key_file(key_file.as_deref())?;
                        let pwd = Zeroizing::new(prompt_password());
                        Lifecycle::unlock_with_password(
                            &header,
                            &env.vault_id,
                            env.format_version,
                            &pwd,
                            key.as_deref().map(|v| v.as_slice()),
                            &payload,
                        )?;
                        print_ok("Encrypted payload authenticated");
                    }
                }
                Err(e) => {
                    print_err(&format!("Integrity check FAILED: {}", e));
                    std::process::exit(1);
                }
            }
            eprintln!();
        }

        Commands::Run {
            project,
            env,
            password,
            key_file,
            command,
        } => {
            let project = project.resolve();
            let (v_env, _header, dek, vault) =
                unlock_vault(&engine, password, key_file.as_deref())?;

            let mut session = vault_session::SessionManager::default();
            session.unlock(v_env.vault_id, dek, vault)?;

            let vars = session.get_process_environment(&project, &env)?;
            let var_count = vars.len();

            let mut cmd = Command::new(&command[0]);
            if command.len() > 1 {
                cmd.args(&command[1..]);
            }

            // Command inherits the parent environment. Keep Keepr's own login
            // credentials out of it before overlaying the project's variables.
            cmd.env_remove("KEEPR_PASSWORD");
            cmd.env_remove("DEVVAULT_PASSWORD");
            for (key, secret_val) in vars {
                cmd.env(&key, secret_val.expose_secret());
            }

            // Lock and zeroize session before entering child process wait loop
            session.lock();

            eprintln!(
                "{}{}  ▶{} Injecting {} secrets from {}{}{} [{}] → {}{}",
                style::BOLD,
                style::GREEN,
                style::RESET,
                var_count,
                style::MAGENTA,
                project,
                style::RESET,
                env,
                command.join(" "),
                style::RESET,
            );

            cmd.stdin(Stdio::inherit());
            cmd.stdout(Stdio::inherit());
            cmd.stderr(Stdio::inherit());

            let mut child = cmd.spawn().map_err(|e| {
                VaultError::Storage(format!("Failed to execute command '{:?}': {}", command, e))
            })?;

            let status = child.wait()?;
            std::process::exit(status.code().unwrap_or(1));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_run_with_positional_and_project_flag() {
        let positional =
            Cli::try_parse_from(["vault", "run", "keepr-api", "--", "npm", "run", "dev"]).unwrap();
        match positional.command {
            Commands::Run {
                project,
                env,
                command,
                ..
            } => {
                assert_eq!(project.resolve(), "keepr-api");
                assert_eq!(env, "development");
                assert_eq!(command, vec!["npm", "run", "dev"]);
            }
            other => panic!("unexpected command: {:?}", other),
        }

        let flagged = Cli::try_parse_from([
            "vault",
            "run",
            "--project",
            "keepr-api",
            "--env",
            "production",
            "--",
            "npm",
            "run",
            "dev",
        ])
        .unwrap();
        match flagged.command {
            Commands::Run {
                project,
                env,
                command,
                ..
            } => {
                assert_eq!(project.resolve(), "keepr-api");
                assert_eq!(env, "production");
                assert_eq!(command, vec!["npm", "run", "dev"]);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn resolves_project_with_flag_and_positional_tail_args() {
        let (p1, tail1) = resolve_project_and_tail(
            None,
            vec!["app".into(), "KEY".into(), "VAL".into()],
            2,
            "set",
        )
        .unwrap();
        assert_eq!(p1, "app");
        assert_eq!(tail1, vec!["KEY", "VAL"]);

        let (p2, tail2) = resolve_project_and_tail(
            Some("app".into()),
            vec!["KEY".into(), "VAL".into()],
            2,
            "set",
        )
        .unwrap();
        assert_eq!(p2, "app");
        assert_eq!(tail2, vec!["KEY", "VAL"]);

        assert!(resolve_project_and_tail(Some("app".into()), vec!["ONLY_KEY".into()], 2, "set").is_err());
        assert!(resolve_project_and_tail(None, vec!["ONLY_PROJECT".into()], 2, "set").is_err());
    }

    #[test]
    fn parses_list_export_set_get_variants() {
        assert!(Cli::try_parse_from(["vault", "list", "--project", "api"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "list", "api", "--reveal"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "export", "--project", "api", "-e", "staging"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "set", "--project", "api", "DB", "pg://1"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "get", "api", "DB"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "run"]).is_err());
    }

    #[test]
    fn end_to_end_unlock_and_modify_temp_vault() {
        let dir = tempfile::tempdir().unwrap();
        let vault_file = dir.path().join("test.devvault");
        let engine = StorageEngine::new(&vault_file);
        let password = "strong-test-password-123".to_string();

        let (vid, mut header, dek, _, ciphertext) =
            Lifecycle::initialize_vault(&password, None, 100).unwrap();
        engine.commit_atomic(&vid, &header, &ciphertext).unwrap();

        let (env, loaded_header, loaded_dek, mut vault) =
            unlock_vault(&engine, Some(password.clone()), None).unwrap();
        assert_eq!(env.vault_id, vid);
        assert_eq!(loaded_header.generation, header.generation);
        assert_eq!(loaded_dek.as_bytes(), dek.as_bytes());

        let mut proj = Project::new("demo-app", None, 101).unwrap();
        proj.set_variable(
            "development",
            "API_KEY",
            SecretString::from("secret-123"),
            true,
            None,
            101,
        )
        .unwrap();
        vault.add_project(proj).unwrap();

        let updated_ct =
            Lifecycle::seal_payload_v2(&mut header, &vid, &loaded_dek, &vault, 102).unwrap();
        engine.commit_atomic(&vid, &header, &updated_ct).unwrap();

        let (_, _, _, reopened) = unlock_vault(&engine, Some(password), None).unwrap();
        let vars = reopened
            .get_project_by_name("demo-app")
            .unwrap()
            .get_environment_variables("development")
            .unwrap();
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].key, "API_KEY");
        assert_eq!(vars[0].value.expose_secret(), "secret-123");
    }
}
