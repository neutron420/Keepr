# ADR-008: CLI Process Execution and Secret Injection

## Status
Accepted

## Context
Developers require secret injection into child development processes (`npm run dev`, `docker compose up`) without creating plaintext `.env` files on disk or passing secrets in command-line arguments (which are visible in process listings).

## Decision
The `vault run <project> -- <cmd>` command:
1. Spawns the child process directly via operating system APIs (`CreateProcessW` on Windows).
2. Injects scoped environment variables directly into the child process's in-memory environment block.
3. Streams stdout/stderr transparently to the user's terminal.
4. Leaves zero temporary plaintext files on disk.

## Consequences
- Secrets are never visible in task managers or command-line strings.
- Process environment variables are accessible to child processes and their descendants, which is explicitly documented.
