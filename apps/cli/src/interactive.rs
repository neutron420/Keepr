use crate::{ops, style};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vault_common::{SecretString, VaultError, VaultResult};
use vault_core::models::Project;
use vault_session::SessionManager;
use vault_storage::StorageEngine;
use zeroize::Zeroizing;

const DEFAULT_ENV: &str = "development";

struct InteractiveState {
    engine: StorageEngine,
    session: Arc<Mutex<SessionManager>>,
    os_locked_notice: Arc<AtomicBool>,
    last_payload_nonce: Option<[u8; 24]>,
    active_project: Option<String>,
    active_env: String,
    key_file: Option<PathBuf>,
}

impl InteractiveState {
    fn new(engine: StorageEngine, key_file: Option<PathBuf>) -> Self {
        Self {
            engine,
            session: Arc::new(Mutex::new(SessionManager::default())),
            os_locked_notice: Arc::new(AtomicBool::new(false)),
            last_payload_nonce: None,
            active_project: None,
            active_env: DEFAULT_ENV.to_string(),
            key_file,
        }
    }

    fn is_unlocked(&self) -> bool {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        guard.is_unlocked()
    }

    fn idle_remaining(&self) -> u64 {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        guard.remaining_idle_secs()
    }

    fn lock_now(&mut self) {
        if let Ok(mut guard) = self.session.lock() {
            guard.lock();
        }
        self.last_payload_nonce = None;
    }

    fn sync_from_disk(&mut self) -> VaultResult<()> {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let (_env, _header) =
            ops::reload_session_from_disk(&self.engine, &mut guard, &mut self.last_payload_nonce)?;
        let vault = guard.vault()?;
        if let Some(ref cur) = self.active_project {
            if vault.get_project_by_name(cur).is_none() {
                self.active_project = None;
            }
        }
        if self.active_project.is_none() {
            let projs = ops::sorted_projects(vault);
            if projs.len() == 1 {
                self.active_project = Some(projs[0].name.clone());
            }
        }
        Ok(())
    }

    fn resolve_project(&mut self, explicit: Option<&str>) -> VaultResult<String> {
        self.sync_from_disk()?;
        if let Some(name) = explicit {
            return Ok(name.to_string());
        }
        if let Some(ref active) = self.active_project {
            return Ok(active.clone());
        }
        Err(VaultError::Storage(
            "No active project selected. Run `projects` then `use <project>`.".into(),
        ))
    }
}

pub fn run_interactive(
    vault_path: &Path,
    initial_key_file: Option<PathBuf>,
    initial_password: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = StorageEngine::new(vault_path);
    let mut state = InteractiveState::new(engine, initial_key_file);

    let session_for_os = Arc::clone(&state.session);
    let notice_for_os = Arc::clone(&state.os_locked_notice);
    let _ = vault_platform::spawn_session_lock_monitor(move |_trigger| {
        if let Ok(mut guard) = session_for_os.lock() {
            if guard.is_unlocked() {
                guard.lock();
                notice_for_os.store(true, Ordering::SeqCst);
            }
        }
    });

    let stop_watchdog = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop_watchdog);
    let session_for_idle = Arc::clone(&state.session);
    let notice_for_idle = Arc::clone(&state.os_locked_notice);
    let watchdog = std::thread::Builder::new()
        .name("keepr-cli-idle-watchdog".into())
        .spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(5));
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(mut guard) = session_for_idle.lock() {
                    if guard.lock_if_expired() {
                        notice_for_idle.store(true, Ordering::SeqCst);
                    }
                }
            }
        })
        .ok();

    style::print_banner("Interactive Vault Workspace (100% Local · Owner-Only ACL)");
    style::print_field("Vault Path", &format!("{:?}", vault_path));
    if let Some(ref kf) = state.key_file {
        style::print_field("Key File", &format!("{:?}", kf));
    }
    println!();

    let mut pending_password = initial_password;
    let stdin = io::stdin();

    loop {
        if state.os_locked_notice.swap(false, Ordering::SeqCst) {
            state.last_payload_nonce = None;
            style::print_warn("Session locked automatically due to inactivity or Windows lock.");
        }

        if !state.is_unlocked() {
            let keep_going = prompt_unlock_gate(&mut state, pending_password.take(), &stdin)?;
            if !keep_going {
                break;
            }
            print_unlocked_summary(&mut state);
        }

        let prompt_label = match &state.active_project {
            Some(proj) => format!(
                "\n{}{}keepr{} [{}{}{}:{}{}{} | {}]> ",
                style::BOLD,
                style::CYAN,
                style::RESET,
                style::MAGENTA,
                proj,
                style::RESET,
                style::YELLOW,
                state.active_env,
                style::RESET,
                style::format_countdown(state.idle_remaining()),
            ),
            None => format!(
                "\n{}{}keepr{} [{}no-project{} | {}]> ",
                style::BOLD,
                style::CYAN,
                style::RESET,
                style::DIM,
                style::RESET,
                style::format_countdown(state.idle_remaining()),
            ),
        };

        print!("{}", prompt_label);
        let _ = io::stdout().flush();

        let mut line = Zeroizing::new(String::new());
        let bytes_read = stdin.lock().read_line(&mut line)?;
        if bytes_read == 0 {
            println!();
            break;
        }

        if state.os_locked_notice.swap(false, Ordering::SeqCst) || !state.is_unlocked() {
            state.last_payload_nonce = None;
            style::print_warn("Session expired while idle. Please unlock again.");
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let tokens = match parse_command_line(trimmed) {
            Ok(t) => t,
            Err(err) => {
                style::print_err(&err);
                continue;
            }
        };
        if tokens.is_empty() {
            continue;
        }

        match dispatch_interactive_command(&mut state, &tokens, &stdin) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Exit) => break,
            Err(err) => style::print_err(&err.to_string()),
        }
    }

    stop_watchdog.store(true, Ordering::SeqCst);
    state.lock_now();
    if let Some(handle) = watchdog {
        let _ = handle.join();
    }
    style::print_ok("Session locked and keys zeroized from memory.");
    Ok(())
}

