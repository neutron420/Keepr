<div align="center">

<img src="./docs/assets/keepr-logo-3d.png" alt="Keepr 3D Logo" width="148" />

# Keepr

**Local-First, Zero-Cloud Developer Secrets Vault for Windows**

<p>
  Store, organize, inspect, and inject environment variables and application secrets from a single authenticated encrypted container - accessible via a <strong>Desktop Application</strong>, native <strong>Terminal UI (TUI)</strong>, and <strong>CLI</strong>.
</p>

<p>
  <img src="https://img.shields.io/badge/Rust-%23DE3F24?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Tauri-%2324C8D8?logo=tauri&logoColor=white" alt="Tauri" />
  <img src="https://img.shields.io/badge/React-%2320232A?logo=react&logoColor=%2361DAFB" alt="React" />
  <img src="https://img.shields.io/badge/TypeScript-%233178C6?logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Tailwind_CSS-%2306B6D4?logo=tailwindcss&logoColor=white" alt="Tailwind CSS" />
  <img src="https://img.shields.io/badge/Vite-%23646CFF?logo=vite&logoColor=white" alt="Vite" />
  <img src="https://img.shields.io/badge/Ratatui_TUI-%23059669?logo=gnubash&logoColor=white" alt="Ratatui TUI" />
  <img src="https://img.shields.io/badge/Windows_10_%2F_11-%230078D6" alt="Windows 10 and 11" />
  <img src="https://img.shields.io/badge/XChaCha20_%2B_Argon2id-%236B4FBB" alt="XChaCha20 and Argon2id" />
  <img src="https://img.shields.io/badge/100%25_Offline-%2316A34A" alt="100% Offline" />
  <a href="./LICENSE"><img src="https://img.shields.io/badge/Apache_2.0-%23D22128?logo=apache&logoColor=white" alt="Apache 2.0 License" /></a>
</p>

<p>
  <a href="#what-is-keepr">What Is Keepr?</a> •
  <a href="#who-is-it-for">Who Is It For?</a> •
  <a href="#three-interfaces-one-vault">Interfaces</a> •
  <a href="#architecture--cryptography">Architecture & Crypto</a> •
  <a href="#workspace-layout">Workspace</a> •
  <a href="#cli--tui-quick-start">Quick Start</a> •
  <a href="#build-from-source">Build</a> •
  <a href="#security-guarantees--limitations">Security</a> •
  <a href="#contact--maintainer">Contact</a> •
  <a href="#license">License</a>
</p>

</div>

---

## What Is Keepr?

**Keepr** is an open-source, offline-first developer secrets manager designed specifically around security and ergonomics on Windows 10 and Windows 11. Instead of leaving plaintext `.env` files scattered across repositories or uploading credentials to remote cloud SaaS vaults, Keepr seals all of your projects, environments, API keys, database URLs, and configuration variables inside a single cryptographically authenticated container (`.devvault`) on your own NTFS filesystem.

Every runtime surface - Desktop GUI (`keepr.exe`), Terminal UI (`vault tui`), interactive shell (`vault`), and scripted CLI (`vault <command>`) - shares the exact same Rust core cryptography, container format, file locking, and OS hardening guarantees. Once built and installed, **Keepr requires zero internet access at runtime**.

---

## Who Is It For?

Developers and small teams constantly handle high-risk credentials during local development:

- **Third-Party API Credentials** - OpenAI, Stripe, GitHub, and webhook signing secrets
- **Connection Strings & DSNs** - Local, staging, and production PostgreSQL / Redis / queue URLs
- **Signing Keys & Local Tokens** - JWT secrets, OAuth client secrets, and service credentials
- **Multi-Environment `.env` Files** - Keeping `development`, `staging`, `production`, or custom environments clean without plaintext files sitting on disk

