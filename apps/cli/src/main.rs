mod interactive;
mod ops;
mod style;

use clap::{Args, CommandFactory, Parser, Subcommand};
use std::io::IsTerminal;
use std::path::PathBuf;
use vault_common::{SecretString, VaultError, VaultResult};
use vault_core::models::Project;
use vault_session::SessionManager;
use vault_storage::StorageEngine;
use zeroize::Zeroizing;

pub const MIN_PASSWORD_LEN: usize = vault_core::MIN_MASTER_PASSWORD_LEN;
pub const BRAND: &str = "Keepr";

#[derive(Args, Debug, Clone)]
struct ProjectArg {
    #[arg(
        value_name = "PROJECT",
        required_unless_present = "project_flag",
        help = "Project name"
    )]
    project_pos: Option<String>,
    #[arg(
        long = "project",
        value_name = "NAME",
        conflicts_with = "project_pos",
        help = "Project name (explicit flag alternative to positional <PROJECT>)"
    )]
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
#[command(about = "Keepr - Local-First Developer Secrets Vault")]
#[command(
    long_about = "Keepr is a zero-cloud, cryptographically sealed vault for developer secrets.\n\
    Run `vault` with no arguments to open the interactive Keepr session.\n\
    All data stays on your machine, encrypted with XChaCha20-Poly1305 + Argon2id."
)]
#[command(
    after_help = "\x1b[2mTip: Type `vault` by itself to launch the interactive CLI workspace.\nVault path: %APPDATA%\\Keepr\\vault.devvault  (override with --vault-file or $KEEPR_PATH)\x1b[0m"
)]
struct Cli {
    #[arg(
        short,
        long,
        global = true,
        env = "KEEPR_PATH",
        help = "Path to vault file (overrides default and $KEEPR_PATH)"
    )]
    vault_file: Option<PathBuf>,

    #[arg(
        short = 'k',
        long,
        global = true,
        help = "Optional key-file when launching interactive mode directly"
    )]
    key_file: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum ProjectSubcommand {
    #[command(about = "List all projects in the vault")]
    List {
        #[arg(short, long)]
        password: Option<String>,
    },
    #[command(about = "Create a new project in the vault")]
    Create {
        #[arg(help = "Project name")]
        name: String,
        #[arg(short, long, help = "Optional description")]
        description: Option<String>,
        #[arg(short, long)]
        password: Option<String>,
    },
    #[command(about = "Delete a project and all its secrets")]
    Delete {
        #[arg(help = "Project name")]
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum Commands {
    #[command(aliases = ["unlock", "interactive"], about = "Open the interactive Keepr CLI session")]
    Shell {
        #[arg(
            help = "Optional project to pre-inject into a child terminal directly (`vault shell <project>`)"
        )]
        project: Option<String>,
        #[arg(
            short,
            long,
            default_value = "development",
            help = "Environment name when opening an injected shell directly"
        )]
        env: String,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Invalidate session info (CLI sessions auto-lock immediately on exit)")]
    Lock,

    #[command(alias = "init", about = "Initialize a new encrypted vault container")]
    Setup {
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Show vault status and metadata")]
    Status,

    #[command(about = "List, create, or delete projects in the vault")]
    Projects {
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
        #[command(subcommand)]
        action: Option<ProjectSubcommand>,
    },

    #[command(about = "List variables in a project environment")]
    List {
        #[command(flatten)]
        project: ProjectArg,
        #[arg(
            short,
            long,
            default_value = "development",
            help = "Environment name (development, staging, production)"
        )]
        env: String,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
        #[arg(
            long,
            default_value_t = false,
            help = "Reveal secret values instead of masking them"
        )]
        reveal: bool,
    },

    #[command(about = "Retrieve a single secret value (outputs raw value for piping)")]
    Get {
        #[arg(
            long = "project",
            value_name = "NAME",
            help = "Project name when not passed positionally"
        )]
        project_flag: Option<String>,
        #[arg(required = true, num_args = 1..=2, value_name = "PROJECT KEY", help = "`<PROJECT> <KEY>` (or `<KEY>` when `--project` is passed)")]
        args: Vec<String>,
        #[arg(short, long, default_value = "development", help = "Environment name")]
        env: String,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Set or update a variable (omit <VALUE> for hidden input prompt)")]
    Set {
        #[arg(
            long = "project",
            value_name = "NAME",
            help = "Project name when not passed positionally"
        )]
        project_flag: Option<String>,
        #[arg(required = true, num_args = 1..=3, value_name = "PROJECT KEY VALUE", help = "`<PROJECT> <KEY> [VALUE]` (or `<KEY> [VALUE]` with `--project`)")]
        args: Vec<String>,
        #[arg(short, long, default_value = "development", help = "Environment name")]
        env: String,
        #[arg(
            long,
            default_value_t = false,
            help = "Store as non-secret configuration instead of masked secret"
        )]
        plain: bool,
        #[arg(short, long, help = "Optional variable category label")]
        category: Option<String>,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Delete a variable from a project environment")]
    Delete {
        #[arg(
            long = "project",
            value_name = "NAME",
            help = "Project name when not passed positionally"
        )]
        project_flag: Option<String>,
        #[arg(required = true, num_args = 1..=2, value_name = "PROJECT KEY", help = "`<PROJECT> <KEY>` (or `<KEY>` when `--project` is passed)")]
        args: Vec<String>,
        #[arg(short, long, default_value = "development", help = "Environment name")]
        env: String,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Import a .env file into a project")]
    Import {
        #[arg(
            long = "project",
            value_name = "NAME",
            help = "Project name when not passed positionally"
        )]
        project_flag: Option<String>,
        #[arg(required = true, num_args = 1..=2, value_name = "PROJECT FILE", help = "`<PROJECT> <FILE>` (or `<FILE>` when `--project` is passed)")]
        args: Vec<String>,
        #[arg(short, long, default_value = "development", help = "Environment name")]
        env: String,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Export project environment variables as .env format")]
    Export {
        #[command(flatten)]
        project: ProjectArg,
        #[arg(short, long, default_value = "development", help = "Environment name")]
        env: String,
        #[arg(
            short,
            long,
            help = "Write privately with owner-only ACL instead of stdout"
        )]
        out: Option<PathBuf>,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
    },

    #[command(about = "Create a private encrypted backup copy of the vault")]
    Backup {
        #[arg(help = "Destination path for the backup file")]
        dest: PathBuf,
    },

    #[command(about = "Verify the cryptographic integrity of the vault file")]
    Verify {
        #[arg(
            long,
            conflicts_with = "key_file",
            help = "Inspect the file format without unlocking the vault"
        )]
        structure_only: bool,
    },

    #[command(about = "Spawn a child command with injected project environment variables")]
    Run {
        #[command(flatten)]
        project: ProjectArg,
        #[arg(short, long, default_value = "development", help = "Environment name")]
        env: String,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
        #[arg(
            last = true,
            required = true,
            help = "Command and arguments to execute"
        )]
        command: Vec<String>,
    },

    #[command(about = "Launch the interactive Keepr terminal interface (Windows)")]
    Tui,

    #[command(about = "Generate a private 32-byte key-file for dual-factor vault encryption")]
    Keygen {
        #[arg(
            value_name = "PATH",
            help = "Destination path for the generated key-file"
        )]
        out: PathBuf,
        #[arg(long, help = "Overwrite an existing key-file")]
        force: bool,
    },

    #[command(
        about = "Generate a high-entropy random secret and optionally store it in the vault"
    )]
    Generate {
        #[arg(
            long,
            default_value_t = 32,
            value_name = "LEN",
            help = "Secret length (16-128)"
        )]
        length: usize,
        #[arg(
            long,
            value_name = "NAME",
            requires = "key",
            help = "Project name when saving generated secret"
        )]
        project: Option<String>,
        #[arg(
            short,
            long,
            default_value = "development",
            help = "Environment name when saving"
        )]
        env: String,
        #[arg(
            long,
            value_name = "KEY",
            requires = "project",
            help = "Variable key name when saving"
        )]
        key: Option<String>,
        #[arg(long, help = "Store as non-secret variable when saving")]
        plain: bool,
        #[arg(short, long, help = "Optional category tag when saving")]
        category: Option<String>,
        #[arg(short, long, help = "Master password (prompted securely if omitted)")]
        password: Option<String>,
        #[arg(
            short,
            long,
            help = "Print only the generated token when not storing to vault"
        )]
        quiet: bool,
    },
}

