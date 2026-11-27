# Keepr / DevVault Windows Platform Security Architecture

## 1. NTFS Access Control Lists (ACLs)
When Keepr commits its vault container:
- Inherited permissions are stripped (`D:P`).
- Explicit ACEs are attached:
  - `Owner Rights` (`OW`): `Full Control` (`FA`).
  - `NT AUTHORITY\SYSTEM` (`SY`): `Full Control` (`FA`).
  - All other local user/group SIDs are excluded.

## 2. Windows Memory Protection & Zeroization
- `LockedMemoryBuffer` uses Windows `VirtualLock` to deter paging sensitive pages to swap.
- On `Drop`, memory is wiped via `zeroize::Zeroize` *before* `VirtualUnlock` and deallocation.
- Core key types (`DataEncryptionKey`, `KeyEncryptionKey`, `RecoveryKey`, `DerivedPasswordKey`) implement `ZeroizeOnDrop` with redacted `Debug` formatting, and IPC password buffers are explicitly zeroized on return/error.

## 3. Window Display Capture Exclusion
- The Tauri desktop window applies `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` during setup to deter standard Desktop Duplication / PrintWindow / BitBlt screen scrapers while unlocked. *(Does not prevent kernel drivers or external camera capture.)*

## 4. OS Session Lock & Sleep Auto-Lock
- A background native listener (`WTSRegisterSessionNotification` + hidden message window) monitors `WM_WTSSESSION_CHANGE` (`WTS_SESSION_LOCK`, `WTS_SESSION_LOGOFF`, `WTS_REMOTE_DISCONNECT`) and `WM_POWERBROADCAST` (`PBT_APMSUSPEND`).
- Any lock/sleep event immediately zeroizes the in-memory `SessionManager` DEK/vault and emits `vault://locked` so React clears cached secret views.
- A 5-second background watchdog enforces idle timeout proactively without waiting for user IPC activity.

## 5. Windows Hello Authentication (`KeyCredentialManager`)
- Optional Windows Hello unlock uses WinRT `Windows::Security::Credentials::KeyCredentialManager` backed by **Microsoft Passport Key Storage Provider** (TPM 2.0 / VSM non-exportable signing keys), verified via CNG `BCryptVerifySignature`.
- **Package Identity (`AppxManifest.xml`)**: Registering the MSIX Sparse Package (`scripts/register-dev-identity.ps1`) or distributing via MSIX binds keys to Keepr's Package Family Name (PFN), preventing other processes running under the same Windows user from opening Keepr's `KeyCredential`. Without package identity, WinRT creation may fail with `0x80073D54` or degrade to user-account scoping.
- **No silent DPAPI fallback**: `UserConsentVerifier` + DPAPI is intentionally not used because DPAPI decryption is not cryptographically gated by user verification.
