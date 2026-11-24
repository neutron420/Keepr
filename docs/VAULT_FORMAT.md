# DevVault Encrypted File Format Specification

## 1. Specification Overview

- **File extension**: `.devvault`
- **Endianness**: Little-endian for all fixed binary header integers.
- **Envelope Structure**: Fixed-size binary envelope header followed by deterministic CBOR metadata and AEAD ciphertext.

```text
+-------------------------------------------------------------+
| Binary Envelope Header (32 bytes fixed)                     |
|  - Magic: [0x44, 0x45, 0x56, 0x56] ("DEVV")        (4 bytes)|
|  - Format Version: 1                               (2 bytes)|
|  - Header Length: uint32 LE                        (4 bytes)|
|  - Vault ID: UUID v4 (16 bytes)                   (16 bytes)|
|  - Reserved: 0x00000000                            (6 bytes)|
+-------------------------------------------------------------+
| Authenticated Vault Header (Deterministic CBOR, N bytes)    |
|  - Schema Version (uint32)                                  |
|  - Generation Counter (uint64)                              |
|  - KDF Metadata (Salt, t, m, p)                             |
|  - Password Wrapping Slot (Nonce 24B, Wrapped DEK, Tag 16B) |
|  - Recovery Wrapping Slot (Nonce 24B, Wrapped DEK, Tag 16B) |
|  - Payload Nonce (24 bytes)                                 |
|  - Payload Ciphertext Length (uint64)                       |
+-------------------------------------------------------------+
| Encrypted Payload (AEAD Ciphertext + 16-byte Poly1305 Tag)  |
|  - XChaCha20-Poly1305 encrypted Project & Secret Tree       |
+-------------------------------------------------------------+
```

---

## 2. Binary Envelope Structure

| Offset | Length | Field | Type | Description |
| :--- | :--- | :--- | :--- | :--- |
| `0x00` | 4 bytes | `magic` | `[u8; 4]` | Fixed ASCII bytes `DEVV` (`0x44 0x45 0x56 0x56`). |
| `0x04` | 2 bytes | `format_version` | `u16` LE | Must equal `1`. Older or newer versions rejected. |
| `0x06` | 4 bytes | `header_len` | `u32` LE | Byte length of the CBOR metadata header ($N$). Max 64 KiB. |
| `0x0A` | 16 bytes| `vault_id` | `[u8; 16]`| Random UUIDv4 identifying this vault container uniquely. |
| `0x1A` | 6 bytes | `reserved` | `[u8; 6]` | Reserved for alignment/future flags. Must be zero. |

### Header Length Bounds
To prevent allocation denial-of-service, `header_len` must satisfy:
$$32 \le \text{header\_len} \le 65536 \text{ bytes (64 KiB)}$$
Files with `header_len` outside this range are rejected immediately without parsing.

---

## 3. Authenticated Associated Data (AAD) Construction

To bind ciphertexts unambiguously to the vault identity, format, and slot context, DevVault constructs explicit domain-separated AAD byte strings:

### 3.1 Password Wrapping Slot AAD
$$\text{AAD}_{\text{pwd}} = \text{"devvault:aad:wrap:pwd:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{format\_version (2B)} \mathbin{\Vert} \text{generation (8B)}$$

### 3.2 Recovery Wrapping Slot AAD
$$\text{AAD}_{\text{rec}} = \text{"devvault:aad:wrap:rec:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{format\_version (2B)} \mathbin{\Vert} \text{generation (8B)}$$

### 3.3 Payload Ciphertext AAD
The payload ciphertext binds to the entire serialized CBOR header:
$$\text{AAD}_{\text{payload}} = \text{"devvault:aad:payload:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{SHA256}(\text{Raw CBOR Header Bytes})$$

This ensures that any tampering with KDF parameters, wrapping records, salt, or generation counter invalidates the Poly1305 authentication tag of the payload and causes decryption to abort.

---

## 4. CBOR Header Schema

```rust
pub struct VaultHeaderRecord {
    pub schema_version: u32,
    pub generation: u64,
    pub created_at: u64,
    pub updated_at: u64,
    pub kdf: KdfParamsRecord,
    pub password_slot: WrappingSlotRecord,
    pub recovery_slot: WrappingSlotRecord,
    pub payload_nonce: [u8; 24],
    pub payload_len: u64,
}

pub struct KdfParamsRecord {
    pub algorithm: u8, // 1 = Argon2id
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    pub salt: [u8; 32],
}

pub struct WrappingSlotRecord {
    pub algorithm: u8, // 1 = XChaCha20-Poly1305
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>, // 32-byte wrapped DEK + 16-byte Poly1305 tag = 48 bytes
}
```

---

## 5. Corruption & Parsing Rules

1. **Magic Mismatch**: If the first 4 bytes are not `DEVV`, abort with `VaultCorrupted("Invalid magic identifier")`.
2. **Version Unsupported**: If `format_version > 1`, abort with `UnsupportedVersion`.
3. **Truncated Header**: If file length is less than $32 + \text{header\_len}$, abort with `UnexpectedEof`.
4. **Header Validation**: Verify KDF bounds:
   - Memory: $32 \text{ MiB} \le m \le 1024 \text{ MiB}$
   - Iterations: $1 \le t \le 20$
   - Parallelism: $1 \le p \le 16$
5. **Payload Length Validation**: If total file size is not exactly $32 + \text{header\_len} + \text{payload\_len} + 16$, reject immediately.