Traditional workflows introduce well-known failure modes:
1. **Plaintext `.env` Sprawl** - Accidental Git commits, unencrypted backup syncs, or leftover shell exports leaking secrets.
2. **Cloud SaaS Lock-In** - Requiring accounts, network availability, subscription tiers, and trusting remote multi-tenant databases.
3. **Basic OS Keychains** - Lack project/environment grouping, conflict-aware `.env` import/export, recovery workflows, and process-level env injection.

Keepr keeps everything **local, auditable, fast, and recoverable offline**.

---

## Three Interfaces, One Vault

All three interfaces read and write the exact same vault container (`%APPDATA%\Keepr\vault.devvault` by default, or any path via `--vault-file` / `$KEEPR_PATH`), protected by single-writer filesystem locks (`StorageEngine::lock_writer`) so external writes never silently clobber concurrent edits.

| Interface | Command / Binary | Built With | Best Used For |
| :--- | :--- | :--- | :--- |
| **Desktop App** | `keepr.exe` | Tauri v2, React 18, TypeScript, Tailwind CSS | Visual workspace management, quick overview, project editing, and desktop workflow |
| **Terminal UI (TUI)** | `vault tui` | Native Rust (`ratatui` 0.30, `crossterm` 0.29) | Keyboard-first terminal workflow inside Windows Terminal with command palette (`Ctrl+K`), fixed masks, timed reveals, `.env` preview import, and command runner |
| **CLI & Interactive Shell** | `vault` / `vault <cmd>` | Native Rust (`clap` 4.5, `zeroize`) | One-shot scripts, automation, `.env` import/export, backup/verify, and direct child process secret injection (`vault run`) |

---

## Key Capabilities

- **Zero-Cloud & Offline by Design**: No telemetry, no analytics, no remote database, no background network calls during operation.
- **Authenticated Encryption Container (`DEVV v2`)**: Single encrypted binary file authenticating both metadata headers (via CBOR digest bound into AEAD AAD) and vault payloads.
- **Optional Second Factor (Key-File)**: Combine a Master Password (`>= 12` chars) with an independent key-file so neither factor alone can derive the wrapping key.
- **Deterministic Offline Recovery (`DV1-...`)**: 256-bit CSPRNG recovery secret encoded in Crockford Base32 with CRC-16 checksum verification and one-click/command rotation.
- **Safe Credential Rotation**: `change_master_password` re-wraps the Data Encryption Key (DEK) securely without touching secret history.
- **Project, Environment & Variable Organization**: First-class `development`, `staging`, and `production` environments plus custom environments, categories/tags, project rename, and metadata-only search in the TUI.
- **Hardened `.env` Engine (`EnvParser`)**: AST-based `.env` parser and serializer supporting single/double quotes, comments, multiline values, and zero shell command evaluation.
- **Direct Process Env Injection (`vault run` / TUI Runner)**: Spawns child processes cleanly without shell string interpolation, strips Keepr credentials (`KEEPR_PASSWORD`, `DEVVAULT_PASSWORD`, `KEEPR_KEY_FILE`, `DEVVAULT_KEY_FILE`), blocks reserved host/loader variables (`PATH`, `COMSPEC`, `NODE_OPTIONS`, `KEEPR_*`, etc.), zeroizes injected maps right after process spawn, and never leaves `.env` files behind.
- **Crash-Safe Atomic Commits & Backups**: Dual-stage atomic temporary writes (`commit_atomic`), verified backup creation/inspection/restore, and stale temp file cleanup.
- **Windows Platform Security**: Windows NTFS owner-only DACLs (`Current User + SYSTEM`) via `create_private_file`, `VirtualLock`-pinned `SessionKey` buffers, zeroize-on-drop memory cleanup, and automatic lock hooks on Windows desktop lock/logoff/sleep (`WM_WTSSESSION_CHANGE` & `PBT_APMSUSPEND`).

---

## Architecture & Cryptography

### System Layering

