# ADR-001: Product Architecture and Zero-Cloud Philosophy

## Status
Accepted

## Context
Developers require secure management of credentials (API keys, tokens, `.env` files) without depending on remote cloud infrastructure, proprietary sync backends, or third-party servers that introduce cloud breach and compliance risks.

## Decision
DevVault will be built as an entirely local-first desktop application with:
1. No cloud databases (no Supabase, Firebase, Postgres, MongoDB, SQLite).
2. A single encrypted local binary vault container file.
3. A modular Rust backend separating presentation, session state, cryptography, and storage.
4. An offline CLI communicating via secure local OS IPC.

## Consequences
- **Positive**: Zero attack surface from network breaches; complete user sovereignty over data; operates in air-gapped environments.
- **Negative**: No automatic cross-device syncing without manual encrypted backups.
