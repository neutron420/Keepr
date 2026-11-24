# DevVault Recovery and Backup Strategy

## 1. Emergency Recovery Architecture
- 256-bit entropy recovery secret generated from OS CSPRNG.
- Encoded in Crockford's Base32 format with a 4-character CRC-16 checksum (`DV1-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-CCCC`).
- Recovery key unwraps the same DEK, restoring full access without requiring the forgotten password.

## 2. Authenticated Encrypted Backups
- Backups are encrypted under the active DEK or dedicated backup key with independent nonces.
- Backups contain the exact generation counter and full cryptographic headers.
- Plaintext recovery codes are never stored inside backup files.