```text
+----------------------------------------------------------------------------------+
|                                  Presentation                                    |
|     Desktop UI (Tauri + React)  |   Native TUI (vault tui)   |   CLI (vault.exe) |
+---------------------------------+----------------------------+-------------------+
                                  |                            |
                                  v                            v
+----------------------------------------------------------------------------------+
|                           Keepr Rust Application Core                            |
|  +-----------------------+  +-----------------------+  +-----------------------+ |
|  |     vault-session     |  |      vault-core       |  |     vault-crypto      | |
|  |  Idle Timeout / State |  | DEVV Format v1 & v2   |  | Argon2id + HKDF-SHA256| |
|  |  VirtualLock Session  |  | Lifecycle / Models    |  | XChaCha20-Poly1305    | |
|  |  RAM Process Env Map  |  | Safe .env AST Parser  |  | Crockford Recovery    | |
|  +-----------------------+  +-----------------------+  +-----------------------+ |
|  +----------------------------------+  +---------------------------------------+ |
|  |          vault-storage           |  |            vault-platform             | |
|  | Lock Writer / Atomic Commits     |  | Windows NTFS DACLs (User + SYSTEM)    | |
|  | Verified Backups & Restore       |  | VirtualLock / Session Lock Monitor    | |
|  +----------------------------------+  +---------------------------------------+ |
+----------------------------------------------------------------------------------+
                                           |
                                           v
+----------------------------------------------------------------------------------+
|                         Local Encrypted Vault Container                          |
|                   %APPDATA%\Keepr\vault.devvault  (NTFS ACL)                     |
+----------------------------------------------------------------------------------+
```

### Cryptographic Specification Summary

| Layer | Algorithm / Mechanism | Implementation Details |
| :--- | :--- | :--- |
| **Password KDF** | **Argon2id** | Default `64 MiB` memory (`65536 KiB`), `3` iterations, `4` parallelism, `32-byte` CSPRNG salt (enforced validation bounds: `32 MiB–1024 MiB`, `t=1..20`, `p=1..16`) |
| **Domain Separation** | **HKDF-SHA256** | Derives subkeys strictly separated by purpose; mixes optional key-file bytes cleanly when configured |
| **AEAD Encryption** | **XChaCha20-Poly1305** | `24-byte` CSPRNG nonces for DEK wrapping slots and vault payloads; binds `vault_id`, format/schema version, generation, and v2 CBOR header SHA-256 into AAD |
| **Memory Protection** | **Zeroize + `VirtualLock`** | `SessionKey` locks the active DEK page in physical Windows RAM (`VirtualLock`), zeroizes buffers on drop/lock/expiry, and redacts `Debug`/`Display` |
| **Recovery Key Slot** | **Crockford Base32 + CRC-16** | `256-bit` recovery key formatted as `DV1-...` with error-tolerant character normalization and checksum verification |

---

## Workspace Layout

```text
keepr/
├── apps/
│   ├── cli/                     # `vault` binary (subcommands, interactive shell, `vault tui` launcher)
│   └── desktop/                 # Tauri v2 desktop app (React + TypeScript + src-tauri backend)
├── crates/
│   ├── vault-common/            # Shared IDs, VaultError / VaultResult, redacted SecretString
│   ├── vault-crypto/            # Argon2id, HKDF-SHA256, XChaCha20-Poly1305, recovery keys, zeroize helpers
│   ├── vault-core/              # DEVV binary v1/v2 container format, Lifecycle, Vault/Project models, EnvParser
│   ├── vault-storage/           # File writer locking, atomic commits, stale cleanup, backup/restore
│   ├── vault-session/           # SessionManager, idle auto-lock timeout, locked SessionKey wrapper
│   ├── vault-platform/          # Windows NTFS DACLs, VirtualLock memory pinning, OS lock/sleep monitor, Hello slot
│   └── vault-tui/               # Native Rust TUI (Ratatui + Crossterm) exclusively targeting Windows 10/11
├── docs/                        # Architecture, crypto spec, threat model, ADRs, CLI & TUI guides
├── tests/integration/           # End-to-end cryptographic, property, and storage fault-injection tests
├── .github/workflows/           # CI (tests, clippy, frontend build) & Windows release CD workflows
├── Cargo.toml                   # Workspace manifest (v0.1.0, edition 2021, Apache-2.0)
└── LICENSE                      # Apache License, Version 2.0
```

