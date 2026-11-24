# DevVault Data Flow Specifications

## 1. End-to-End Secret Lifecycles

This document traces every byte of secret material through the application to guarantee that no secret leaks across boundaries.

---

## 2. Setup Flow (Vault Initialization)

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant UI as React UI (Untrusted)
    participant Core as Rust Core Engine
    participant Crypto as vault-crypto
    participant Storage as vault-storage
    participant Disk as Local Filesystem

    User->>UI: Enter Password + Select Key-File (Optional)
    UI->>Core: invoke("vault_setup", { password, key_file_path })
    Core->>Crypto: Generate random 32-byte DEK (CSPRNG)
    Core->>Crypto: Generate 256-bit Recovery Secret (CSPRNG)
    Core->>Crypto: Derive KEK (Argon2id + HKDF)
    Core->>Crypto: Wrap DEK under KEK (XChaCha20-Poly1305, Nonce 1)
    Core->>Crypto: Wrap DEK under RecoveryKey (XChaCha20-Poly1305, Nonce 2)
    Core->>Crypto: Encrypt Initial Empty Payload (XChaCha20-Poly1305, Nonce 3)
    Core->>Storage: Commit Atomic (.devvault.tmp -> .devvault)
    Storage->>Disk: Write + Sync + Atomic Rename
    Core->>UI: Return { recovery_code: "DV1-..." } (One-time view)
    UI->>User: Display Recovery Code (User confirms copy)
    Note over Core,UI: Plaintext password & recovery code zeroized in Core memory
```

---

## 3. Unlock Flow

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant UI as React UI
    participant Core as Rust Core
    participant Storage as vault-storage
    participant SM as vault-session

    User->>UI: Enter Master Password (+ Key-File)
    UI->>Core: invoke("vault_unlock", { password, key_file })
    Core->>Storage: Read binary header and wrapping slots
    Core->>Core: Derive KEK using stored Argon2id parameters & salt
    Core->>Core: Unwrap DEK using KEK (Verify Poly1305 tag)
    alt Tag Verification Fails
        Core->>UI: Return AuthError::InvalidCredentials
    else Tag Verification Passes
        Core->>SM: Store unsealed DEK in protected SessionManager
        SM->>SM: Start idle countdown timer (default 15 mins)
        Core->>Storage: Decrypt payload using DEK
        Core->>UI: Return VaultSummary (Projects list, NO secret values)
    end
```

---

## 4. Secret Reveal Flow (Explicit Demand)

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant UI as React UI
    participant Core as Rust Core
    participant SM as SessionManager

    User->>UI: Click "Reveal Eye" on specific Secret (ID: S-123)
    UI->>Core: invoke("secret_reveal", { project_id, secret_id })
    Core->>SM: Validate active unlocked session
    Core->>SM: Access decrypted project model in session
    Core->>UI: Return { value: "sk-live-..." } (Single string)
    UI->>UI: Render in DOM for active component only
    User->>UI: Click Hide OR 60 seconds elapses OR Vault locks
    UI->>UI: Reset React state to null, unmount element
```

---

## 5. CLI Child Process Execution Flow (`vault run`)

```mermaid
sequenceDiagram
    autonumber
    actor Dev as Developer Shell
    participant CLI as vault.exe
    participant Pipe as Named Pipe Server
    participant Desktop as DevVault Desktop
    participant Child as Spawned Child Process (npm/node)

    Dev->>CLI: vault run web-app -- npm run dev
    CLI->>Pipe: Connect, send Request(Project="web-app", Executable="npm", Args=["run", "dev"])
    Pipe->>Pipe: Verify client Process Token & user SID
    Pipe->>Desktop: Prompt User: "Allow npm to access 'web-app' secrets?"
    Desktop->>Desktop: User clicks "Approve"
    Desktop->>Pipe: Return One-time approval token (60s validity)
    Pipe->>CLI: Return Authorized Secret Environment Key-Value Map
    CLI->>Child: CreateProcessW(lpApplicationName="npm", lpEnvironment=MergedEnv)
    Note over CLI: Secret map zeroized in CLI memory immediately after spawn
    CLI->>Child: Wait for child exit code
    Child->>Dev: Process output streams directly to developer terminal
```