enum Flow {
    Continue,
    Exit,
}

fn prompt_unlock_gate(
    state: &mut InteractiveState,
    initial_password: Option<String>,
    stdin: &io::Stdin,
) -> Result<bool, Box<dyn std::error::Error>> {
    if !state.engine.exists() {
        eprintln!(
            "  {}No vault found yet.{} [{}s{}] Setup new vault  [{}q{}] Quit",
            style::YELLOW,
            style::RESET,
            style::BOLD,
            style::RESET,
            style::BOLD,
            style::RESET
        );
        eprint!("  {}Choice [s/q]:{} ", style::BOLD, style::RESET);
        let _ = io::stderr().flush();
        let mut choice = String::new();
        if stdin.lock().read_line(&mut choice)? == 0 {
            return Ok(false);
        }
        let c = choice.trim().to_ascii_lowercase();
        if c == "q" || c == "quit" || c == "exit" {
            return Ok(false);
        }
        if c != "s" && c != "setup" && !c.is_empty() {
            style::print_warn("Enter `s` to initialize a vault or `q` to quit.");
            return prompt_unlock_gate(state, None, stdin);
        }

        match ops::setup_vault(&state.engine, initial_password, state.key_file.as_deref()) {
            Ok((header, dek, rec_secret, vault)) => {
                let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
                guard.unlock(vault.id, dek, vault)?;
                state.last_payload_nonce = Some(header.payload_nonce);
                style::print_ok("Vault initialized and unlocked.");
                style::render_recovery_box(&rec_secret.to_formatted_code());
                return Ok(true);
            }
            Err(e) => {
                style::print_err(&e.to_string());
                return prompt_unlock_gate(state, None, stdin);
            }
        }
    }

    if let Some(pwd) = initial_password {
        match ops::unlock_vault(&state.engine, Some(pwd), state.key_file.as_deref()) {
            Ok((env, header, dek, vault)) => {
                let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
                guard.unlock(env.vault_id, dek, vault)?;
                state.last_payload_nonce = Some(header.payload_nonce);
                return Ok(true);
            }
            Err(e) => style::print_err(&e.to_string()),
        }
    }

    let mut backoff = vault_session::UnlockBackoff::new();
    loop {
        if let Err(err) = backoff.check() {
            style::print_warn(&err.to_string());
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }

        eprintln!(
            "  {}Vault locked.{} Enter Master Password or:  {}:r{} recovery key   {}:k <path>{} key-file   {}:q{} quit",
            style::YELLOW,
            style::RESET,
            style::BOLD,
            style::RESET,
            style::BOLD,
            style::RESET,
            style::BOLD,
            style::RESET
        );
        let input = ops::prompt_hidden("  Unlock Password: ");
        let trimmed = input.trim();

        if trimmed.is_empty() {
            continue;
        }
        if trimmed == ":q" || trimmed == ":quit" || trimmed == ":exit" {
            return Ok(false);
        }
        if let Some(rest) = trimmed.strip_prefix(":k") {
            let kf_str = rest.trim().trim_matches('"');
            if kf_str.is_empty() {
                state.key_file = None;
                style::print_ok("Cleared key-file selection.");
            } else {
                let path = PathBuf::from(kf_str);
                if !path.exists() {
                    style::print_err(&format!("Key file not found: {:?}", path));
                } else {
                    if let Ok(Some(warn)) = vault_platform::audit_private_file_acl(&path) {
                        style::print_warn(&warn);
                    }
                    state.key_file = Some(path.clone());
                    style::print_ok(&format!("Key file set: {:?}", path));
                }
            }
            continue;
        }
        if trimmed == ":r" || trimmed == ":recovery" {
            let rec = ops::prompt_hidden("  Emergency Recovery Code: ");
            if rec.trim().is_empty() {
                continue;
            }
            match ops::unlock_vault_recovery(&state.engine, &rec) {
                Ok((env, header, dek, vault)) => {
                    backoff.record_success();
                    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
                    guard.unlock(env.vault_id, dek, vault)?;
                    state.last_payload_nonce = Some(header.payload_nonce);
                    return Ok(true);
                }
                Err(e) => {
                    style::print_err(&e.to_string());
                    if let Some(wait) = backoff.record_failure() {
                        style::print_warn(&format!(
                            "Cooldown active: wait {}s before retrying.",
                            wait.as_secs()
                        ));
                    }
                    continue;
                }
            }
        }

        match ops::unlock_vault(
            &state.engine,
            Some(input.to_string()),
            state.key_file.as_deref(),
        ) {
            Ok((env, header, dek, vault)) => {
                backoff.record_success();
                let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
                guard.unlock(env.vault_id, dek, vault)?;
                state.last_payload_nonce = Some(header.payload_nonce);
                return Ok(true);
            }
            Err(e) => {
                style::print_err(&e.to_string());
                if let Some(wait) = backoff.record_failure() {
                    style::print_warn(&format!(
                        "Cooldown active: wait {}s before retrying.",
                        wait.as_secs()
                    ));
                }
            }
        }
    }
}

