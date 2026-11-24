# ADR-005: High-Entropy Emergency Recovery Design

## Status
Accepted

## Context
If a developer forgets their master password or loses their hardware key-file, data is unrecoverable unless an independent recovery path exists.

## Decision
Implement a 256-bit emergency recovery code:
- Generated during initial setup using the OS CSPRNG.
- Encoded using Crockford's Base32 format with a 4-character CRC-16-CCITT checksum for transcription validation.
- Derives an independent Recovery Key (RK) via HKDF that unwraps the DEK.
- Must be confirmed by the user before vault creation finishes.

## Consequences
- Users can recover from lost passwords without backdoors or cloud escrow.
- Physical theft of the recovery code compromises the vault; user documentation must emphasize offline, safe storage.
