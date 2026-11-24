# ADR-007: Tauri Desktop Security and Boundary Isolation

## Status
Accepted

## Context
Desktop webview frameworks (Tauri / Electron) are vulnerable to XSS and frontend compromises if the frontend possesses excessive capabilities or access to shell/filesystem commands.

## Decision
1. Apply strict Content Security Policy (CSP): disable `unsafe-eval`, disable `unsafe-inline`, block all remote script execution.
2. The React frontend is treated as an untrusted presentation layer:
   - No direct filesystem access.
   - No raw decryption API.
   - No storage of secrets in webview storage (`localStorage`, `sessionStorage`, `IndexedDB`).
3. Only strongly-typed, allow-listed Tauri commands are registered.

## Consequences
- XSS or UI vulnerabilities cannot extract keys or compromise the vault storage container.