fn print_unlocked_summary(state: &mut InteractiveState) {
    let _ = state.sync_from_disk();
    style::print_ok("Vault unlocked in memory. Type `help` for all commands.");
    if let Ok(mut guard) = state.session.lock() {
        if let Ok(vault) = guard.vault() {
            ops::print_projects(vault, state.active_project.as_deref());
        }
    }
}

fn dispatch_interactive_command(
    state: &mut InteractiveState,
    tokens: &[String],
    stdin: &io::Stdin,
) -> VaultResult<Flow> {
    let cmd = tokens[0].to_ascii_lowercase();
    let args = &tokens[1..];

    match cmd.as_str() {
        "help" | "?" => {
            print_interactive_help();
            Ok(Flow::Continue)
        }
        "clear" | "cls" => {
            style::clear_screen();
            Ok(Flow::Continue)
        }
        "exit" | "quit" | "q" => Ok(Flow::Exit),
        "lock" => {
            state.lock_now();
            style::print_ok("Vault locked and keys zeroized.");
            Ok(Flow::Continue)
        }
        "status" => {
            let _ = state.sync_from_disk();
            ops::print_status(&state.engine, Some(state.idle_remaining()))?;
            Ok(Flow::Continue)
        }
        "verify" => {
            state.sync_from_disk()?;
            style::print_ok("Vault integrity verified against active decryption key.");
            Ok(Flow::Continue)
        }
        "projects" => handle_projects_cmd(state, args, stdin),
        "create" | "new" => handle_create_project(state, args),
        "rm-project" | "delete-project" => handle_delete_project(state, args, stdin),
        "use" => handle_use_project(state, args),
        "env" => handle_switch_env(state, args),
        "list" | "ls" => handle_list(state, args),
        "get" => handle_get(state, args),
        "set" => handle_set(state, args),
        "delete" | "rm" => handle_delete_var(state, args),
        "import" => handle_import(state, args),
        "export" => handle_export(state, args),
        "backup" => handle_backup(state, args),
        "run" => handle_run(state, args),
        "shell" => handle_shell(state, args),
        other => Err(VaultError::Storage(format!(
            "Unknown command '{}'. Type `help` for available commands.",
            other
        ))),
    }
}

