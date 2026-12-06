# DevVault Threat Model (STRIDE & Attack-Tree Analysis)

The tables below describe the design. For the implemented Windows release, consult [the security findings](SECURITY_FINDINGS.md). The current CLI uses direct file access. The active Windows session key uses a locked page. Sensitive clipboard items expire after 30 seconds while Keepr is running.

## 1. System Scope & Assets

### Assets
1. **Developer Secrets**: API keys, DB connection strings, JWT tokens, AWS/GCP credentials.
2. **Data Encryption Key (DEK)**: 32-byte master cryptographic key.
3. **Master Password & Derived KEK**: Credentials protecting the primary wrapping slot.
4. **Independent Key File**: Second factor protecting the KEK.
5. **Recovery Code**: 256-bit emergency recovery credential.
6. **Integrity of Injected Environment**: Child process environment block integrity.
7. **Windows Hello Credential Binding**: Device-bound Passport KSP signing credential (`WindowsHelloSlot`).

### Trust Boundaries
1. **Boundary A**: Untrusted User / Adversary <-> Encrypted Vault File (`.devvault`).
2. **Boundary B**: React Desktop Frontend <-> Rust Core Engine (Tauri IPC).
3. **Boundary C**: Local CLI <-> Desktop Background Daemon (Windows Named Pipe).
4. **Boundary D**: DevVault Core <-> Spawned Child Process (OS Process Boundary).
5. **Boundary E**: DevVault Application Memory <-> Host Operating System / Same-User Malware.

---

## 2. STRIDE Threat Analysis

### 2.1 Spoofing (S)

| ID | Threat | Attacker Capability | Mitigation | Residual Risk |
| :--- | :--- | :--- | :--- | :--- |
| **S-01** | Malicious local process connects to DevVault Named Pipe claiming to be `vault.exe` | Local user process execution | Backend inspects client process token, verifies matching user SID, session ID, and enforces per-request cryptographic nonces and immutable request digests. | Malware running under the same user account with `PROCESS_VM_WRITE` privileges can inject code into a legitimate client process. Documented platform boundary limitation. |
| **S-02** | Fraudulent Vault File Substitution | Attacker replaces `.devvault` with an attacker-created file | Each vault has a unique random 16-byte `VaultID` authenticated into all AADs. Attempting to unlock with the user's password will fail Poly1305 authentication. | User could be tricked into entering password against an attacker-supplied file if path is changed. Path validation required. |
| **S-03** | Same-user process attempts to access Windows Hello key | Unprivileged sibling app under same Windows user calls `KeyCredentialManager::OpenAsync` | Package Identity (MSIX / Sparse Package PFN isolation) prevents sibling apps from opening Keepr's `KeyCredential`; `RequestSignAsync` cannot bypass interactive OS Hello consent silently (unlike raw DPAPI). | Unpackaged builds without Sparse Package/MSIX degrade to user-account scope (`0x80073D54` or prompt phishing risk). Windows account PIN acts as biometric fallback. |

### 2.2 Tampering (T)

| ID | Threat | Attacker Capability | Mitigation | Residual Risk |
| :--- | :--- | :--- | :--- | :--- |
| **T-01** | Modification of Ciphertext or Header in `.devvault` | Write access to storage file | Full AEAD authentication (XChaCha20-Poly1305). Header is bound to payload via SHA-256 in AAD. Any bit flip causes decryption failure. | None for confidentiality. File is rendered unreadable until restored from backup. |
| **T-02** | Tampering with CLI execution command during transit | Intercepting named pipe frames | Requests include a cryptographic SHA-256 digest of `(project, executable, args, cwd)`. User approval prompts show the exact digest and parameters. Server re-verifies digest before spawn. | Zero. Modification breaks the cryptographic signature / digest match. |
| **T-03** | Rollback to an older valid vault file | Restoring old `.devvault` generation from disk/backup | Generation counter is authenticated in AAD. | Offline systems cannot prevent an attacker from swapping in an older valid vault file if they possess older valid keys. Explicitly documented limitation. |

### 2.3 Repudiation (R)

| ID | Threat | Attacker Capability | Mitigation | Residual Risk |
| :--- | :--- | :--- | :--- | :--- |
| **R-01** | CLI action executed without user consent | Client claims desktop approved request | Desktop approval generates a cryptographically random single-use approval token bound to the request hash with a 60-second expiration. | None. Single-use consumption prevents reuse. |

### 2.4 Information Disclosure (I)

