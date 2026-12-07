# Keepr Terminal User Interface (`vault tui`)

Keepr includes a native Rust terminal user interface targeting **Windows 10 and Windows 11** (Windows Terminal, PowerShell, and Windows Console Host). It uses the exact same `.devvault` encrypted storage engine, cryptographic primitives, Windows NTFS owner-only ACLs, and locked session architecture as the Keepr CLI.

## Launching the TUI

```powershell
# Launch using default vault path (%APPDATA%\Keepr\vault.devvault or $KEEPR_PATH)
vault tui

# Target a specific vault file or key-file
vault --vault-file C:\secrets\project.devvault --key-file C:\secrets\master.key tui
```

All existing non-interactive CLI subcommands (`vault status`, `vault unlock`, `vault projects`, `vault list`, `vault import`, `vault run`, `vault export`, `vault backup`, `vault verify`, `vault lock`, and bare `vault` interactive shell) remain completely unchanged.

### Prerequisites & Requirements

- **Platform:** Windows 10 or Windows 11.
- **Interactive Console:** Both `stdin` and `stdout` must be attached to an interactive Windows console/TTY. Piping or redirecting `vault tui` exits immediately with a clear error before touching console mode.
- **Standalone Execution:** `vault tui` opens the encrypted vault directly using Keepr's file writer lock (`StorageEngine::lock_writer`). The Keepr desktop application does not need to be running or open.
- **Fonts & Color Support:** Requires no Nerd Fonts or special glyphs. Automatically falls back cleanly via **Settings** between **TrueColor (Dark Slate)** and **ANSI-16**, as well as **Unicode Box** and **ASCII Compatible** borders (`NO_COLOR` is also respected automatically at startup).

## Authentication & First-Time Setup

- **Existing Vault:** Unlock with your **Master Password** (plus optional `--key-file` / key-file input) or press `F2` to switch to **Recovery Code** (`DV1-...` Crockford Base32).
- **No Vault Found:** Enters **First-Time Vault Setup** (`MIN_PASSWORD_LEN` = 12 characters). After Argon2id initialization, Keepr displays your one-time recovery code once until acknowledged, then wipes it from memory.
- **Windows Hello Note:** WinRT Windows Hello credential signing requires MSIX package identity on Windows; unpackaged CLI binaries authenticate via Master Password, optional Key-File, and Recovery Code.

## Navigation & Keyboard Shortcuts

| Context | Key | Action |
|---|---|---|
| Global (unlocked) | `1` – `8` | Jump directly to `Overview`, `Projects`, `Secrets`, `Run`, `Import`, `Export`, `Backup`, `Settings` |
| Global | `Ctrl+K` / `F2` / `:` | Open Command Palette |
| Global | `?` / `F1` | Open Keyboard Shortcuts & Security Help |
| Global | `Tab` / `Shift+Tab` | Move focus between sidebar, fields, and actions |
| Global | `v` / `Alt+V` | Cycle active environment (`development`, `staging`, `production`, or custom) |
| Global | `[` / `]` | Cycle active project (when not typing in a text field) |
| Global | `Ctrl+R` | Reload & re-verify vault state from disk |
| Global | `L` | Lock vault immediately and wipe in-memory keys/secrets |
| Global | `q` / `Ctrl+C` | Lock vault cleanly and exit |
| Unlock screen | `F2` / `Ctrl+H` / `Ctrl+G` | Switch Password/Recovery mode / Peek input / Create 32-byte key-file on Setup |
| Projects (`2`) | `/` / `n` / `r` / `e` / `d` / `Enter` | Filter / New Project / Rename Project / Add Environment / Delete / Open Secrets |
| Secrets (`3`) | `/` / `a` / `e` / `r` / `d` | Search metadata / Add / Edit / Reveal (10s TTL) / Delete (`Ctrl+G` inside modal generates a 32-char secret) |

## Screens Overview

1. **Overview (`1`)** - Genuine vault metadata: file path, Vault ID, `DEVV v2` generation, Argon2id parameters, file size, session countdown, project/secret totals, and quick navigation hints.
2. **Projects (`2`)** - Search, create, select, rename, delete (with confirmation), and add custom environments per project.
3. **Secrets (`3`)** - Displays variables using fixed-length masks (`••••••••••••`) so secret length cannot be inferred. Metadata search matches key names and categories/tags only (never plaintext values). Pressing `r` temporarily reveals a single variable for 10 seconds without writing anything to the system clipboard, and clears immediately when moving rows, switching views, or locking. Pressing `Ctrl+G` inside Add/Edit Variable generates a 32-character CSPRNG secret without exposing it in clipboard or shell history.
4. **Run (`4`)** - Parses command arguments safely without invoking shell string expansion, resolves Windows `PATHEXT` binaries directly, suspends raw/alternate console mode cleanly, injects secrets solely into the child process environment (stripping `KEEPR_PASSWORD`, `DEVVAULT_PASSWORD`, `KEEPR_KEY_FILE`, `DEVVAULT_KEY_FILE`, and filtering reserved host/loader variables), zeroizes the child env buffer right after spawn, restores the TUI on child exit, and revalidates session freshness.
5. **Import (`5`)** - Validates `.env` syntax via Keepr's AST parser (`EnvParser`) and displays key names + conflict flags only (`Overwrite existing` vs `Skip existing`) with explicit confirmation for overwrites.
6. **Export (`6`)** - Displays an explicit plaintext disk risk warning, writes exports using Windows NTFS owner-only ACLs (`Current User + SYSTEM`), and refuses file overwrites unless explicitly confirmed.
7. **Backup (`7`)** - Creates verified encrypted `.devvault` backups, inspects backup headers/generations before restoring, performs confirmation-gated restores (automatically locking active session), and supports rotating the vault recovery code.
8. **Settings (`8`)** - Configures genuine runtime options: session idle timeout (`5m`, `15m`, `30m`, `60m`), Dark Slate / ANSI-16 palette, Unicode / ASCII borders, reduced motion mode, mouse support toggle, and Master Password rotation. Non-sensitive UI preferences are saved to `%APPDATA%\Keepr\tui-prefs.json`.

## Security Architecture & Terminal Caveats

- **Automatic Locking:** Triggers on idle timeout expiration and Windows desktop lock / sleep / remote-disconnect events (`WM_WTSSESSION_CHANGE` / `WM_POWERBROADCAST`).
- **Stale Background Results:** Argon2id unlock/setup tasks run asynchronously and tag responses with session generation counters so cancelled or locked sessions drop late cryptographic results immediately.
- **Control Character Sanitization:** Untrusted project names, keys, paths, and error strings have ANSI CSI/OSC escape sequences and C0/C1 control characters stripped before rendering.
- **Windows Terminal Scrollback:** `vault tui` runs inside the alternate console screen buffer and clears all session memory upon exit. However, host terminal software features such as Windows Terminal screen capture, OS accessibility trees, or crash dumps outside process memory remain outside Keepr's user-mode control - keep `Secret Reveal` brief in shared environments.
