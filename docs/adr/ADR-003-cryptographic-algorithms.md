# ADR-003: Selection of Cryptographic Algorithms

## Status
Accepted

## Context
The application must provide high resistance to offline brute-force attacks and guarantee ciphertext integrity without risk of catastrophic nonce reuse failures.

## Decision
1. **Primary AEAD**: **XChaCha20-Poly1305** (RFC 8439 draft).
   - Reason: 192-bit nonces eliminate collision hazards with random nonces. Unlike AES-GCM (96-bit nonce), where a collision leaks the authentication key, XChaCha20 remains secure under random nonce generation.
2. **Password Hardening**: **Argon2id** (RFC 9106).
   - Reason: Hybrid defense against both side-channel and GPU/ASIC attacks.
3. **Key Derivation & Separation**: **HKDF-SHA256** (RFC 5869).
   - Reason: Standard extract-and-expand construction with explicit domain tags.

## Consequences
- Standardized, audited Rust crate implementations (`chacha20poly1305`, `argon2`, `hkdf`) are used.
- Custom cryptography is strictly forbidden.
