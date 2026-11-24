# DevVault Changelog

All notable changes to DevVault will be documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-11-24

### Added
- Complete architecture documentation (`ARCHITECTURE.md`, `CRYPTOGRAPHY.md`, `VAULT_FORMAT.md`, `THREAT_MODEL.md`).
- 14 Architecture Decision Records (ADRs) defining core security and architecture invariants.
- Modular Cargo workspace containing:
  - `vault-common`: Typed IDs (`VaultId`, `ProjectId`, `SecretId`), `SecretString` container with zeroize and redacted `Debug`.
  - `vault-crypto`: Argon2id KDF with RFC 9106 parameter bounds, XChaCha20-Poly1305 AEAD, HKDF key combination, 256-bit recovery code engine with Crockford Base32 and CRC-16 checksum, domain-separated AADs.
  - `vault-core`: `Vault`, `Project`, `EnvironmentVariable` models, format parser (`DEVV` binary envelope + CBOR header), full key lifecycle (initialize, password unlock, recovery unlock, password change rewrap, recovery rotation, DEK rotation), pure Rust `.env` parser and serializer.
  - `vault-storage`: Dual-stage atomic commit storage engine (`.tmp.<nonce>` + `sync_all` + atomic rename), encrypted backups, corruption detection, stale temp file cleanup.
  - `vault-session`: `SessionManager` acting as the centralized in-memory custodian of unsealed DEK with idle timer auto-lock.
  - `vault-platform`: Windows NTFS restrictive ACL enforcement (`D:P(A;;FA;;;OW)(A;;FA;;;SY)`) and `VirtualLock` memory locking wrapper.
  - `apps/cli`: Full-featured `vault` CLI (`setup`, `status`, `projects`, `list`, `get`, `set`, `delete`, `import`, `export`, `backup`, `verify`, `run`).
  - `tests/integration`: 32 automated tests covering cryptographic edge cases, fault injection, adversarial tampering, proptest generative tests, and process execution.