fn handle_projects_cmd(
    state: &mut InteractiveState,
    args: &[String],
    stdin: &io::Stdin,
) -> VaultResult<Flow> {
    if let Some(sub) = args.first().map(|s| s.to_ascii_lowercase()) {
        match sub.as_str() {
            "create" | "new" => return handle_create_project(state, &args[1..]),
            "delete" | "rm" => return handle_delete_project(state, &args[1..], stdin),
            "list" | "ls" => {}
            _ => {
                return Err(VaultError::Storage(
                    "Usage: projects [list | create <name> | delete <name>]".into(),
                ))
            }
        }
    }
    state.sync_from_disk()?;
    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let vault = guard.vault()?;
    ops::print_projects(vault, state.active_project.as_deref());
    Ok(Flow::Continue)
}

fn handle_create_project(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let name = args
        .first()
        .ok_or_else(|| VaultError::Storage("Usage: create <project-name> [description]".into()))?;
    let desc = if args.len() > 1 {
        Some(args[1..].join(" "))
    } else {
        None
    };

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    ops::mutate_session_vault(
        &state.engine,
        &mut guard,
        &mut state.last_payload_nonce,
        |vault, now| {
            let proj = Project::new(name, desc, now)?;
            vault.add_project(proj)
        },
    )?;
    drop(guard);

    state.active_project = Some(name.clone());
    style::print_ok(&format!("Created and selected project '{}'", name));
    Ok(Flow::Continue)
}

fn handle_delete_project(
    state: &mut InteractiveState,
    args: &[String],
    stdin: &io::Stdin,
) -> VaultResult<Flow> {
    let name = args
        .first()
        .ok_or_else(|| VaultError::Storage("Usage: delete-project <project-name>".into()))?;

    eprint!(
        "  {}Type '{}' to permanently delete this project:{} ",
        style::RED,
        name,
        style::RESET
    );
    let _ = io::stderr().flush();
    let mut confirm = String::new();
    let _ = stdin.lock().read_line(&mut confirm);
    if confirm.trim() != name {
        style::print_warn("Deletion canceled.");
        return Ok(Flow::Continue);
    }

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    ops::mutate_session_vault(
        &state.engine,
        &mut guard,
        &mut state.last_payload_nonce,
        |vault, _now| {
            let id = vault
                .get_project_by_name(name)
                .ok_or_else(|| VaultError::ProjectNotFound(name.clone()))?
                .id;
            vault.remove_project(&id);
            Ok(())
        },
    )?;
    drop(guard);

    if state.active_project.as_deref() == Some(name.as_str()) {
        state.active_project = None;
    }
    style::print_ok(&format!("Deleted project '{}'", name));
    Ok(Flow::Continue)
}

fn handle_use_project(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let target = args
        .first()
        .ok_or_else(|| VaultError::Storage("Usage: use <project-name|number> [env]".into()))?;
    state.sync_from_disk()?;

    let resolved_name = {
        let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        let vault = guard.vault()?;
        if let Ok(index) = target.parse::<usize>() {
            let projects = ops::sorted_projects(vault);
            if index == 0 || index > projects.len() {
                return Err(VaultError::ProjectNotFound(target.clone()));
            }
            projects[index - 1].name.clone()
        } else {
            vault
                .get_project_by_name(target)
                .ok_or_else(|| VaultError::ProjectNotFound(target.clone()))?
                .name
                .clone()
        }
    };

    state.active_project = Some(resolved_name.clone());
    if let Some(env) = args.get(1) {
        state.active_env = env.clone();
    }
    style::print_ok(&format!(
        "Switched context to {}{}{} [{}]",
        style::MAGENTA,
        resolved_name,
        style::RESET,
        state.active_env
    ));
    Ok(Flow::Continue)
}

fn handle_switch_env(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let env_name = args.first().ok_or_else(|| {
        VaultError::Storage("Usage: env <development|staging|production|...>".into())
    })?;
    if env_name.trim().is_empty() {
        return Err(VaultError::Storage(
            "Environment name cannot be empty".into(),
        ));
    }
    state.active_env = env_name.clone();
    style::print_ok(&format!("Active environment set to [{}]", state.active_env));
    Ok(Flow::Continue)
}

struct ParsedCommonArgs {
    project: Option<String>,
    env: Option<String>,
    positional: Vec<String>,
    reveal: bool,
}

