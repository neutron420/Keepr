# Keepr Security Policy

## 1. Security Philosophy

Keepr (formerly DevVault) is built with defense-in-depth principles across desktop, TUI, and CLI runtimes:
- Vault storage confidentiality and authenticity hold even if the raw encrypted container is copied.
- Secrets remain encrypted at rest (`DEVV v2`, XChaCha20-Poly1305 + Argon2id) and are never shipped with default passwords or pre-seeded demo keys.
- Plaintext secrets stay out of repository commits, shell command arguments, error messages, and terminal logs.
- Reserved host execution variables (`PATH`, `COMSPEC`, `NODE_OPTIONS`, `KEEPR_*`, `DEVVAULT_*`, etc.) are blocked from vault storage and filtered before spawning child processes.

---

## 2. Reporting a Vulnerability

We welcome responsible vulnerability disclosures and security reviews.

- **Primary Contact**: [fnaticritesh2004@gmail.com](mailto:fnaticritesh2004@gmail.com)
- **Repository**: [github.com/neutron420/Keepr](https://github.com/neutron420/Keepr)
- **Response Timeline**:
  - **Initial Acknowledgement**: Within 24 hours.
  - **Severity Assessment & Triage**: Within 72 hours.
  - **Status Updates**: Regularly until resolved.
  - **Patch Release & Coordinated Disclosure**: After verification and release packaging.

Please report potential vulnerabilities privately via email before opening public issues or pull requests.

---

## 3. Developer & End-User Secret Hygiene

When adopting or contributing to Keepr:
1. **No Hardcoded or Demo Secrets**: Never hardcode API keys, passwords, recovery codes, or demo vault credentials inside source code or examples. Repositories cloned from source contain zero vaults and zero pre-loaded secrets; every user runs `vault setup` or Desktop onboarding to initialize their own container.
2. **Avoid Shell History Leaks**: Prefer interactive hidden prompts (omit `--password` and omit inline `VALUE` in `vault set`), `vault import`, TUI (`vault tui`), or Desktop dialogs instead of passing secret values in command-line arguments recorded by PowerShell `PSReadLine`.
3. **Never Commit Sensitive Artifacts**: Never commit `.devvault`, `.key`, `.keyfile`, `.secret`, or plaintext `.env` files. Keepr's `.gitignore` excludes these patterns and CI rejects any tracked matches.
4. **Run Apps Directly via Memory Injection**: Prefer `vault run <project> -- <your-app>` (for example `npm.cmd run dev`, `python app.py`, or `cargo run`) rather than writing decrypted `.env` files to disk or leaving interactive secret-loaded shells open longer than needed.

---

## 4. Scope of Security Guarantees

### In-Scope
- Cryptographic vulnerabilities in key derivation, wrapping, key-file mixing, or payload encryption.
- Authenticated Associated Data (AAD) bypasses or ciphertext substitution attacks.
- Container format parsing overflows, memory safety flaws, or denial-of-service vectors.
- Plaintext secret leakage in terminal output, logs, command-line exposure, or child credential inheritance.
- Unlock cooldown enforcement, master password policy enforcement, and key-file NTFS permission auditing.
- Atomic commit race conditions, storage corruption, NTFS ACL mistakes, or crash-safety failures.

### Out-of-Scope
- Compromise of the host machine by malware or attackers with code execution under the same unlocked Windows account or administrative/SYSTEM privileges.
- Physical memory extraction via hardware debugging probes or cold-boot attacks.
- Shoulder-surfing or OS-level screen capture outside user-mode control.
- Loss of vault data due to losing both the Master Password (plus optional key-file) and the offline recovery code (`DV1-...`).
- Restoring older valid vault files on strictly offline machines (documented rollback limitation).

---

## 5. Supported Versions

| Version | Status | Security Support |
| :--- | :--- | :--- |
| `0.1.x` (Current Release Line) | Active Development | Best-effort security patches |
| `< 0.1.0` | Deprecated | None |
