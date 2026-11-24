# DevVault Testing & Quality Assurance Strategy

## 1. Testing Philosophy

Security-critical software cannot rely on happy-path unit tests alone. DevVault uses a multi-layered testing regime:
1. **Cryptographic Core Unit Tests**: Validating KDF parameters, wrapping, unwrapping, and rejection of invalid authentication tags.
2. **Adversarial Tamper Tests**: Bit-flipping and header manipulation tests ensuring cryptographic failure modes trigger safely.
3. **Property-Based Testing (`proptest`)**: Generative fuzzing of `.env` parsing, header deserialization, and recovery code transcribing.
4. **Storage Fault Injection**: Simulating power-loss, write interruption, and locked files during atomic commit transactions.
5. **IPC Protocol Security Tests**: Replay attacks, expired tokens, forged request hashes, and client token tampering.

---

## 2. Test Execution Commands

```bash
# Run unit and integration tests across all workspace crates
cargo test --workspace --verbose

# Run tests with address sanitizer (when supported)
cargo test --workspace --target x86_64-pc-windows-msvc

# Run property tests with increased iteration counts
PROPTEST_CASES=10000 cargo test --package vault-core --test proptests

# Run Clippy with strict warnings
cargo clippy --workspace --all-targets -- -D warnings

# Verify formatting
cargo fmt --all -- --check
```

---

## 3. Cryptographic Test Matrix

| Test ID | Category | Scenario | Expected Outcome |
| :--- | :--- | :--- | :--- |
| **CRY-01** | Key Derivation | Argon2id with valid parameters | Consistent 32-byte key generated |
| **CRY-02** | KDF Bounds | Memory parameter $< 32 \text{ MiB}$ or $> 1 \text{ GiB}$ | Returns `KdfError::InvalidParameters` |
| **CRY-03** | Wrapping | Normal DEK wrap + unwrap | Decrypted DEK matches original byte-for-byte |
| **CRY-04** | Tamper Wrapping | Flip 1 bit in wrapped DEK ciphertext | Returns `AeadError::TagMismatch` |
| **CRY-05** | Tamper AAD | Change generation in AAD by $+1$ | Returns `AeadError::TagMismatch` |
| **CRY-06** | Tamper Header | Modify KDF iterations in CBOR header | Payload Poly1305 authentication fails |
| **CRY-07** | Recovery | Unlock using 256-bit recovery code | Successful DEK unwrap |
| **CRY-08** | Recovery Checksum | Single character typo in recovery code | Fails CRC-16 check before KDF invocation |
| **CRY-09** | Password Change | Change password, verify payload intact | Payload decrypted without re-encryption |
| **CRY-10** | DEK Rotation | Rotate DEK, verify payload re-encrypted | Payload decrypts under new DEK only |
