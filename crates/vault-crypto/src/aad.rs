use sha2::{Digest, Sha256};
use vault_common::VaultId;

/// Domain-separated AAD for Password Wrapping Slot.
pub fn password_wrap_aad(vault_id: &VaultId, format_version: u16, generation: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(24 + 16 + 2 + 8);
    aad.extend_from_slice(b"devvault:aad:wrap:pwd:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad
}

/// Domain-separated AAD for Emergency Recovery Wrapping Slot.
pub fn recovery_wrap_aad(vault_id: &VaultId, format_version: u16, generation: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(24 + 16 + 2 + 8);
    aad.extend_from_slice(b"devvault:aad:wrap:rec:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad
}

/// Deterministic challenge bytes signed by Windows Hello KeyCredentialManager (RSASSA-PKCS1-v1_5 SHA-256).
pub fn windows_hello_challenge(
    vault_id: &VaultId,
    slot_id: &[u8; 16],
    challenge_nonce: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"devvault:wh:challenge:v1");
    hasher.update(vault_id.as_bytes());
    hasher.update(slot_id);
    hasher.update(challenge_nonce);
    let result = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

/// Domain-separated AAD for Windows Hello DEK Wrapping Slot.
pub fn windows_hello_wrap_aad(
    vault_id: &VaultId,
    format_version: u16,
    generation: u64,
    slot_id: &[u8; 16],
    pubkey_sha256: &[u8; 32],
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(23 + 16 + 2 + 8 + 16 + 32);
    aad.extend_from_slice(b"devvault:aad:wrap:wh:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad.extend_from_slice(slot_id);
    aad.extend_from_slice(pubkey_sha256);
    aad
}

/// Domain-separated AAD for Format v1 Payload Ciphertext (backward read compatibility).
pub fn payload_aad(
    vault_id: &VaultId,
    format_version: u16,
    schema_version: u32,
    generation: u64,
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(23 + 16 + 2 + 4 + 8);
    aad.extend_from_slice(b"devvault:aad:payload:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&schema_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad
}

/// Domain-separated AAD for Format v2 Payload Ciphertext.
/// Binds Vault ID, format version, schema version, generation counter, and SHA-256 of raw CBOR header.
pub fn payload_aad_v2(
    vault_id: &VaultId,
    format_version: u16,
    schema_version: u32,
    generation: u64,
    header_hash: &[u8; 32],
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(23 + 16 + 2 + 4 + 8 + 32);
    aad.extend_from_slice(b"devvault:aad:payload:v2");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&schema_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad.extend_from_slice(header_hash);
    aad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aad_domain_separation() {
        let vid = VaultId::new_v4();
        let aad1 = password_wrap_aad(&vid, 1, 1);
        let aad2 = recovery_wrap_aad(&vid, 1, 1);
        let aad3 = payload_aad(&vid, 1, 1, 1);
        let aad4 = windows_hello_wrap_aad(&vid, 2, 1, &[7u8; 16], &[8u8; 32]);
        let aad5 = payload_aad_v2(&vid, 2, 1, 1, &[9u8; 32]);
        assert_ne!(aad1, aad2);
        assert_ne!(aad1, aad3);
        assert_ne!(aad2, aad3);
        assert_ne!(aad1, aad4);
        assert_ne!(aad3, aad5);
    }
}
