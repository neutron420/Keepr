use vault_common::VaultId;

/// Domain-separated AAD for Password Wrapping Slot.
pub fn password_wrap_aad(vault_id: &VaultId, format_version: u16, generation: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(32 + 16 + 2 + 8);
    aad.extend_from_slice(b"devvault:aad:wrap:pwd:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad
}

/// Domain-separated AAD for Emergency Recovery Wrapping Slot.
pub fn recovery_wrap_aad(vault_id: &VaultId, format_version: u16, generation: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(32 + 16 + 2 + 8);
    aad.extend_from_slice(b"devvault:aad:wrap:rec:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
    aad
}

/// Domain-separated AAD for Payload Ciphertext.
/// Binds Vault ID, format version, schema version, and generation counter.
pub fn payload_aad(
    vault_id: &VaultId,
    format_version: u16,
    schema_version: u32,
    generation: u64,
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(32 + 16 + 2 + 4 + 8);
    aad.extend_from_slice(b"devvault:aad:payload:v1");
    aad.extend_from_slice(vault_id.as_bytes());
    aad.extend_from_slice(&format_version.to_le_bytes());
    aad.extend_from_slice(&schema_version.to_le_bytes());
    aad.extend_from_slice(&generation.to_le_bytes());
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
        assert_ne!(aad1, aad2);
        assert_ne!(aad1, aad3);
        assert_ne!(aad2, aad3);
    }
}
