use ciborium::{from_reader, into_writer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vault_common::{VaultError, VaultId, VaultResult};
use vault_crypto::KdfParams;

pub const ENVELOPE_MAGIC: &[u8; 4] = b"DEVV";
pub const CURRENT_FORMAT_VERSION: u16 = 1;
pub const ENVELOPE_HEADER_SIZE: usize = 32;

pub const MIN_HEADER_LEN: usize = 32;
pub const MAX_HEADER_LEN: usize = 65536; // 64 KiB bound

/// Binary envelope metadata fixed 32-byte header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvelopeHeader {
    pub format_version: u16,
    pub header_len: u32,
    pub vault_id: VaultId,
}

/// Wrapping slot containing AEAD nonce and wrapped DEK ciphertext + Poly1305 tag.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappingSlot {
    pub algorithm: u8, // 1 = XChaCha20-Poly1305
    #[serde(with = "serde_nonce")]
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

mod serde_nonce {
    use serde::{Deserializer, Serializer};

    pub fn serialize<S>(nonce: &[u8; 24], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_bytes(nonce)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 24], D::Error>
    where
        D: Deserializer<'de>,
    {
        let bytes: Vec<u8> = serde::Deserialize::deserialize(deserializer)?;
        if bytes.len() != 24 {
            return Err(serde::de::Error::custom("Nonce must be 24 bytes"));
        }
        let mut arr = [0u8; 24];
        arr.copy_from_slice(&bytes);
        Ok(arr)
    }
}

/// CBOR-encoded authenticated metadata header.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultHeader {
    pub schema_version: u32,
    pub generation: u64,
    pub created_at: u64,
    pub updated_at: u64,
    pub kdf_params: KdfParams,
    pub password_slot: WrappingSlot,
    pub recovery_slot: WrappingSlot,
    #[serde(with = "serde_nonce")]
    pub payload_nonce: [u8; 24],
    pub payload_len: u64,
}

impl VaultHeader {
    /// Compute SHA-256 digest of deterministic CBOR serialization.
    pub fn compute_header_hash(&self) -> VaultResult<[u8; 32]> {
        let serialized = self.to_cbor_bytes()?;
        let mut hasher = Sha256::new();
        hasher.update(&serialized);
        let result = hasher.finalize();
        let mut hash = [0u8; 32];
        hash.copy_from_slice(&result);
        Ok(hash)
    }

    /// Serialize header to CBOR bytes.
    pub fn to_cbor_bytes(&self) -> VaultResult<Vec<u8>> {
        let mut buf = Vec::new();
        into_writer(self, &mut buf)
            .map_err(|e| VaultError::Serialization(e.to_string()))?;
        Ok(buf)
    }

    /// Deserialize header from CBOR bytes with bound checking.
    pub fn from_cbor_bytes(bytes: &[u8]) -> VaultResult<Self> {
        if bytes.len() < MIN_HEADER_LEN || bytes.len() > MAX_HEADER_LEN {
            return Err(VaultError::InvalidHeader(format!(
                "CBOR header length {} outside allowed bounds [{}..{}]",
                bytes.len(),
                MIN_HEADER_LEN,
                MAX_HEADER_LEN
            )));
        }
        let header: Self = from_reader(bytes)
            .map_err(|e| VaultError::InvalidHeader(format!("CBOR deserialization failed: {}", e)))?;
        header.kdf_params.validate()?;
        Ok(header)
    }
}

/// Serialize the entire vault file: 32-byte envelope + CBOR header + payload ciphertext.
pub fn serialize_vault_file(
    vault_id: &VaultId,
    header: &VaultHeader,
    payload_ciphertext: &[u8],
) -> VaultResult<Vec<u8>> {
    let cbor_bytes = header.to_cbor_bytes()?;
    if cbor_bytes.len() > MAX_HEADER_LEN {
        return Err(VaultError::InvalidHeader(format!(
            "CBOR header length {} exceeds max {}",
            cbor_bytes.len(),
            MAX_HEADER_LEN
        )));
    }

    let total_len = ENVELOPE_HEADER_SIZE + cbor_bytes.len() + payload_ciphertext.len();
    let mut out = Vec::with_capacity(total_len);

    // 1. Fixed 32-byte Envelope
    out.extend_from_slice(ENVELOPE_MAGIC); // 4 bytes: 'DEVV'
    out.extend_from_slice(&CURRENT_FORMAT_VERSION.to_le_bytes()); // 2 bytes
    out.extend_from_slice(&(cbor_bytes.len() as u32).to_le_bytes()); // 4 bytes
    out.extend_from_slice(vault_id.as_bytes()); // 16 bytes
    out.extend_from_slice(&[0u8; 6]); // 6 bytes reserved

    assert_eq!(out.len(), ENVELOPE_HEADER_SIZE);

    // 2. CBOR Header
    out.extend_from_slice(&cbor_bytes);

    // 3. Payload Ciphertext
    out.extend_from_slice(payload_ciphertext);

    Ok(out)
}

