# DevVault Security Checklist

## Cryptography & Key Management
- [x] Use Argon2id with verified RFC 9106 parameter bounds.
- [x] Use XChaCha20-Poly1305 with 24-byte OS CSPRNG nonces.
- [x] Implement domain-separated AAD for all ciphertext segments.
- [x] Implement typed key wrappers implementing `Zeroize` and `ZeroizeOnDrop`.
- [x] Redact sensitive fields in all `Debug` and `Display` implementations.

## Storage & Reliability
- [x] Enforce dual-stage atomic commits via temporary files.
- [x] Verify disk sync (`sync_all`) before atomic replacement.
- [x] Validate magic `DEVV`, format version, and bounded header length on load.

## Platform Security
- [x] Enforce restrictive NTFS ACLs for user-owned application directories.
- [x] Avoid passing secrets via command-line arguments.
- [x] Secure named pipes with user SID verification and SHA-256 request digests.
