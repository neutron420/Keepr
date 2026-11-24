# DevVault Security Findings & Risk Log

This document records security reviews, adversarial findings, and tracked mitigations throughout development.

## Logged Findings

| ID | Date | Severity | Component | Finding Description | Status | Mitigation / Resolution |
| :--- | :---: | :---: | :--- | :--- | :---: | :--- |
| **SEC-001** | 2026-11-24 | High | Storage | Risk of partial write during unexpected power loss if atomic rename is not preceded by `flush()` and `sync_all()`. | Resolved in Design | Storage engine mandates `sync_all()` on temp file before rename, and directory sync where supported. |
| **SEC-002** | 2026-11-24 | High | Crypto | Potential memory exhaustion attack if imported vault specifies arbitrary Argon2id memory costs. | Resolved in Design | Deserialization layer strictly bounds memory between 32 MiB and 1 GiB. |
| **SEC-003** | 2026-11-24 | Medium | IPC | Risk of client process impersonation on local Windows named pipe. | Resolved in Design | Server verifies client process token, user SID, process path, and checks cryptographic request hash before execution. |
| **SEC-004** | 2026-11-24 | Medium | Platform | Paging of sensitive master keys to disk in Windows `pagefile.sys`. | In Progress | Platform layer uses `VirtualLock` on Windows to deter paging sensitive key buffers. |