| ID | Threat | Attacker Capability | Mitigation | Residual Risk |
| :--- | :--- | :--- | :--- | :--- |
| **I-01** | Plaintext DEK or secrets dumped from swap/pagefile | Physical or offline disk inspection | `VirtualLock` on Windows to deter paging memory to disk. `zeroize` on drop for all key buffers. | OS crash dumps may capture memory if full kernel memory dumping is enabled. Standard users cannot read crash dumps without admin rights. |
| **I-02** | Plaintext secret leakage via Command Line Arguments | Process listing (`tasklist`, `Get-Process`) | Secrets are NEVER passed in command-line arguments. Injected exclusively via the child process `lpEnvironment` block in `CreateProcessW`. | The child process itself can dump its own environment variables if malicious or compromised. |
| **I-03** | Plaintext secret leakage via Webview Memory / DOM | Inspecting webview DOM / developer tools | Developer tools disabled in release builds. Plaintext secrets are fetched only on explicit single-item reveal and zeroized in React on hide/lock. | Plaintext held in Javascript string memory during reveal cannot be guaranteed zeroized by the V8 garbage collector until collected. Documented webview limitation. |
| **I-04** | Stolen clipboard secrets | Background clipboard monitor | Auto-clear clipboard timer (default 30 seconds). Flag clipboard data with `ExcludeClipboardContentFromMonitorProcessing` where supported. | Aggressive clipboard scrapers can read the clipboard in the window before clearing occurs. |

### 2.5 Denial of Service (D)

| ID | Threat | Attacker Capability | Mitigation | Residual Risk |
| :--- | :--- | :--- | :--- | :--- |
| **D-01** | Resource exhaustion via malformed KDF parameters | Attacker craft vault header with $m = 64 \text{ GB}$ | Strict deserialization validation: memory bounded to $32 \text{ MiB} \le m \le 1024 \text{ MiB}$, iterations $1 \le t \le 20$. Unbounded inputs rejected immediately. | Minimal. Processing bounded Argon2id request takes $< 1.5$ seconds max on modern hardware. |
| **D-02** | Oversized header or payload causing OOM | Flooded `.devvault` file | Max header length capped at 64 KiB. Header length verified before allocation. | None. File rejected immediately. |

### 2.6 Elevation of Privilege (E)

| ID | Threat | Attacker Capability | Mitigation | Residual Risk |
| :--- | :--- | :--- | :--- | :--- |
| **E-01** | Other local users on shared machine reading vault | Local user account | File created with restrictive NTFS ACLs: `(OI)(CI)F` for current user SID and `SYSTEM` only. All other users denied by default. | Administrators can take ownership of files. DevVault does not claim protection against system administrators. |
| **E-02** | Malicious NPM package executing inside `vault run` | Child process code execution | Environment variables are scoped strictly to the requested project. Sub-processes cannot call back into DevVault to request other project keys without an approved IPC connection. | The child process possesses whatever credentials were provided to it. |

---

## 3. Prioritized Risk Matrix (P0, P1, P2)

### P0 (Critical - Must Address in Core Architecture)
- **P0-1**: Unbounded KDF parameters causing memory exhaustion denial-of-service -> *Addressed by strict RFC 9106 deserialization bounds*.
- **P0-2**: Nonce reuse under same key leading to AEAD catastrophe -> *Addressed by 192-bit XChaCha20 nonces generated via OS CSPRNG*.
- **P0-3**: Plaintext DEK or secrets exposed in crash logs or CLI stdout -> *Addressed by custom secret types implementing `Debug` as `[REDACTED]`*.
- **P0-4**: Overwriting vault during write failure leaving 0 bytes on disk -> *Addressed by dual-stage atomic commit with temp file and write sync*.

### P1 (High - Must Implement with Rigorous Testing)
- **P1-1**: IPC authorization bypass or request tampering -> *Addressed by SHA-256 request digest verification and single-use nonces*.
- **P1-2**: Clipboard lingering after secret copy -> *Addressed by automated background clear timer*.
- **P1-3**: Malicious `.env` injection syntax -> *Addressed by pure Rust AST parser without shell evaluation*.

### P2 (Medium - Platform and Operational Hardening)
- **P2-1**: Rollback of valid vault generation -> *Mitigated by generation counter check and logging*.
- **P2-2**: Screen capture of unlocked secrets -> *Mitigated by `SetWindowDisplayAffinity` deterrence*.
- **P2-3**: Webview garbage collection memory persistence -> *Mitigated by localized reveal states and instant unmount*.
