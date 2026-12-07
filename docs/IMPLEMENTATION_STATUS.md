# Keepr / DevVault Implementation Status

| Component | Target Crate | Status | Test Coverage | Notes |
| :--- | :--- | :---: | :---: | :--- |
| **Workspace Architecture** | Root `Cargo.toml` | Implemented | Verified | 7 library crates + CLI + Tauri Desktop + integration suite |
| **Typed Key Types** | `vault-crypto` | Implemented | Verified | Typed DEK, KEK, RecoveryKey with `ZeroizeOnDrop`, CSPRNG `generate_secret_string` and `generate_key_file_bytes` |
| **Argon2id KDF** | `vault-crypto` | Implemented | Verified | RFC 9106 bounds strictly enforced + HKDF-SHA256 |
| **AEAD Encryption** | `vault-crypto` | Implemented | Verified | XChaCha20-Poly1305 with OS CSPRNG nonces |
| **Key Wrapping & AAD (v1/v2)** | `vault-crypto` | Implemented | Verified | Domain-separated AADs including `windows_hello_wrap_aad` and `payload_aad_v2` (header hash) |
| **File Format Parser (v1/v2)** | `vault-core` | Implemented | Verified | Magic `DEVV`, CBOR metadata, `WindowsHelloSlot`, v1->v2 seamless upgrade |
| **Recovery Engine** | `vault-crypto` | Implemented | Verified | 256-bit Base32 + CRC16 checksum validation |
| **Key Lifecycle & Windows Hello** | `vault-core` | Implemented | Verified | Password change, recovery rotation, DEK rotation (clears WH slot), WH enroll/unlock/disable |
| **Storage Engine** | `vault-storage` | Implemented | Verified | Atomic commit via temp file + `sync_all` + unified `vault_core::format` |
| **Data Models & .env Parser** | `vault-core` | Implemented | Verified | Pure Rust `.env` AST parser without shell evaluation |
| **Session Manager & Watchdog** | `vault-session` | Implemented | Verified | Single owner of DEK + proactive 5s backend expiry sweep |
| **Windows Platform & Hello** | `vault-platform` | Implemented | Verified | Restrictive NTFS ACLs, atomic private writes, Windows `PATHEXT` command lookup, `VirtualLock`+`zeroize`, `WDA_EXCLUDEFROMCAPTURE`, WTS/power lock monitor, `KeyCredentialManager` Passport KSP + CNG verification |
| **Terminal UI (Windows)** | `vault-tui` | Implemented | Verified | Native Ratatui + Crossterm TUI (`vault tui`), fixed masks, timed single reveal, `Ctrl+G` generator, `.env` preview, child runner, persisted non-sensitive `tui-prefs.json` |
| **CLI Application** | `apps/cli` | Implemented | Verified | Clap CLI supporting v1 & v2 vaults, interactive REPL, `vault tui`, `vault keygen`, `vault generate`, process env injection |
| **Desktop UI & Tauri Backend** | `apps/desktop` | Implemented | Typechecked & Built | React + TypeScript + ReUI + code-split ECharts/Three.js + Tauri v2 strict CSP + Windows Hello UI & OS lock sync |
| **CI/CD & Dependency Hygiene** | `.github/` | Implemented | Configured | CI formatting/Clippy (`-D warnings`)/tests/build, Windows CD release bundling with `SHA256SUMS.txt`, weekly `dependabot.yml` |
