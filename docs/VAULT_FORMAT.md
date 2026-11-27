# Keepr / DevVault Encrypted File Format Specification

## 1. Specification Overview

- **File extension**: `.devvault`
- **Endianness**: Little-endian for all fixed binary header integers.
- **Envelope Structure**: Fixed-size binary envelope header followed by deterministic CBOR metadata and AEAD ciphertext.
- **Supported Format Versions**: `1` (legacy read compatibility) and `2` (current; full header-hash AAD binding + optional Windows Hello slot).

```text
+-------------------------------------------------------------+
| Binary Envelope Header (32 bytes fixed)                     |
|  - Magic: [0x44, 0x45, 0x56, 0x56] ("DEVV")        (4 bytes)|
|  - Format Version: 1 or 2                          (2 bytes)|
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
|  - Optional WindowsHelloSlot (v2+ only)                     |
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
| `0x04` | 2 bytes | `format_version` | `u16` LE | Supported: `1` (legacy) or `2` (current). Unrecognized versions rejected. |
| `0x06` | 4 bytes | `header_len` | `u32` LE | Byte length of the CBOR metadata header ($N$). Max 64 KiB. |
| `0x0A` | 16 bytes| `vault_id` | `[u8; 16]`| Random UUIDv4 identifying this vault container uniquely. |
| `0x1A` | 6 bytes | `reserved` | `[u8; 6]` | Reserved for alignment/future flags. Must be zero. |

### Header Length Bounds
To prevent allocation denial-of-service, `header_len` must satisfy:
$$32 \le \text{header\_len} \le 65536 \text{ bytes (64 KiB)}$$
Files with `header_len` outside this range are rejected immediately without parsing.

---

## 3. Authenticated Associated Data (AAD) Construction

To bind ciphertexts unambiguously to the vault identity, format, and slot context, Keepr constructs explicit domain-separated AAD byte strings:

### 3.1 Password Wrapping Slot AAD
$$\text{AAD}_{\text{pwd}} = \text{"devvault:aad:wrap:pwd:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{slot\_ver (2B)} \mathbin{\Vert} \text{generation (8B)}$$

### 3.2 Recovery Wrapping Slot AAD
$$\text{AAD}_{\text{rec}} = \text{"devvault:aad:wrap:rec:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{slot\_ver (2B)} \mathbin{\Vert} \text{generation (8B)}$$

### 3.3 Windows Hello Wrapping Slot AAD (v2+)
$$\text{AAD}_{\text{wh}} = \text{"devvault:aad:wrap:wh:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{format\_version (2B)} \mathbin{\Vert} \text{generation (8B)} \mathbin{\Vert} \text{slot\_id (16B)} \mathbin{\Vert} \text{pubkey\_sha256 (32B)}$$

### 3.4 Payload Ciphertext AAD
- **Format v1 (Legacy)**:
$$\text{AAD}_{\text{payload,v1}} = \text{"devvault:aad:payload:v1"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{format\_version (2B)} \mathbin{\Vert} \text{schema\_version (4B)} \mathbin{\Vert} \text{generation (8B)}$$
- **Format v2 (Current)**:
$$\text{AAD}_{\text{payload,v2}} = \text{"devvault:aad:payload:v2"} \mathbin{\Vert} \text{VaultID (16B)} \mathbin{\Vert} \text{format\_version (2B)} \mathbin{\Vert} \text{schema\_version (4B)} \mathbin{\Vert} \text{generation (8B)} \mathbin{\Vert} \text{SHA256}(\text{Raw CBOR Header Bytes})$$

Format v2 ensures that any tampering with KDF parameters, wrapping slots (including `windows_hello_slot`), timestamps, salt, or generation counter invalidates the Poly1305 authentication tag of the payload and causes decryption to abort.

---

## 4. CBOR Header Schema

```rust
pub struct VaultHeader {
    pub schema_version: u32,
    pub generation: u64,
    pub created_at: u64,
    pub updated_at: u64,
    pub kdf_params: KdfParams,
    pub password_slot: WrappingSlot,
    pub recovery_slot: WrappingSlot,
    pub payload_nonce: [u8; 24],
    pub payload_len: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows_hello_slot: Option<WindowsHelloSlot>,
}

pub struct WindowsHelloSlot {
    pub version: u16,          // 1
    pub provider: u8,          // 1 = KeyCredentialManager (Passport KSP)
    pub slot_id: [u8; 16],
    pub challenge_nonce: [u8; 32],
    pub hkdf_salt: [u8; 32],
    pub pubkey_sha256: [u8; 32],
    pub public_key_spki: Vec<u8>,
    pub wrapping_slot: WrappingSlot,
    pub enrolled_at: u64,
}
```

---

## 5. Corruption & Parsing Rules

1. **Magic Mismatch**: If the first 4 bytes are not `DEVV`, abort with `VaultError::Corrupted`.
2. **Version Unsupported**: If `format_version` is not `1..=2`, abort with `VaultError::Unsupported`. Format v1 files containing `windows_hello_slot` are rejected as corrupted.
3. **Truncated Header**: If file length is less than $32 + \text{header\_len}$, abort cleanly.
4. **Header Validation**: Verify KDF bounds ($32 \text{ MiB} \le m \le 1024 \text{ MiB}$, $1 \le t \le 20$, $1 \le p \le 16$) and `WindowsHelloSlot` structural invariants + `pubkey_sha256` digest.
5. **Payload Length Validation**: If total file size is not exactly $32 + \text{header\_len} + \text{payload\_len} + 16$, reject immediately.
