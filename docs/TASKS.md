# DevVault Master Task Tracking

## Phase 0: Architecture, Threat Modeling & Documentation
- [x] Inspect workspace and environment
- [x] Setup Rust stable toolchain
- [x] Write `README.md`, `ARCHITECTURE.md`, `CRYPTOGRAPHY.md`, `VAULT_FORMAT.md`
- [x] Write `THREAT_MODEL.md`, `SECURITY.md`, `DATA_FLOW.md`, `PRIVACY.md`, `TESTING.md`
- [x] Write `CONTRIBUTING.md`, `RELEASE.md`, `SUPPORT.md`, `LICENSE`
- [x] Author all 14 Architecture Decision Records (`ADR-001` to `ADR-014`)
- [x] Write technical docs (`IPC_PROTOCOL.md`, `WINDOWS_SECURITY.md`, `CLI_SPECIFICATION.md`, etc.)
- [x] Document P0, P1, P2 risks and verify architecture invariants

## Phase A: Workspace & Typed Foundational Structures
- [x] Configure Cargo workspace root `Cargo.toml`
- [x] Create `vault-common` (typed errors, identifiers, secret wrappers, redaction)
- [x] Create `vault-crypto` skeleton (keys, KDF parameters, wrapping traits)
- [x] Create `vault-core` skeleton (models, projects, secrets)
- [x] Create `vault-storage` skeleton (storage traits, file format constants)
- [x] Create `vault-session` skeleton (session state, auth tokens)
- [x] Create `vault-platform` skeleton (windows platform abstraction)

## Phase B: Cryptographic Core Implementation
- [x] Typed Key management (`DataEncryptionKey`, `KeyEncryptionKey`, `RecoveryKey`)
- [x] Argon2id password derivation with strict bounds enforcement
- [x] Key-file HKDF-SHA256 extraction and combination
- [x] XChaCha20-Poly1305 payload encryption and decryption
- [x] DEK wrapping and unwrapping with domain-separated AAD
- [x] Binary envelope and deterministic CBOR serialization/deserialization
- [x] Unit tests for crypto core & adversarial tamper tests

## Phase C: Key Lifecycle & Recovery
- [x] 256-bit recovery code generation (Crockford Base32 + CRC-16 checksum)
- [x] Recovery-based vault unlock and DEK unwrapping
- [x] Master password change (DEK rewrapping without payload re-encryption)
- [x] Recovery code rotation
- [x] DEK rotation with full payload re-encryption

## Phase D: Storage Engine & Atomic Commits
- [x] Atomic file creation via temp files (`.tmp.<nonce>`)
- [x] Data flushing (`sync_all`) and atomic replacement
- [x] Restrictive NTFS permissions on creation
- [x] Generation management & crash recovery
- [x] Encrypted backup creation and integrity verification

## Phase E: Vault Data Model & .env Parser
- [x] Projects, environments, secrets data hierarchy
- [x] Secure `.env` parser (quoted values, multiline, comments, Unicode, escape sequences)
- [x] `.env` export and formatting
- [x] Duplicate key handling & malformed line reporting

## Phase F: Session Manager & Authorization
- [x] Unlocked session state owning active DEK
- [x] Automated idle lock timer
- [x] Explicit lock and zeroization
- [x] Authorization checks for secret access

## Phase G: Integration & Verification
- [x] Full end-to-end integration tests (32 tests passing)
- [x] Adversarial fault injection tests (tampered ciphertext, tampered AAD, cross-vault substitution)
- [x] Property-based tests (`proptest` for .env and recovery code roundtrips)
- [x] Clippy check with zero warnings (`-D warnings`)
- [x] Rustfmt code formatting compliance
- [x] End-to-end CLI verification with process environment injection
