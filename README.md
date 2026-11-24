# DevVault — Developer Secrets Vault

> A local-first, zero-cloud desktop secrets manager for developers. Designed with an open-source cryptographic core, zero server dependencies, and strict process-isolation execution.

---

## 1. Overview & Problem Statement

Developers constantly juggle sensitive credentials:
- Third-party API keys (OpenAI, Stripe, AWS, GitHub tokens)
- Database connection strings (`postgresql://...`)
- Cryptographic private keys and signing secrets
- Local development `.env` configurations

Current workflows expose developers to severe security risks:
1. **Plaintext `.env` sprawl**: Leaked secrets in Git commits, shell histories, and unencrypted filesystems.
2. **Cloud secrets managers**: Require online accounts, proprietary SaaS backends, continuous network connectivity, and risk central database breaches.
3. **OS-level keychains without developer workflow support**: Lack scoped project injection, `.env` import/export, and team-compatible recovery models.

**DevVault** solves this by providing a local-first, standalone desktop application and companion CLI. All vault data is sealed in a single encrypted binary container on your local machine using industry-standard authenticated cryptography.

---

## 2. Core Philosophy & Guarantees

- **No Cloud, No Accounts, No Database**: DevVault does not use Firebase, Supabase, PostgreSQL, MongoDB, Redis, or SQLite. No remote server stores or syncs your data.
- **Single Encrypted Vault Container**: All projects, environment variables, and metadata reside inside an authenticated, encrypted binary file protected by XChaCha20-Poly1305 and Argon2id.
- **Strict Key Separation**: Data Encryption Keys (DEKs) are never stored in plaintext and never derived directly from passwords without domain separation and wrapping.
- **No Secret Leakage via Process Execution**: The `vault run <project> -- <cmd>` CLI injects secrets directly into the target child process environment memory without creating plaintext `.env` files on disk or passing secrets via command-line arguments.
- **Open Cryptographic Foundations**: No custom or proprietary crypto. DevVault uses independently reviewed, standardized primitives (Argon2id, XChaCha20-Poly1305, HKDF-SHA256, OS CSPRNG).

---

## 3. Architecture at a Glance

```text
+--------------------------------------------------------------+
|                        User Interface                        |
|   React + TypeScript Desktop UI  |  DevVault CLI (vault.exe) |
+------------------------------+-------------------------------+
                               |
                               v
+--------------------------------------------------------------+
|                     Tauri v2 IPC / Named Pipe                |
|      Strict Command Allow-List, Request Nonce & Digest       |
+------------------------------+-------------------------------+
                               |
                               v
+--------------------------------------------------------------+
|                   DevVault Rust Core Engine                  |
|  +--------------------+  +--------------------------------+  |
|  |   vault-session    |  |          vault-crypto          |  |
|  |  Session Lifecycle |  | Argon2id / XChaCha20-Poly1305  |  |
|  |  DEK In-Memory     |  | HKDF / CSPRNG / Zeroize        |  |
|  +--------------------+  +--------------------------------+  |
|  +--------------------+  +--------------------------------+  |
|  |   vault-storage    |  |           vault-core           |  |
|  |  Atomic Commits    |  | Data Models / Projects / Keys  |  |
|  |  Crash Recovery    |  | .env Parser / Serializer       |  |
|  +--------------------+  +--------------------------------+  |
+--------------------------------------------------------------+
                               |
                               v
+--------------------------------------------------------------+
|                     Local Filesystem                         |
|        Single Encrypted Container (.devvault)                |
|        Strict Windows NTFS ACLs (Restricted to Current User) |
+--------------------------------------------------------------+
```

---

## 4. Key Features

1. **First-Time Master Setup**: Master password + independent 32-byte key-file authentication.
2. **Deterministic High-Entropy Recovery**: 256-bit recovery code with checksum transcription validation.
3. **Safe Master Password Changes**: Rewraps the Data Encryption Key (DEK) without re-encrypting the underlying vault payload.
4. **Project & Secret Management**: Organize environment variables by projects, environments (`development`, `staging`, `production`), and tags.
5. **Robust `.env` Engine**: RFC-compliant parser supporting multiline strings, escaped quotes, comments, and empty values without shell evaluation.
6. **Child Process Secret Injection**: Direct process spawning with injected environment variables.
7. **Crash-Safe Atomic Storage**: Dual-stage atomic commits preventing data loss on sudden power-off or OS crash.
8. **Automated Memory Hardening**: Zeroization on drop, memory locking, and no debug formatting of secret buffers.

---

## 5. CLI Usage Examples

```bash
# Display vault status
vault status

# Unlock vault session (desktop or session-assisted)
vault unlock

# List configured projects
vault projects

# List variables in a project
vault list my-web-app

# Import existing .env file into a project
vault import my-web-app .env.local

# Run a developer command with injected secrets (NO plaintext .env written)
vault run my-web-app -- npm.cmd run dev

# Export variables to stdout or file
vault export my-web-app --format env

# Trigger an authenticated local backup
vault backup C:\Users\User\Backups\vault-backup.bak

# Lock the vault immediately
vault lock
```

---

## 6. Supported Platforms

| Platform | Tier | Status | Notes |
| :--- | :---: | :---: | :--- |
| **Windows 10 / 11** | Tier 1 | Supported | Primary target. Named pipes IPC, NTFS ACLs, DPAPI integration hooks. |
| **Linux (x86_64 / arm64)** | Tier 2 | Planned | Future release. Unix domain sockets, permissions `0600`. |
| **macOS (Apple Silicon / Intel)** | Tier 2 | Planned | Future release. Keychain integration, POSIX permissions. |

---

## 7. Build Instructions

### Prerequisites
- **Rust Stable** (1.78+ recommended, 2021 edition)
- **Cargo** package manager
- **C++ Build Tools** (MSVC on Windows)

### Build the Rust Backend & CLI
```bash
# Clone the repository
git clone https://github.com/devvault/devvault.git
cd devvault

# Run test suite across all crates
cargo test --workspace

# Build optimized release binaries
cargo build --workspace --release
```

Binaries will be placed in `target/release/`:
- `vault.exe`: Command-line interface
- `devvault.exe`: Desktop application (Tauri backend)

---

## 8. Security Summary & Limitations

- **Not an Anti-Malware Boundary**: If an adversary runs arbitrary code as your user, they can inspect process memory or inject DLLs.
- **Webview Plaintext Boundaries**: When secrets are revealed in the UI, they enter React webview memory. The frontend clears secrets immediately on hide or lock.
- **Rollback Limitations**: As an offline local tool, DevVault cannot stop a user from restoring an older valid vault file from an external disk. Generation counters provide rollback detection, not hardware-enforced rollback prevention.

For comprehensive security analysis, see:
- [ARCHITECTURE.md](file:///c:/Users/R.K%20Singh/Desktop/vault/docs/ARCHITECTURE.md)
- [SECURITY.md](file:///c:/Users/R.K%20Singh/Desktop/vault/docs/SECURITY.md)
- [CRYPTOGRAPHY.md](file:///c:/Users/R.K%20Singh/Desktop/vault/docs/CRYPTOGRAPHY.md)
- [THREAT_MODEL.md](file:///c:/Users/R.K%20Singh/Desktop/vault/docs/THREAT_MODEL.md)
- [VAULT_FORMAT.md](file:///c:/Users/R.K%20Singh/Desktop/vault/docs/VAULT_FORMAT.md)

---

## 9. License

DevVault is licensed under the Apache 2.0 License or MIT License at your option. See [LICENSE](file:///c:/Users/R.K%20Singh/Desktop/vault/LICENSE) for details.
