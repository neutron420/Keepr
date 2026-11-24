# DevVault Cryptographic Test Vectors

## 1. Fixed Test Vector Strategy

To verify implementation accuracy and prevent regression:
1. **XChaCha20-Poly1305 Standard Vector**: RFC 8439 / libsodium test vectors verified against `chacha20poly1305`.
2. **Argon2id Fixed Derivation**: Hardcoded password, salt, and parameters generating deterministic 32-byte key.
3. **Recovery Code Crockford Base32 + CRC-16**:
   - Secret (32 bytes 0xAA): `DV1-VKVK-VKVK-VKVK-VKVK-VKVK-VKVK-VKVK-7H7Q`
   - Validates checksum computation and formatting determinism.
