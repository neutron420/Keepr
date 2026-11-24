# ADR-002: Cryptographic Key Hierarchy and Wrapping Architecture

## Status
Accepted

## Context
A secrets manager must never store its Data Encryption Key (DEK) in plaintext. It must also support independent master password changes and emergency recovery without re-encrypting the vault payload.

## Decision
Adopt a two-tier key wrapping hierarchy:
1. **DEK (Data Encryption Key)**: A 32-byte symmetric key generated from the OS CSPRNG encrypts the entire vault payload.
2. **KEK (Key Encryption Key)**: A 32-byte key derived from Master Password (+ optional 32-byte key-file) via Argon2id and HKDF-SHA256 wraps the DEK.
3. **Recovery Key (RK)**: A 32-byte key derived from a 256-bit recovery code independently wraps the DEK in a separate wrapping slot.

## Consequences
- Changing the master password rewraps the DEK with a fresh salt and nonce without re-encrypting the payload data.
- The recovery code provides emergency access without knowing the password.
