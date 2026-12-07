# DevVault CLI Specification

## 1. Command Taxonomy

```text
vault <COMMAND>

Commands:
  setup     Initialize a new encrypted vault container
  unlock    Authenticate and unlock the local session
  lock      Invalidate active session and zeroize DEK
  status    Show vault health, lock status, and generation
  projects  List, create, or delete projects
  list      List environment variables for a project (names only)
  get       Retrieve a single variable value
  set       Set or update a variable in a project
  delete    Remove a variable from a project
  import    Import a .env file into a project
  export    Export project variables to stdout or a file
  backup    Create an authenticated encrypted backup file
  verify    Verify the cryptographic integrity of a vault file
  run       Spawn a child command with injected environment variables
  tui       Launch the interactive Keepr terminal user interface (Windows)
  keygen    Generate a private 32-byte key-file with owner-only NTFS permissions
  generate  Generate a high-entropy random secret (and optionally store in vault)
```

## 2. Child Process Execution (`vault run`)
```bash
vault run <project> [--env <environment>] -- <command> [args...]
```
- Direct execution without shell wrappers (resolves Windows `PATHEXT` executables safely).
- Injects project secrets into child process environment block.

## 3. Terminal User Interface (`vault tui`)
```powershell
vault tui
vault --vault-file C:\secrets\vault.devvault --key-file C:\secrets\vault.key tui
```
- Targets **Windows 10 and Windows 11** interactive consoles (requires TTY on stdin/stdout).
- Shares the exact `.devvault` container, Argon2id/XChaCha20-Poly1305 engine, and NTFS ACL safeguards without requiring the desktop app window.
- See [TUI_GUIDE.md](./TUI_GUIDE.md) for screens, shortcuts, and terminal security guarantees.