---

## CLI & TUI Quick Start

Install the `vault` binary locally after building:

```powershell
cargo install --path apps/cli
```

### Interactive Modes

```powershell
# Launch the full-screen interactive Terminal User Interface (Windows 10/11)
vault tui

# Launch the command-prompt interactive shell
vault

# Point TUI or CLI at a custom vault or key-file
vault --vault-file C:\secrets\work.devvault --key-file C:\secrets\master.key tui
```

### Essential CLI Commands

```powershell
# Initialize a new encrypted vault interactively
vault setup

# Check container format, generation, and KDF metadata
vault status

# List projects and inspect variable keys in development/staging/production
vault projects
vault list my-web-app --env development

# Store a secret (omitting value prompts cleanly without echo)
vault set my-web-app DATABASE_URL

# Import an existing .env file safely
vault import my-web-app .env.local --env development

# Spawn a child command with secrets injected solely in memory (no .env file written)
vault run my-web-app -- npm.cmd run dev

# Export variables privately to disk (enforces owner-only NTFS ACL)
vault export my-web-app --out .env.export

# Create an authenticated backup copy & verify vault integrity
vault backup C:\Backups\vault-backup.devvault
vault verify
```

For complete TUI keyboard shortcuts, screen workflows, and terminal security notes, see [`docs/TUI_GUIDE.md`](./docs/TUI_GUIDE.md).

---

## Supported Platforms

| Platform | Target Status | Notes |
| :--- | :---: | :--- |
| **Windows 10 (1903+) & Windows 11 (`x86_64`)** | **Supported (Primary)** | NTFS owner-only ACLs, `VirtualLock` memory protection, `WM_WTSSESSION_CHANGE` auto-lock, Desktop (`keepr.exe`), TUI (`vault tui`), and CLI (`vault.exe`). |
| **Linux / macOS** | Not Targeted Yet | Desktop/CLI/TUI are built and verified for Windows; TUI enforces Windows target compilation. |

---

## Build from Source

### Prerequisites (Windows)

- **Rust Stable Toolchain** (`cargo` + `rustc`, 2021 edition)
- **Visual Studio C++ Build Tools** (MSVC linker & Windows SDK)
- **Node.js 20 LTS** *(only required when building the React frontend in `apps/desktop`)*

### Build & Test Commands

```powershell
# Clone repository
git clone https://github.com/neutron420/Keepr.git
cd Keepr

# Run tests across all workspace crates (crypto, storage, session, core, TUI, CLI, desktop backend)
cargo test --workspace

# Run targeted TUI security & rendering integration tests
cargo test -p vault-tui

# Lint workspace crates
cargo clippy --workspace --all-targets

# Build optimized release CLI & TUI binary (target/release/vault.exe)
cargo build --release -p vault-cli

# (Optional) Build Desktop frontend + full release workspace
cd apps/desktop
npm ci
npm run build
cd ..\..
cargo build --workspace --release
```

Automated checks run via GitHub Actions in [`.github/workflows/ci.yml`](./.github/workflows/ci.yml) on every push/PR to `main`, and tagged releases (`v*`) package Windows artifacts via [`.github/workflows/cd.yml`](./.github/workflows/cd.yml).

---

## Security Guarantees & Limitations