/// Parse and validate raw vault file bytes into envelope header, CBOR header, and payload ciphertext.
pub fn parse_vault_file(data: &[u8]) -> VaultResult<(EnvelopeHeader, VaultHeader, Vec<u8>)> {
    if data.len() < ENVELOPE_HEADER_SIZE {
        return Err(VaultError::Corrupted(
            "File smaller than binary envelope header (32 bytes)".into(),
        ));
    }

    // 1. Validate magic
    if &data[0..4] != ENVELOPE_MAGIC {
        return Err(VaultError::Corrupted(
            "Invalid file magic: expected 'DEVV'".into(),
        ));
    }

    // 2. Format version
    let version = u16::from_le_bytes(
        data[4..6]
            .try_into()
            .map_err(|_| VaultError::Corrupted("Failed to parse version".into()))?,
    );
    if version != CURRENT_FORMAT_VERSION {
        return Err(VaultError::Unsupported(format!(
            "Unsupported vault format version {}. Expected {}",
            version, CURRENT_FORMAT_VERSION
        )));
    }

    // 3. Header length
    let header_len = u32::from_le_bytes(
        data[6..10]
            .try_into()
            .map_err(|_| VaultError::Corrupted("Failed to parse header length".into()))?,
    ) as usize;

    if header_len < MIN_HEADER_LEN || header_len > MAX_HEADER_LEN {
        return Err(VaultError::InvalidHeader(format!(
            "Header length {} is outside valid range [{}..{}]",
            header_len, MIN_HEADER_LEN, MAX_HEADER_LEN
        )));
    }

    // 4. Vault ID
    let mut vid_bytes = [0u8; 16];
    vid_bytes.copy_from_slice(&data[10..26]);
    let vault_id = VaultId::from_bytes(vid_bytes);

    let envelope = EnvelopeHeader {
        format_version: version,
        header_len: header_len as u32,
        vault_id,
    };

    if data.len() < ENVELOPE_HEADER_SIZE + header_len {
        return Err(VaultError::Corrupted(
            "Unexpected end of file while reading header".into(),
        ));
    }

    // 5. Parse CBOR Header
    let cbor_bytes = &data[ENVELOPE_HEADER_SIZE..ENVELOPE_HEADER_SIZE + header_len];
    let header = VaultHeader::from_cbor_bytes(cbor_bytes)?;

    // 6. Extract payload ciphertext
    let payload = data[ENVELOPE_HEADER_SIZE + header_len..].to_vec();

    // Verify payload length matches header claims (payload_len + 16-byte Poly1305 tag)
    if (payload.len() as u64) != header.payload_len + 16 {
        return Err(VaultError::Corrupted(format!(
            "Payload ciphertext size {} does not match header declaration {}",
            payload.len(),
            header.payload_len + 16
        )));
    }

    Ok((envelope, header, payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vault_file_serialization_roundtrip() {
        let vid = VaultId::new_v4();
        let header = VaultHeader {
            schema_version: 1,
            generation: 1,
            created_at: 1000,
            updated_at: 1000,
            kdf_params: KdfParams {
                memory_kib: 32768,
                iterations: 1,
                parallelism: 1,
                salt: [1u8; 32],
            },
            password_slot: WrappingSlot {
                algorithm: 1,
                nonce: [2u8; 24],
                ciphertext: vec![0u8; 48],
            },
            recovery_slot: WrappingSlot {
                algorithm: 1,
                nonce: [3u8; 24],
                ciphertext: vec![0u8; 48],
            },
            payload_nonce: [4u8; 24],
            payload_len: 32, // 32 bytes plaintext + 16 bytes tag = 48 bytes ciphertext
        };

        let fake_ciphertext = vec![0xEEu8; 48]; // 32 + 16 tag
        let serialized = serialize_vault_file(&vid, &header, &fake_ciphertext).unwrap();

        let (env, parsed_header, parsed_payload) = parse_vault_file(&serialized).unwrap();
        assert_eq!(env.vault_id, vid);
        assert_eq!(parsed_header.generation, 1);
        assert_eq!(parsed_payload, fake_ciphertext);

        // Tampering with magic must be detected
        let mut bad_magic = serialized.clone();
        bad_magic[0] = b'X';
        assert!(parse_vault_file(&bad_magic).is_err());
    }
}
