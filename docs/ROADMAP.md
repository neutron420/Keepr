# DevVault Engineering Roadmap

## Phase 0: Discovery & Architecture (Completed)
- Full documentation suite, threat model, ADRs, and file format specifications.

## Phase 1: Rust Cryptographic Core & Storage (Current)
- Modular Cargo workspace (`vault-common`, `vault-crypto`, `vault-core`, `vault-storage`, `vault-session`, `vault-platform`).
- Argon2id, XChaCha20-Poly1305, HKDF, typed zeroized keys, atomic commits.

## Phase 2: CLI & IPC Engine
- Clap CLI, named pipe IPC protocol, child process environment injection.

## Phase 3: Tauri Desktop Application & React UI
- Hardened desktop shell, strictly allow-listed commands, professional developer dashboard, lazy-split frontend chunks.

## Phase 4: Native Windows TUI, CI/CD & Tooling
- Native Ratatui/Crossterm terminal interface (`vault tui`), CSPRNG secret/key-file generators, Windows `PATHEXT` child lookup, persistent non-sensitive TUI settings, `SHA256SUMS.txt` release artifacts, and Dependabot.

## Phase 5: Future Platform Expansion & Distribution
- Cross-platform keychain/POSIX adapters, Authenticode signing, and package manager manifests.