- **Zero Demo or Default Credentials**: Keepr ships zero pre-populated vaults, demo secrets, or default passwords. Every installation starts uninitialized until the user creates their own salted `DEVV v2` container locally (`%APPDATA%\Keepr\vault.devvault`).
- **Password Strength, Key-File ACL Audit & Unlock Backoff**: Vault setup and password rotation enforce `>= 12` characters and reject repeated, sequential, or common weak passwords; externally supplied `--key-file` paths are audited for overly broad NTFS permissions; interactive CLI, TUI, and Desktop apply exponential unlock cooldowns after consecutive wrong credentials; and CLI `--out` exports warn on plaintext disk writes while still setting owner-only NTFS ACLs.
- **Developer Hygiene & CLI Safeguards**: Never hardcode fallback/demo secrets in application source code or commit `.env` / `.devvault` files. Keepr warns when secrets or `--password` flags are passed in shell history, blocks reserved execution variables (`PATH`, `COMSPEC`, `PATHEXT`, `NODE_OPTIONS`, `LD_PRELOAD`, `KEEPR_*`, `DEVVAULT_*`) from storage or child injection, and warns when opening persistent injected shells (`powershell`, `cmd`).
- **Same-User Malware Boundary**: As with any local user-space password manager, malware running with code execution under the same unlocked Windows user account can attach a debugger or read process memory.
- **Reveal & Webview Exposure**: Revealing a secret temporarily loads that value into display buffers (desktop webview DOM or TUI screen buffer); Keepr clears UI reveal buffers automatically on hide, timeout, navigation, or lock, while host OS screen capture and Windows Terminal GPU/scrollback state remain outside user-mode control.
- **Unpackaged Windows Hello Constraint**: Windows Hello hardware key binding via `KeyCredentialManager` requires MSIX/Sparse Package Identity; unpackaged CLI binaries (`vault.exe`) authenticate via Master Password, Key-File, and Recovery Code.
- **Offline Rollback**: Container generation numbers allow tampering/stale detection, though offline local files cannot prevent manual disk-level file replacement by a user with filesystem write access.

---

## Documentation Index

| Document | Topic |
| :--- | :--- |
| [`docs/ARCHITECTURE.md`](./docs/ARCHITECTURE.md) | System layers, crate boundaries, and trust guarantees |
| [`docs/CRYPTOGRAPHY.md`](./docs/CRYPTOGRAPHY.md) | Argon2id, HKDF-SHA256, XChaCha20-Poly1305, and recovery key specs |
| [`docs/VAULT_FORMAT.md`](./docs/VAULT_FORMAT.md) | `DEVV` binary container v1/v2 layout and AAD construction |
| [`docs/THREAT_MODEL.md`](./docs/THREAT_MODEL.md) | STRIDE threat matrix and security mitigations |
| [`docs/TUI_GUIDE.md`](./docs/TUI_GUIDE.md) | `vault tui` screens, keyboard shortcuts, and terminal safeguards |
| [`docs/CLI_SPECIFICATION.md`](./docs/CLI_SPECIFICATION.md) | Complete CLI subcommand taxonomy and usage |
| [`docs/WINDOWS_SECURITY.md`](./docs/WINDOWS_SECURITY.md) | Windows NTFS DACLs, memory pinning, and session lock integration |
| [`docs/RECOVERY_AND_BACKUP.md`](./docs/RECOVERY_AND_BACKUP.md) | Backup workflow and recovery operations |
| [`docs/KNOWN_LIMITATIONS.md`](./docs/KNOWN_LIMITATIONS.md) | Security boundaries and Windows Hello package constraints |
| [`docs/SECURITY.md`](./docs/SECURITY.md) | Security scope and reporting expectations |

---

## Contact & Maintainer

Questions, bug reports, security feedback, or general inquiries:

- **Email**: [fnaticritesh2004@gmail.com](mailto:fnaticritesh2004@gmail.com)
- **Repository**: [github.com/neutron420/Keepr](https://github.com/neutron420/Keepr)

Please report potential security vulnerabilities privately via email before public disclosure.

---

## License

Keepr is licensed under the **Apache License, Version 2.0**.  
See [`LICENSE`](./LICENSE) for the full license text.
