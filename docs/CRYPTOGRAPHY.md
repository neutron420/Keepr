# DevVault Cryptographic Architecture

## 1. Non-Negotiable Cryptographic Principles

1. **No Custom Cryptography**: All primitives are established, standardized, and implemented by audited Rust crates (`chacha20poly1305`, `argon2`, `hkdf`, `sha2`, `zeroize`, `rand_core`).
2. **Authenticated Encryption with Associated Data (AEAD)**: All ciphertexts use **XChaCha20-Poly1305** with fresh 24-byte nonces generated exclusively by the OS Cryptographically Secure Pseudorandom Number Generator (CSPRNG).
3. **Domain Separation**: All key derivations and AADs are cryptographically separated by explicit domain tags (`devvault:kek:v1`, `devvault:recovery:v1`, `devvault:payload:v1`).
4. **Zeroization**: All sensitive keys, intermediate hashes, and plaintext buffers implement `Zeroize` and `ZeroizeOnDrop`.
5. **No Key Reuse**: The Data Encryption Key (DEK) is generated once randomly and wrapped under distinct Key Encryption Keys (KEKs). A fresh nonce is generated for every wrapping and encryption operation.

---

## 2. Key Hierarchy

```text
                                  +-----------------------+
                                  |   Master Password     |
                                  +-----------+-----------+
                                              |
                                              v
+------------------+              +-----------+-----------+
| 32-byte Key File |              |   Argon2id (RFC 9106) |
+--------+---------+              | Salt, t=3, m=64MB, p=4|
         |                        +-----------+-----------+
         |                                    |
         \------------------+-----------------/
                            |
                            v
               +------------+------------+
               | HKDF-SHA256 Extract     |
               | Info: "devvault:kek:v1" |
               +------------+------------+
                            |
                            v
               +------------+------------+
               |   Key Encryption Key    |
               |       (KEK: 32B)        |
               +------------+------------+
                            |
                            | (XChaCha20-Poly1305 Wrap)
                            | Nonce (24B) + AAD (Slot 0)
                            v
       +--------------------------------------------+
       | Wrapped DEK Record (Stored in Vault Header)|
       +--------------------------------------------+
                            ^
                            | (XChaCha20-Poly1305 Wrap)
                            | Nonce (24B) + AAD (Slot 1)
                            |
               +------------+------------+
               |    Recovery Key (RK)    |
               |       (32 bytes)        |
               +------------+------------+
                            ^
                            |
               +------------+------------+
               | 256-bit Recovery Code   |
               | Base32 + Checksum       |
               +-------------------------+

============================================================
              Data Encryption Key (DEK: 32 bytes)
                    (Generated via OS CSPRNG)
                               |
                               | (XChaCha20-Poly1305 Encrypt)
                               | Nonce (24B) + AAD (Payload Header)
                               v
               +-------------------------------+
               |    Encrypted Vault Payload    |
               | (Projects, Secrets, Metadata) |
               +-------------------------------+
```

---

## 3. Cryptographic Primitives

### 3.1 Primary AEAD: XChaCha20-Poly1305
- **Key size**: 256 bits (32 bytes).
- **Nonce size**: 192 bits (24 bytes).
- **Tag size**: 128 bits (16 bytes).
- **Rationale**: 192-bit nonces eliminate nonce collision risks under random OS CSPRNG generation, avoiding the severe catastrophic failure mode of AES-GCM (where a single nonce reuse destroys key confidentiality).

### 3.2 Password Hardening: Argon2id (RFC 9106)
- **Algorithm**: Argon2id (hybrid data-dependent and data-independent memory access, providing protection against both side-channel and GPU/ASIC brute-force attacks).
- **Default Baseline Parameters**:
  - Memory cost ($m$): $65536 \text{ KiB}$ (64 MiB).
  - Time cost ($t$): $3 \text{ iterations}$.
  - Parallelism ($p$): $4 \text{ lanes}$.
  - Salt: 32 bytes generated via OS CSPRNG.
- **Strict Bounds Enforced on Deserialization**:
  - $m \in [32768, 1048576] \text{ KiB}$ (32 MiB to 1 GiB).
  - $t \in [1, 20]$.
  - $p \in [1, 16]$.
  - Values outside these bounds are rejected immediately with an explicit error to prevent denial-of-service via resource exhaustion.

### 3.3 Key File Combination
When a key file is enabled:
1. The user supplies an independent 32-byte high-entropy binary file.
2. The password is first hardened via Argon2id to yield a 32-byte derived password key ($DK$).
3. The derived key and the key-file bytes are combined using **HKDF-SHA256**:
   $$\text{PRK} = \text{HKDF-Extract}(\text{salt}=\text{VaultID}, \text{IKM}=DK \mathbin{\Vert} \text{KeyFileBytes})$$
   $$\text{KEK} = \text{HKDF-Expand}(\text{PRK}, \text{info}=\text{"devvault:kek:v1"}, \text{len}=32)$$

### 3.4 Recovery Key System
- **Generation**: 256 bits (32 bytes) of OS CSPRNG entropy.
- **Representation**: Encoded using Crockford's Base32 format with a 4-character CRC-16-CCITT checksum for human transcription error detection.
  - Example format: `DV1-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-CCCC`
- **Derivation**:
  $$\text{RK} = \text{HKDF-Expand}(\text{PRK}=\text{RecoverySecret}, \text{info}=\text{"devvault:recovery:v1"}, \text{len}=32)$$
- **Wrapping**: The recovery key wraps the same DEK using an independent 24-byte nonce and distinct AAD.

---

## 4. Key Lifecycle Operations

### 4.1 Master Password Change
1. Authenticate using existing password and key file.
2. Unwrap the existing DEK into secure memory.
3. Generate a fresh 32-byte salt and new random 24-byte wrapping nonce.
4. Derive the new KEK using updated Argon2id parameters.
5. Rewrap the **existing** DEK.
6. Write the updated header atomically.
7. **Notice**: The encrypted payload is NOT re-encrypted, ensuring the password change is fast, low-wear, and cannot corrupt payload data.

### 4.2 Recovery Code Rotation
1. Authenticate with active session (DEK in memory) or existing master password.
2. Generate a fresh 256-bit recovery code.
3. Derive new recovery key $\text{RK}_{\text{new}}$.
4. Wrap the existing DEK with a fresh 24-byte nonce and updated recovery AAD.
5. Atomically commit the updated vault file.
6. Present the new recovery code to the user for explicit confirmation.

### 4.3 DEK Rotation (Compromise Recovery)
1. Authenticate with master password + key file or recovery code.
2. Unwrap the existing DEK and decrypt the vault payload into zeroized memory.
3. Generate a brand new 32-byte DEK ($\text{DEK}_{\text{new}}$) via OS CSPRNG.
4. Encrypt the payload using $\text{DEK}_{\text{new}}$ with a fresh payload nonce.
5. Rewrap $\text{DEK}_{\text{new}}$ under current KEK and recovery key.
6. Atomically replace the vault file and increment the generation counter.