fn parse_env_and_positional(args: &[String]) -> VaultResult<ParsedCommonArgs> {
    let mut env = None;
    let mut project = None;
    let mut reveal = false;
    let mut positional = Vec::new();
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-e" | "--env" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| VaultError::Storage("Missing value for --env".into()))?;
                env = Some(val.clone());
            }
            "--project" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| VaultError::Storage("Missing value for --project".into()))?;
                project = Some(val.clone());
            }
            "-r" | "--reveal" => {
                reveal = true;
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    Ok(ParsedCommonArgs {
        project,
        env,
        positional,
        reveal,
    })
}

fn handle_list(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let parsed = parse_env_and_positional(args)?;
    let explicit_proj = parsed
        .project
        .or_else(|| parsed.positional.first().cloned());
    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = parsed.env.unwrap_or_else(|| state.active_env.clone());

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let vault = guard.vault()?;
    ops::print_variables(vault, &project, &env_name, parsed.reveal)?;
    Ok(Flow::Continue)
}

fn handle_get(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let parsed = parse_env_and_positional(args)?;
    let (explicit_proj, key) = match (parsed.project, parsed.positional.len()) {
        (Some(p), 1) => (Some(p), parsed.positional[0].clone()),
        (None, 1) => (None, parsed.positional[0].clone()),
        (None, 2) => (
            Some(parsed.positional[0].clone()),
            parsed.positional[1].clone(),
        ),
        _ => {
            return Err(VaultError::Storage(
                "Usage: get [project] <KEY> [-e <env>]".into(),
            ))
        }
    };

    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = parsed.env.unwrap_or_else(|| state.active_env.clone());

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let vault = guard.vault()?;
    let proj = vault
        .get_project_by_name(&project)
        .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;
    let vars = proj.get_environment_variables(&env_name).unwrap_or(&[]);
    let item = vars
        .iter()
        .find(|v| v.key == key)
        .ok_or_else(|| VaultError::SecretNotFound(key.clone()))?;

    println!("{}", item.value.expose_secret());
    Ok(Flow::Continue)
}

fn handle_set(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let mut env_override = None;
    let mut proj_override = None;
    let mut category = None;
    let mut is_secret = true;
    let mut positional = Vec::new();
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-e" | "--env" => {
                i += 1;
                env_override = Some(
                    args.get(i)
                        .ok_or_else(|| VaultError::Storage("Missing value for --env".into()))?
                        .clone(),
                );
            }
            "--project" => {
                i += 1;
                proj_override = Some(
                    args.get(i)
                        .ok_or_else(|| VaultError::Storage("Missing value for --project".into()))?
                        .clone(),
                );
            }
            "-c" | "--category" => {
                i += 1;
                category = Some(
                    args.get(i)
                        .ok_or_else(|| VaultError::Storage("Missing value for --category".into()))?
                        .clone(),
                );
            }
            "--plain" => is_secret = false,
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    let (explicit_proj, key, inline_value) = match (proj_override, positional.len()) {
        (Some(p), 1) => (Some(p), positional[0].clone(), None),
        (Some(p), 2) => (Some(p), positional[0].clone(), Some(positional[1].clone())),
        (None, 1) => (None, positional[0].clone(), None),
        (None, 2) => {
            if state.active_project.is_some() {
                (None, positional[0].clone(), Some(positional[1].clone()))
            } else {
                (Some(positional[0].clone()), positional[1].clone(), None)
            }
        }
        (None, 3) => (
            Some(positional[0].clone()),
            positional[1].clone(),
            Some(positional[2].clone()),
        ),
        _ => {
            return Err(VaultError::Storage(
                "Usage: set [project] <KEY> [VALUE] [-e <env>] [--plain] [--category <cat>]".into(),
            ))
        }
    };

    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = env_override.unwrap_or_else(|| state.active_env.clone());

    let value = match inline_value {
        Some(v) => SecretString::from(v),
        None => {
            let prompt = format!("  Value for {} (hidden): ", key);
            let hidden = ops::prompt_hidden(&prompt);
            SecretString::from(hidden.to_string())
        }
    };

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let created_project = ops::mutate_session_vault(
        &state.engine,
        &mut guard,
        &mut state.last_payload_nonce,
        |vault, now| {
            ops::upsert_variable_with_category(
                vault,
                &project,
                &env_name,
                &key,
                value,
                (is_secret, category),
                now,
            )
        },
    )?;
    drop(guard);

    if created_project {
        state.active_project = Some(project.clone());
        style::print_ok(&format!("Created and selected project '{}'", project));
    }
    style::print_ok(&format!(
        "Set '{}{}{}' in {}{}{} [{}]",
        style::BOLD,
        key,
        style::RESET,
        style::MAGENTA,
        project,
        style::RESET,
        env_name
    ));
    Ok(Flow::Continue)
}

