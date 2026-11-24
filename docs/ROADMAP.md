# DevVault Engineering Roadmap

## Phase 0: Discovery & Architecture (Completed)
- Full documentation suite, threat model, ADRs, and file format specifications.

## Phase 1: Rust Cryptographic Core & Storage (Current)
- Modular Cargo workspace (`vault-common`, `vault-crypto`, `vault-core`, `vault-storage`, `vault-session`, `vault-platform`).
- Argon2id, XChaCha20-Poly1305, HKDF, typed zeroized keys, atomic commits.

## Phase 2: CLI & IPC Engine
- Clap CLI, named pipe IPC protocol, child process environment injection.

## Phase 3: Tauri Desktop Application & React UI
- Hardened desktop shell, strictly allow-listed commands, professional developer dashboard.

## Phase 4: Pro Features & Offline Licensing
- Ed25519 offline license verification.
