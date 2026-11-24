# DevVault System Architecture

## 1. High-Level System Architecture

DevVault implements a strict multi-layer separation of concerns. Security boundaries are enforced at the type system, memory, IPC, and filesystem layers.

```mermaid
flowchart TD
    subgraph Presentation ["Presentation Layer (Untrusted)"]
        UI["React 18 + TypeScript Desktop UI"]
        CLI["DevVault CLI (vault.exe)"]
    end

    subgraph Boundaries ["Security Boundaries"]
        TB["Tauri v2 IPC (Allow-listed Commands)"]
        NP["Windows Named Pipe (ACLs + Nonce + Digest)"]
    end

    subgraph CoreEngine ["DevVault Core Engine (Rust)"]
        SM["Session Manager (Active DEK Ownership)"]
        AUTH["Auth Subsystem (Argon2id + Key-file)"]
        CRYPTO["Crypto Subsystem (XChaCha20-Poly1305, HKDF)"]
        CORE["Vault Core (Projects, Secrets, .env Engine)"]
        STORAGE["Storage Engine (Atomic Commits, Crash Recovery)"]
        PLATFORM["Platform Layer (Windows ACLs, Memory Locking)"]
    end

    subgraph Storage ["Persistent Storage"]
        VF[("Primary Vault File (.devvault)")]
        BK[("Encrypted Backup (.bak)")]
    end

    UI -->|JSON-RPC| TB
    CLI -->|Framed Protocol| NP
    TB --> SM
    NP --> SM
    SM --> AUTH
    SM --> CRYPTO
    SM --> CORE
    CORE --> STORAGE
    STORAGE --> PLATFORM
    STORAGE --> VF
    STORAGE --> BK
```

---

## 2. Layer Definitions and Responsibilities

### Layer 1: React UI (Untrusted Presentation)
- **Role**: Visual presentation, user interaction, state reflection.
- **Constraints**:
  - Contains NO cryptographic key derivation logic.
  - Contains NO encryption/decryption keys.
  - Does NOT read the vault binary directly from disk.
  - Does NOT persist secrets in localStorage, sessionStorage, IndexedDB, or cookies.
  - Communicates only via strongly-typed, allow-listed Tauri commands.

### Layer 2: Tauri Command & IPC Boundary
- **Role**: Command deserialization, validation, authorization, and rate-limiting.
- **Constraints**:
  - Rejects malformed or oversized payloads before invoking core services.
  - Enforces session validity check on every sensitive command.
  - Returns minimal sanitized data (masked values by default; plaintext only on explicit single-secret reveal request).

### Layer 3: Session Manager (`vault-session`)
- **Role**: Manages the unlocked vault lifecycle and is the **sole owner** of the unsealed `DataEncryptionKey` (DEK).
- **Constraints**:
  - Implements an idle timer that automatically locks and zeroizes the DEK.
  - Handles OS sleep/lock events.
  - Disallows arbitrary borrowing of the DEK.
  - In-flight secret buffers are zeroized upon lock or drop.

### Layer 4: Vault Core & Data Models (`vault-core`)
- **Role**: Domain models (Projects, Environment Variables, Categories, Tags, Metadata) and `.env` format parsing/serialization.
- **Constraints**:
  - Completely decoupled from UI frameworks (pure Rust).
  - Enforces input validation (name restrictions, length bounds, duplicate key rejection).

### Layer 5: Cryptographic Core (`vault-crypto` & `vault-auth`)
- **Role**: Key derivation, key wrapping/unwrapping, authenticated encryption, recovery key generation.
- **Constraints**:
  - Zero custom crypto algorithms.
  - Implements XChaCha20-Poly1305 with OS CSPRNG nonces (24-byte).
  - Implements Argon2id with strict RFC 9106 parameter bounds.
  - Zeroizes all intermediate key material on drop.

### Layer 6: Storage Engine (`vault-storage`)
- **Role**: Reading, writing, atomic committing, checksumming, backup, and crash recovery.
- **Constraints**:
  - Writes to a same-directory temporary file (`.devvault.tmp.<nonce>`).
  - Flushes to disk buffers (`flush` + `sync_all`).
  - Performs atomic replacement using platform-safe replace mechanisms.
  - Never overwrites the last valid vault generation until the new generation is fully written and verified.

### Layer 7: Platform Integration (`vault-platform`)
- **Role**: OS-specific security enforcement.
- **Windows Implementation**:
  - Restrictive NTFS Access Control Lists (ACLs) granting access only to the current user SID and System.
  - Memory protection via Windows `VirtualLock` to deter paging sensitive keys to swap/pagefile.
  - Window display capture exclusion (`SetWindowDisplayAffinity`).
  - Secure clipboard handling with auto-clearing timer.

---

## 3. Trust Boundaries

1. **Frontend <-> Rust Backend**: The React frontend runs in a WebView2 container. The Rust backend assumes the frontend may be subject to XSS or DOM tampering and never delegates authorization decisions or crypto operations to it.
2. **CLI <-> Desktop IPC**: The CLI connects via a local Windows Named Pipe. The backend verifies the client process ID, user SID, session ID, and requires a cryptographic request digest before authorization.
3. **Child Process Execution Boundary**: Secrets injected into child processes via `vault run` are placed strictly in the process environment block. DevVault recognizes that child processes and local malware with equal user privileges can inspect their own memory; DevVault does not make false claims of hardware-isolated enclave protection.
4. **Filesystem Boundary**: Vault files on disk are completely encrypted and authenticated. Even if an attacker steals the `.devvault` file, they cannot decrypt it or modify any byte without detection.