fn handle_delete_var(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let parsed = parse_env_and_positional(args)?;
    let (explicit_proj, key) = match (parsed.project, parsed.positional.len()) {
        (Some(p), 1) => (Some(p), parsed.positional[0].clone()),
        (None, 1) => (None, parsed.positional[0].clone()),
        (None, 2) => (
            Some(parsed.positional[0].clone()),
            parsed.positional[1].clone(),
        ),
        _ => {
            return Err(VaultError::Storage(
                "Usage: delete [project] <KEY> [-e <env>]".into(),
            ))
        }
    };

    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = parsed.env.unwrap_or_else(|| state.active_env.clone());

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let removed = ops::mutate_session_vault(
        &state.engine,
        &mut guard,
        &mut state.last_payload_nonce,
        |vault, now| {
            let proj = vault
                .get_project_by_name_mut(&project)
                .ok_or_else(|| VaultError::ProjectNotFound(project.clone()))?;
            proj.remove_variable(&env_name, &key, now)
        },
    )?;

    if !removed {
        return Err(VaultError::SecretNotFound(key));
    }
    style::print_ok(&format!(
        "Deleted '{}' from {}{}{} [{}]",
        key,
        style::MAGENTA,
        project,
        style::RESET,
        env_name
    ));
    Ok(Flow::Continue)
}

fn handle_import(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let parsed = parse_env_and_positional(args)?;
    let (explicit_proj, file_path) = match (parsed.project, parsed.positional.len()) {
        (Some(p), 1) => (Some(p), PathBuf::from(&parsed.positional[0])),
        (None, 1) => (None, PathBuf::from(&parsed.positional[0])),
        (None, 2) => (
            Some(parsed.positional[0].clone()),
            PathBuf::from(&parsed.positional[1]),
        ),
        _ => {
            return Err(VaultError::Storage(
                "Usage: import [project] <file.env> [-e <env>]".into(),
            ))
        }
    };

    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = parsed.env.unwrap_or_else(|| state.active_env.clone());
    let content =
        Zeroizing::new(std::fs::read_to_string(&file_path).map_err(|e| {
            VaultError::Storage(format!("Failed to read file {:?}: {}", file_path, e))
        })?);

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let (created_project, count) = ops::mutate_session_vault(
        &state.engine,
        &mut guard,
        &mut state.last_payload_nonce,
        |vault, now| ops::import_env_into_vault(vault, &project, &env_name, &content, now),
    )?;
    drop(guard);

    if created_project {
        state.active_project = Some(project.clone());
        style::print_ok(&format!("Created and selected project '{}'", project));
    }
    style::print_ok(&format!(
        "Imported {} variables into {}{}{} [{}] from {:?}",
        count,
        style::MAGENTA,
        project,
        style::RESET,
        env_name,
        file_path
    ));
    Ok(Flow::Continue)
}