fn resolve_project_and_tail(
    project_flag: Option<String>,
    mut args: Vec<String>,
    min_tail: usize,
    max_tail: usize,
    usage_hint: &str,
) -> VaultResult<(String, Vec<String>)> {
    match project_flag {
        Some(proj) => {
            if args.len() < min_tail || args.len() > max_tail {
                return Err(VaultError::Storage(format!(
                    "Invalid arguments for --project ({})",
                    usage_hint
                )));
            }
            Ok((proj, args))
        }
        None => {
            if args.len() < min_tail + 1 || args.len() > max_tail + 1 {
                return Err(VaultError::Storage(format!(
                    "Invalid arguments ({})",
                    usage_hint
                )));
            }
            let proj = args.remove(0);
            Ok((proj, args))
        }
    }
}

fn password_flag_used(command: &Commands) -> bool {
    match command {
        Commands::Shell { password, .. }
        | Commands::Setup { password, .. }
        | Commands::List { password, .. }
        | Commands::Get { password, .. }
        | Commands::Set { password, .. }
        | Commands::Delete { password, .. }
        | Commands::Import { password, .. }
        | Commands::Export { password, .. }
        | Commands::Run { password, .. }
        | Commands::Generate { password, .. } => password.is_some(),
        Commands::Projects { password, action } => {
            password.is_some()
                || matches!(
                    action,
                    Some(
                        ProjectSubcommand::List { password: Some(_) }
                            | ProjectSubcommand::Create {
                                password: Some(_),
                                ..
                            }
                            | ProjectSubcommand::Delete {
                                password: Some(_),
                                ..
                            }
                    )
                )
        }
        Commands::Lock
        | Commands::Status
        | Commands::Backup { .. }
        | Commands::Verify { .. }
        | Commands::Tui
        | Commands::Keygen { .. } => false,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    style::enable_ansi();

    let cli = Cli::parse();
    let vault_path = cli.vault_file.unwrap_or_else(ops::get_default_vault_path);
    let key_file = cli.key_file;

    let Some(command) = cli.command else {
        if !std::io::stdin().is_terminal() {
            Cli::command().print_help()?;
            println!();
            return Ok(());
        }
        return interactive::run_interactive(&vault_path, key_file, None);
    };

    if password_flag_used(&command) {
        style::print_warn(
            "Passing --password on the command line can record it in shell history and process lists; omit --password to use the hidden prompt.",
        );
    }

    let engine = StorageEngine::new(&vault_path);

    match command {
        Commands::Shell {
            project,
            env,
            password,
        } => {
            if let Some(proj_name) = project {
                let (v_env, _header, dek, vault) =
                    ops::unlock_vault(&engine, password, key_file.as_deref())?;
                let mut session = SessionManager::default();
                session.unlock(v_env.vault_id, dek, vault)?;
                let vars = session.get_process_environment(&proj_name, &env)?;
                session.lock();
                let code = ops::spawn_injected_shell(&proj_name, &env, vars)?;
                std::process::exit(code);
            } else {
                return interactive::run_interactive(&vault_path, key_file, password);
            }
        }

        Commands::Lock => {
            style::print_ok(
                "One-shot CLI commands zeroize keys immediately on exit; interactive shells lock on `lock`, `exit`, idle timeout, or Windows lock.",
            );
        }

        Commands::Setup { password } => {
            style::print_banner("Vault Setup");
            let (_header, _dek, rec_secret, _vault) =
                ops::setup_vault(&engine, password, key_file.as_deref())?;
            style::print_ok(&format!("Vault initialized at {:?}", vault_path));
            if key_file.is_some() {
                style::print_ok("Key-file enrolled as second factor");
            }
            style::render_recovery_box(&rec_secret.to_formatted_code());
        }

        Commands::Status => {
            if ops::print_status(&engine, None).is_err() {
                std::process::exit(1);
            }
        }

        Commands::Projects { password, action } => match action {
            None | Some(ProjectSubcommand::List { .. }) => {
                let sub_pwd = match action {
                    Some(ProjectSubcommand::List { password: p }) => p.or(password),
                    _ => password,
                };
                let (_env, _header, _dek, vault) =
                    ops::unlock_vault(&engine, sub_pwd, key_file.as_deref())?;
                ops::print_projects(&vault, None);
            }
            Some(ProjectSubcommand::Create {
                name,
                description,
                password: sub_pwd,
            }) => {
                let _writer = engine.lock_writer()?;
                let (v_env, mut header, dek, mut vault) =
                    ops::unlock_vault(&engine, sub_pwd.or(password), key_file.as_deref())?;
                let now = ops::now_epoch_secs();
                let proj = Project::new(&name, description, now)?;
                vault.add_project(proj)?;
                let ct = vault_core::lifecycle::Lifecycle::seal_payload_v2(
                    &mut header,
                    &v_env.vault_id,
                    &dek,
                    &vault,
                    now,
                )?;
                engine.commit_atomic(&v_env.vault_id, &header, &ct)?;
                style::print_ok(&format!("Created project '{}'", name));
            }
            Some(ProjectSubcommand::Delete {
                name,
                password: sub_pwd,
            }) => {
                let _writer = engine.lock_writer()?;
                let (v_env, mut header, dek, mut vault) =
                    ops::unlock_vault(&engine, sub_pwd.or(password), key_file.as_deref())?;
                let id = vault
                    .get_project_by_name(&name)
                    .ok_or_else(|| VaultError::ProjectNotFound(name.clone()))?
                    .id;
                vault.remove_project(&id);
                let now = ops::now_epoch_secs();
                let ct = vault_core::lifecycle::Lifecycle::seal_payload_v2(
                    &mut header,
                    &v_env.vault_id,
                    &dek,
                    &vault,
                    now,
                )?;
                engine.commit_atomic(&v_env.vault_id, &header, &ct)?;
                style::print_ok(&format!("Deleted project '{}'", name));
            }
        },

        Commands::List {
            project,
            env,
            password,
            reveal,
        } => {
            let project = project.resolve();
            let (_env, _header, _dek, vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;
            ops::print_variables(&vault, &project, &env, reveal)?;
        }

        Commands::Get {
            project_flag,
            args,
            env,
            password,
        } => {
            let (project, mut tail) = resolve_project_and_tail(
                project_flag,
                args,
                1,
                1,
                "vault get <PROJECT> <KEY> | vault get --project <PROJECT> <KEY>",
            )?;
            let key = tail.remove(0);

            let (_env, _header, _dek, vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;
            let proj = vault
                .get_project_by_name(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;
            let vars = proj.get_environment_variables(&env).unwrap_or(&[]);

            if let Some(v) = vars.iter().find(|item| item.key == key) {
                print!("{}", v.value.expose_secret());
            } else {
                style::print_err(&format!(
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
            plain,
            category,
            password,
        } => {
            let (project, mut tail) = resolve_project_and_tail(
                project_flag,
                args,
                1,
                2,
                "vault set <PROJECT> <KEY> [VALUE] | vault set --project <PROJECT> <KEY> [VALUE]",
            )?;
            let key = tail.remove(0);
            let value = if tail.is_empty() {
                let prompt = format!("Value for {} (hidden): ", key);
                SecretString::from(ops::prompt_hidden(&prompt).to_string())
            } else {
                if !plain {
                    style::print_warn(
                        "Passing a secret value inline on the command line can record it in shell history; omit <VALUE> to use the hidden prompt or `vault import`.",
                    );
                }
                SecretString::from(tail.remove(0))
            };

            let _writer = engine.lock_writer()?;
            let (v_env, mut header, dek, mut vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;
            let now = ops::now_epoch_secs();
            let created_project = ops::upsert_variable_with_category(
                &mut vault,
                &project,
                &env,
                &key,
                value,
                (!plain, category),
                now,
            )?;

            let p_ciphertext = vault_core::lifecycle::Lifecycle::seal_payload_v2(
                &mut header,
                &v_env.vault_id,
                &dek,
                &vault,
                now,
            )?;
            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;

            if created_project {
                style::print_ok(&format!("Created project '{}'", project));
            }
            style::print_ok(&format!(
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
        } => {
            let (project, mut tail) = resolve_project_and_tail(
                project_flag,
                args,
                1,
                1,
                "vault delete <PROJECT> <KEY> | vault delete --project <PROJECT> <KEY>",
            )?;
            let key = tail.remove(0);

            let _writer = engine.lock_writer()?;
            let (v_env, mut header, dek, mut vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;
            let now = ops::now_epoch_secs();
            let proj = vault
                .get_project_by_name_mut(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;

            if !proj.remove_variable(&env, &key, now)? {
                style::print_err(&format!(
                    "Key '{}' not found in project '{}' [{}]",
                    key, project, env
                ));
                std::process::exit(1);
            }

            let p_ciphertext = vault_core::lifecycle::Lifecycle::seal_payload_v2(
                &mut header,
                &v_env.vault_id,
                &dek,
                &vault,
                now,
            )?;
            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;
            style::print_ok(&format!(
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
        } => {
            let (project, mut tail) = resolve_project_and_tail(
                project_flag,
                args,
                1,
                1,
                "vault import <PROJECT> <FILE> | vault import --project <PROJECT> <FILE>",
            )?;
            let file = PathBuf::from(tail.remove(0));

            let content = Zeroizing::new(std::fs::read_to_string(&file).map_err(|e| {
                VaultError::Storage(format!("Failed to read file {:?}: {}", file, e))
            })?);

            let _writer = engine.lock_writer()?;
            let (v_env, mut header, dek, mut vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;
            let now = ops::now_epoch_secs();
            let (created_project, count) =
                ops::import_env_into_vault(&mut vault, &project, &env, &content, now)?;

            let p_ciphertext = vault_core::lifecycle::Lifecycle::seal_payload_v2(
                &mut header,
                &v_env.vault_id,
                &dek,
                &vault,
                now,
            )?;
            engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;

            if created_project {
                style::print_ok(&format!("Created project '{}'", project));
            }
            style::print_ok(&format!(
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
            out,
            password,
        } => {
            let project = project.resolve();
            let (_env, _header, _dek, vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;
            let exported = ops::export_env_string(&vault, &project, &env)?;
            match out {
                Some(path) => ops::export_env_to_private_file(&path, &project, &env, &exported)?,
                None => print!("{}", *exported),
            }
        }

        Commands::Backup { dest } => {
            engine.create_backup(&dest)?;
            style::print_ok(&format!("Encrypted backup created at {:?}", dest));
        }

        Commands::Verify { structure_only } => {
            println!(
                "\n{}{}  {} Vault Integrity Check{}\n",
                style::BOLD,
                style::CYAN,
                BRAND,
                style::RESET
            );

            match engine.load() {
                Ok((env, header, payload)) => {
                    style::print_field(
                        "Envelope",
                        &format!(
                            "{}Valid{} (DEVV v{})",
                            style::GREEN,
                            style::RESET,
                            env.format_version
                        ),
                    );
                    style::print_field(
                        "Header",
                        &format!(
                            "{}Valid{} (Generation {})",
                            style::GREEN,
                            style::RESET,
                            header.generation
                        ),
                    );
                    style::print_field("Encrypted payload", &style::format_bytes(payload.len()));
                    if structure_only {
                        style::print_ok("File structure valid. Payload authentication skipped.");
                    } else {
                        let key = ops::read_key_file(key_file.as_deref())?;
                        let pwd = ops::prompt_password();
                        vault_core::lifecycle::Lifecycle::unlock_with_password(
                            &header,
                            &env.vault_id,
                            env.format_version,
                            &pwd,
                            key.as_deref().map(|v| v.as_slice()),
                            &payload,
                        )?;
                        style::print_ok("Encrypted payload authenticated");
                    }
                }
                Err(e) => {
                    style::print_err(&format!("Integrity check FAILED: {}", e));
                    std::process::exit(1);
                }
            }
            println!();
        }

        Commands::Run {
            project,
            env,
            password,
            command,
        } => {
            let project = project.resolve();
            let (v_env, _header, dek, vault) =
                ops::unlock_vault(&engine, password, key_file.as_deref())?;

            let mut session = SessionManager::default();
            session.unlock(v_env.vault_id, dek, vault)?;
            let vars = session.get_process_environment(&project, &env)?;
            session.lock();

            let code = ops::spawn_injected_command(&project, &env, vars, &command)?;
            std::process::exit(code);
        }

        Commands::Tui => {
            vault_tui::run(vault_tui::LaunchConfig {
                vault_path,
                key_file,
            })?;
        }

        Commands::Keygen { out, force } => {
            let bytes = vault_crypto::generate_key_file_bytes();
            vault_platform::write_private_file_atomic(&out, &*bytes, force)?;
            style::print_ok(&format!(
                "Generated 32-byte key-file at {:?} with owner-only NTFS ACL",
                out
            ));
            println!(
                "  {}Use with: vault --key-file {:?} setup  |  vault --key-file {:?} tui{}\n",
                style::DIM,
                out,
                out,
                style::RESET
            );
        }

        Commands::Generate {
            length,
            project,
            env,
            key,
            plain,
            category,
            password,
            quiet,
        } => {
            let generated = vault_crypto::generate_secret_string(length)?;
            match (project, key) {
                (Some(proj), Some(k)) => {
                    let _writer = engine.lock_writer()?;
                    let (v_env, mut header, dek, mut vault) =
                        ops::unlock_vault(&engine, password, key_file.as_deref())?;
                    let now = ops::now_epoch_secs();
                    let created_project = ops::upsert_variable_with_category(
                        &mut vault,
                        &proj,
                        &env,
                        &k,
                        generated,
                        (!plain, category),
                        now,
                    )?;
                    let p_ciphertext = vault_core::lifecycle::Lifecycle::seal_payload_v2(
                        &mut header,
                        &v_env.vault_id,
                        &dek,
                        &vault,
                        now,
                    )?;
                    engine.commit_atomic(&v_env.vault_id, &header, &p_ciphertext)?;
                    if created_project {
                        style::print_ok(&format!("Created project '{}'", proj));
                    }
                    style::print_ok(&format!(
                        "Generated and stored {} in {}{}{} [{}] ({} chars)",
                        k,
                        style::MAGENTA,
                        proj,
                        style::RESET,
                        env,
                        length
                    ));
                }
                _ => {
                    if quiet {
                        println!("{}", generated.expose_secret());
                    } else {
                        println!("\n{}\n", generated.expose_secret());
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use vault_core::lifecycle::Lifecycle;

    #[test]
    fn parses_bare_vault_and_shell_subcommands() {
        let bare = Cli::try_parse_from(["vault"]).unwrap();
        assert!(bare.command.is_none());

        let unlock = Cli::try_parse_from(["vault", "unlock"]).unwrap();
        assert!(matches!(unlock.command, Some(Commands::Shell { .. })));

        let injected_shell =
            Cli::try_parse_from(["vault", "shell", "keepr-api", "-e", "staging"]).unwrap();
        match injected_shell.command {
            Some(Commands::Shell { project, env, .. }) => {
                assert_eq!(project.as_deref(), Some("keepr-api"));
                assert_eq!(env, "staging");
            }
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn parses_run_and_projects_subcommands() {
        let positional =
            Cli::try_parse_from(["vault", "run", "keepr-api", "--", "python", "app.py"]).unwrap();
        match positional.command {
            Some(Commands::Run {
                project,
                env,
                command,
                ..
            }) => {
                assert_eq!(project.resolve(), "keepr-api");
                assert_eq!(env, "development");
                assert_eq!(command, vec!["python", "app.py"]);
            }
            other => panic!("unexpected: {:?}", other),
        }

        let flagged = Cli::try_parse_from([
            "vault",
            "run",
            "--project",
            "keepr-api",
            "--env",
            "production",
            "--",
            "cargo",
            "run",
        ])
        .unwrap();
        match flagged.command {
            Some(Commands::Run {
                project,
                env,
                command,
                ..
            }) => {
                assert_eq!(project.resolve(), "keepr-api");
                assert_eq!(env, "production");
                assert_eq!(command, vec!["cargo", "run"]);
            }
            other => panic!("unexpected: {:?}", other),
        }

        assert!(Cli::try_parse_from(["vault", "projects"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "projects", "create", "new-api"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "projects", "delete", "old-api"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "set", "--project", "api", "API_KEY"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "set", "api", "API_KEY"]).is_ok());
        assert!(Cli::try_parse_from(["vault", "set", "api", "API_KEY", "val"]).is_ok());
        assert!(matches!(
            Cli::try_parse_from(["vault", "tui"]).unwrap().command,
            Some(Commands::Tui)
        ));
        assert!(matches!(
            Cli::try_parse_from(["vault", "keygen", "master.key"])
                .unwrap()
                .command,
            Some(Commands::Keygen { force: false, .. })
        ));
        assert!(matches!(
            Cli::try_parse_from(["vault", "generate", "--length", "48"])
                .unwrap()
                .command,
            Some(Commands::Generate { length: 48, .. })
        ));
        assert!(Cli::try_parse_from([
            "vault",
            "generate",
            "--project",
            "api",
            "--key",
            "JWT_SECRET",
        ])
        .is_ok());
    }

    #[test]
    fn resolves_flexible_project_and_tail_args() {
        let (p1, t1) =
            resolve_project_and_tail(None, vec!["app".into(), "KEY".into()], 1, 2, "set").unwrap();
        assert_eq!(p1, "app");
        assert_eq!(t1, vec!["KEY"]);

        let (p2, t2) = resolve_project_and_tail(
            Some("app".into()),
            vec!["KEY".into(), "VAL".into()],
            1,
            2,
            "set",
        )
        .unwrap();
        assert_eq!(p2, "app");
        assert_eq!(t2, vec!["KEY", "VAL"]);

        assert!(resolve_project_and_tail(Some("app".into()), vec![], 1, 2, "set").is_err());
        assert!(resolve_project_and_tail(None, vec!["only-proj".into()], 1, 2, "set").is_err());
    }

    #[test]
    fn end_to_end_setup_unlock_and_private_export() {
        let dir = tempdir().unwrap();
        let vault_file = dir.path().join("test.devvault");
        let engine = StorageEngine::new(&vault_file);
        let password = "strong-test-password-123".to_string();

        let (vid, mut header, dek, _, ciphertext) =
            Lifecycle::initialize_vault(&password, None, 100).unwrap();
        engine.commit_atomic(&vid, &header, &ciphertext).unwrap();

        let (env, loaded_header, loaded_dek, mut vault) =
            ops::unlock_vault(&engine, Some(password.clone()), None).unwrap();
        assert_eq!(env.vault_id, vid);
        assert_eq!(loaded_header.generation, header.generation);
        assert_eq!(loaded_dek.as_bytes(), dek.as_bytes());

        ops::upsert_variable_with_category(
            &mut vault,
            "demo-app",
            "development",
            "API_KEY",
            SecretString::from("secret-123"),
            (true, None),
            101,
        )
        .unwrap();

        let updated_ct =
            Lifecycle::seal_payload_v2(&mut header, &vid, &loaded_dek, &vault, 102).unwrap();
        engine.commit_atomic(&vid, &header, &updated_ct).unwrap();

        let (_, _, _, reopened) = ops::unlock_vault(&engine, Some(password), None).unwrap();
        let exported = ops::export_env_string(&reopened, "demo-app", "development").unwrap();
        assert!(exported.contains("API_KEY=secret-123"));

        let out_file = dir.path().join(".env.out");
        ops::write_private_export_file(&out_file, &exported).unwrap();
        assert!(ops::write_private_export_file(&out_file, &exported).is_err());

        assert!(ops::import_env_into_vault(
            &mut vault,
            "demo-app",
            "development",
            "PATH=C:\\evil\n",
            103
        )
        .is_err());
        assert!(ops::import_env_into_vault(
            &mut vault,
            "demo-app",
            "development",
            "KEEPR_KEY_FILE=stolen.key\n",
            103
        )
        .is_err());
    }

    #[test]
    fn detects_cli_password_flag_usage() {
        let with_pwd = Cli::try_parse_from(["vault", "list", "api", "--password", "pw"]).unwrap();
        assert!(password_flag_used(with_pwd.command.as_ref().unwrap()));

        let without_pwd = Cli::try_parse_from(["vault", "list", "api"]).unwrap();
        assert!(!password_flag_used(without_pwd.command.as_ref().unwrap()));

        let nested_pwd =
            Cli::try_parse_from(["vault", "projects", "create", "api", "-p", "pw"]).unwrap();
        assert!(password_flag_used(nested_pwd.command.as_ref().unwrap()));
    }
}
