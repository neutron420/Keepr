# DevVault Privacy Policy & Local-Only Guarantees

## 1. Zero Cloud Architecture

DevVault is strictly a **local-first, offline-first** desktop tool.
- **No Cloud Synchronization**: There is no DevVault cloud backend, relay server, or database.
- **No Telemetry**: DevVault contains **zero** tracking libraries, analytics scripts, crash uploaders, or phone-home pings.
- **No Account Required**: DevVault does not require an email address, login account, subscription token, or phone number.

---

## 2. On-Disk Footprint

DevVault stores data strictly in standard OS application directories:

| Component | Windows Location | Linux Location | macOS Location |
| :--- | :--- | :--- | :--- |
| **Primary Vault** | `%APPDATA%\DevVault\vault.devvault` | `~/.config/devvault/vault.devvault` | `~/Library/Application Support/DevVault/vault.devvault` |
| **Backups** | User-configured directory | User-configured directory | User-configured directory |
| **Settings** | `%APPDATA%\DevVault\settings.json` | `~/.config/devvault/settings.json` | `~/Library/Application Support/DevVault/settings.json` |

---

## 3. Network Activity Policy

DevVault operates entirely without an active internet connection.
- **Offline License Verification**: DevVault Pro licenses are verified 100% offline using asymmetric digital signatures (Ed25519).
- **Software Updates**: Update checks are strictly manual or opt-in. Update payloads must be signed by DevVault release keys and verified locally before installation.
- **Zero Third-Party CDNs**: All UI assets (icons, fonts, CSS) are bundled locally in the compiled binary. No remote JavaScript is ever fetched or evaluated.