fn handle_export(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let mut env_override = None;
    let mut proj_override = None;
    let mut out_file = None;
    let mut positional = Vec::new();
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "-e" | "--env" => {
                i += 1;
                env_override = Some(
                    args.get(i)
                        .ok_or_else(|| VaultError::Storage("Missing value for --env".into()))?
                        .clone(),
                );
            }
            "--project" => {
                i += 1;
                proj_override = Some(
                    args.get(i)
                        .ok_or_else(|| VaultError::Storage("Missing value for --project".into()))?
                        .clone(),
                );
            }
            "-o" | "--out" => {
                i += 1;
                out_file =
                    Some(PathBuf::from(args.get(i).ok_or_else(|| {
                        VaultError::Storage("Missing value for --out".into())
                    })?));
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    let explicit_proj = proj_override.or_else(|| positional.first().cloned());
    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = env_override.unwrap_or_else(|| state.active_env.clone());

    let exported = {
        let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        let vault = guard.vault()?;
        ops::export_env_string(vault, &project, &env_name)?
    };

    match out_file {
        Some(path) => ops::export_env_to_private_file(&path, &project, &env_name, &exported)?,
        None => print!("{}", *exported),
    }
    Ok(Flow::Continue)
}

fn handle_backup(state: &InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let dest = args
        .first()
        .ok_or_else(|| VaultError::Storage("Usage: backup <destination-path>".into()))?;
    let path = PathBuf::from(dest);
    state.engine.create_backup(&path)?;
    style::print_ok(&format!("Encrypted backup created at {:?}", path));
    Ok(Flow::Continue)
}

fn handle_run(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let mut env_override = None;
    let mut proj_override = None;
    let mut cmd_start = 0;

    while cmd_start < args.len() {
        match args[cmd_start].as_str() {
            "--" => {
                cmd_start += 1;
                break;
            }
            "-e" | "--env" => {
                cmd_start += 1;
                env_override = Some(
                    args.get(cmd_start)
                        .ok_or_else(|| VaultError::Storage("Missing value for --env".into()))?
                        .clone(),
                );
                cmd_start += 1;
            }
            "--project" => {
                cmd_start += 1;
                proj_override = Some(
                    args.get(cmd_start)
                        .ok_or_else(|| VaultError::Storage("Missing value for --project".into()))?
                        .clone(),
                );
                cmd_start += 1;
            }
            _ => break,
        }
    }

    let command = &args[cmd_start..];
    if command.is_empty() {
        return Err(VaultError::Storage(
            "Usage: run [--project <name>] [-e <env>] [--] <command> [args...]".into(),
        ));
    }

    let project = state.resolve_project(proj_override.as_deref())?;
    let env_name = env_override.unwrap_or_else(|| state.active_env.clone());

    let vars = {
        let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        guard.get_process_environment(&project, &env_name)?
    };

    let code = ops::spawn_injected_command(&project, &env_name, vars, command)?;
    if code != 0 {
        style::print_warn(&format!("Command exited with code {}", code));
    }
    Ok(Flow::Continue)
}

fn handle_shell(state: &mut InteractiveState, args: &[String]) -> VaultResult<Flow> {
    let parsed = parse_env_and_positional(args)?;
    let explicit_proj = parsed
        .project
        .or_else(|| parsed.positional.first().cloned());
    let project = state.resolve_project(explicit_proj.as_deref())?;
    let env_name = parsed.env.unwrap_or_else(|| state.active_env.clone());

    let vars = {
        let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        guard.get_process_environment(&project, &env_name)?
    };

    let code = ops::spawn_injected_shell(&project, &env_name, vars)?;
    style::print_ok(&format!(
        "Exited injected shell (code {}). Back in Keepr.",
        code
    ));
    Ok(Flow::Continue)
}

fn print_interactive_help() {
    println!(
        "\n{}{}  Keepr Interactive Commands{}\n",
        style::BOLD,
        style::CYAN,
        style::RESET
    );
    let rows = [
        (
            "projects",
            "List projects (`projects create <name>`, `projects delete <name>`)",
        ),
        ("create <name>", "Create a new project and select it"),
        (
            "delete-project <name>",
            "Permanently delete a project (asks confirmation)",
        ),
        (
            "use <name|#> [env]",
            "Select active project by name or index, and optional env",
        ),
        (
            "env <name>",
            "Switch active environment (`development`, `staging`, `production`)",
        ),
        (
            "list [-r]",
            "List variables in active project (`-r` / `--reveal` shows values)",
        ),
        ("get <KEY>", "Print the value of a single key"),
        (
            "set <KEY> [VAL]",
            "Set a variable (omit VAL to enter hidden input, safe from history)",
        ),
        ("delete <KEY>", "Remove a key from the active project/env"),
        ("import <file>", "Import variables from a .env file"),
        (
            "export [--out <file>]",
            "Export variables as .env (stdout or private file)",
        ),
        (
            "shell",
            "Open a terminal with active project's secrets injected in RAM",
        ),
        (
            "run <cmd> [args...]",
            "Run any command directly with active project's secrets",
        ),
        (
            "status",
            "Show vault details, NTFS ACL lock status, and auto-lock countdown",
        ),
        ("backup <dest>", "Create a private encrypted vault backup"),
        ("verify", "Verify container encryption & payload integrity"),
        (
            "lock",
            "Lock session & zeroize DEK immediately without exiting",
        ),
        (
            "clear / help / exit",
            "Clear screen, show this help, or lock & exit cleanly",
        ),
    ];
    for (cmd, desc) in rows {
        println!("  {}{:<23}{} {}", style::BOLD, cmd, style::RESET, desc);
    }
    println!();
}

pub fn parse_command_line(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if q == '"' && ch == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    if next == '"' || next == '\\' {
                        current.push(next);
                        i += 1;
                    } else {
                        current.push(ch);
                    }
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                ' ' | '\t' | '\r' | '\n' => {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                }
                '\'' | '"' => {
                    quote = Some(ch);
                    in_token = true;
                }
                other => {
                    current.push(other);
                    in_token = true;
                }
            },
        }
        i += 1;
    }

    if let Some(q) = quote {
        return Err(format!("Unclosed quote ({}) in command", q));
    }
    if in_token {
        tokens.push(current);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use vault_core::lifecycle::Lifecycle;

    #[test]
    fn parses_quoted_commands_and_windows_paths_cleanly() {
        let tokens =
            parse_command_line(r#"import "C:\Users\R.K Singh\project\.env.local" -e staging"#)
                .unwrap();
        assert_eq!(
            tokens,
            vec![
                "import",
                r"C:\Users\R.K Singh\project\.env.local",
                "-e",
                "staging"
            ]
        );

        let run_tokens = parse_command_line(r#"run python -c 'print("hello world")'"#).unwrap();
        assert_eq!(
            run_tokens,
            vec!["run", "python", "-c", r#"print("hello world")"#]
        );

        assert!(parse_command_line(r#"set KEY "unclosed"#).is_err());
    }

    #[test]
    fn interactive_state_syncs_and_mutates_without_clobbering() {
        let dir = tempdir().unwrap();
        let vault_path = dir.path().join("interactive.devvault");
        let engine = StorageEngine::new(&vault_path);
        let other = StorageEngine::new(&vault_path);

        let password = "interactive-secret-pw-123";
        let (vid, mut header, dek, _, ct) =
            Lifecycle::initialize_vault(password, None, 100).unwrap();
        engine.commit_atomic(&vid, &header, &ct).unwrap();

        let mut state = InteractiveState::new(engine, None);
        {
            let (_, loaded_header, loaded_dek, loaded_vault) =
                ops::unlock_vault(&state.engine, Some(password.into()), None).unwrap();
            let mut guard = state.session.lock().unwrap();
            guard.unlock(vid, loaded_dek, loaded_vault).unwrap();
            state.last_payload_nonce = Some(loaded_header.payload_nonce);
        }

        {
            let _lock = other.lock_writer().unwrap();
            let mut disk_vault = vault_core::models::Vault::new(vid);
            disk_vault
                .add_project(Project::new("desktop-proj", None, 101).unwrap())
                .unwrap();
            let ct2 =
                Lifecycle::seal_payload_v2(&mut header, &vid, &dek, &disk_vault, 101).unwrap();
            other.commit_atomic(&vid, &header, &ct2).unwrap();
        }

        let resolved = state.resolve_project(None).unwrap();
        assert_eq!(resolved, "desktop-proj");

        let stdin = io::stdin();
        let exec = |st: &mut InteractiveState, line: &str| {
            let toks = parse_command_line(line).unwrap();
            dispatch_interactive_command(st, &toks, &stdin)
        };

        exec(&mut state, "create cli-app").unwrap();
        assert_eq!(state.active_project.as_deref(), Some("cli-app"));
        exec(&mut state, "env staging").unwrap();
        assert_eq!(state.active_env, "staging");
        exec(&mut state, "set API_TOKEN token-789").unwrap();
        exec(&mut state, "list -r").unwrap();
        exec(&mut state, "get API_TOKEN").unwrap();
        exec(&mut state, "use 1 development").unwrap();
        assert_eq!(state.active_env, "development");

        assert!(exec(&mut state, "nonexistent-cmd").is_err());

        assert!(matches!(exec(&mut state, "lock").unwrap(), Flow::Continue));
        assert!(!state.is_unlocked());
        assert!(matches!(exec(&mut state, "exit").unwrap(), Flow::Exit));

        let (_, _, _, final_vault) =
            ops::unlock_vault(&other, Some(password.into()), None).unwrap();
        let vars = final_vault
            .get_project_by_name("cli-app")
            .unwrap()
            .get_environment_variables("staging")
            .unwrap();
        assert_eq!(vars[0].key, "API_TOKEN");
        assert_eq!(vars[0].value.expose_secret(), "token-789");
    }
}
