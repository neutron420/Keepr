# ADR-011: Sensitive Memory Management and Zeroization

## Status
Accepted

## Context
Cryptographic keys and decrypted secrets must not linger in RAM after being unlocked, and must never appear in crash reports, core dumps, or debug logs.

## Decision
1. Implement `Zeroize` and `ZeroizeOnDrop` across all key types (`DataEncryptionKey`, `KeyEncryptionKey`, `RecoveryKey`).
2. Implement custom `std::fmt::Debug` returning `"[REDACTED]"` for all secret containers.
3. Centralize the active DEK inside `vault-session` with automatic timeout invalidation.

## Consequences
- Dropping key objects clears underlying memory with zeroization instructions (`SecureZeroMemory` / compiler fences).
- Compiler optimizations cannot elide zeroization calls.
