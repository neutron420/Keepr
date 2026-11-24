use crate::format::{VaultHeader, WrappingSlot};
use crate::models::Vault;
use vault_common::{VaultId, VaultResult};
use vault_crypto::{
    combine_into_kek, decrypt_payload, derive_password_key, password_wrap_aad, payload_aad,
    recovery_wrap_aad, unwrap_dek, unwrap_dek_recovery, wrap_dek, wrap_dek_recovery,
    DataEncryptionKey, KdfParams, RecoverySecret,
};

pub struct Lifecycle;

impl Lifecycle {
    /// Initialize a brand new encrypted vault container.
    pub fn initialize_vault(
        password: &str,
        key_file_bytes: Option<&[u8]>,
        now: u64,
    ) -> VaultResult<(
        VaultId,
        VaultHeader,
        DataEncryptionKey,
        RecoverySecret,
        Vec<u8>,
    )> {
        let vault_id = VaultId::new_v4();
        let dek = DataEncryptionKey::generate();
        let recovery_secret = RecoverySecret::generate();

        // 1. Password wrapping slot
        let kdf_params = KdfParams::new_random();
        let pwd_key = derive_password_key(password.as_bytes(), &kdf_params)?;
        let kek = combine_into_kek(&pwd_key, key_file_bytes, &vault_id)?;

        let pwd_aad = password_wrap_aad(&vault_id, 1, 1);
        let (pwd_nonce, pwd_ciphertext) = wrap_dek(&kek, &dek, &pwd_aad)?;

        // 2. Recovery wrapping slot
        let rk = recovery_secret.derive_recovery_key()?;
        let rec_aad = recovery_wrap_aad(&vault_id, 1, 1);
        let (rec_nonce, rec_ciphertext) = wrap_dek_recovery(&rk, &dek, &rec_aad)?;

        // 3. Encrypt initial empty vault payload
        let initial_vault = Vault::new(vault_id);
        let payload_bytes = initial_vault.to_payload_bytes()?;
        let p_nonce = vault_crypto::generate_nonce();

        let header = VaultHeader {
            schema_version: 1,
            generation: 1,
            created_at: now,
            updated_at: now,
            kdf_params,
            password_slot: WrappingSlot {
                algorithm: 1,
                nonce: pwd_nonce,
                ciphertext: pwd_ciphertext,
            },
            recovery_slot: WrappingSlot {
                algorithm: 1,
                nonce: rec_nonce,
                ciphertext: rec_ciphertext,
            },
            payload_nonce: p_nonce,
            payload_len: payload_bytes.len() as u64,
        };

        let p_aad = payload_aad(&vault_id, 1, 1, 1);
        let p_ciphertext =
            vault_crypto::encrypt_payload_with_nonce(&dek, &p_nonce, &payload_bytes, &p_aad)?;

        Ok((vault_id, header, dek, recovery_secret, p_ciphertext))
    }

    /// Unlock a vault using master password and optional key file.
    pub fn unlock_with_password(
        header: &VaultHeader,
        vault_id: &VaultId,
        password: &str,
        key_file_bytes: Option<&[u8]>,
        payload_ciphertext: &[u8],
    ) -> VaultResult<(DataEncryptionKey, Vault)> {
        let pwd_key = derive_password_key(password.as_bytes(), &header.kdf_params)?;
        let kek = combine_into_kek(&pwd_key, key_file_bytes, vault_id)?;

        let pwd_aad = password_wrap_aad(vault_id, 1, header.generation);
        let dek = unwrap_dek(
            &kek,
            &header.password_slot.nonce,
            &header.password_slot.ciphertext,
            &pwd_aad,
        )?;

        // Decrypt and authenticate payload
        let p_aad = payload_aad(vault_id, 1, header.schema_version, header.generation);
        let plaintext = decrypt_payload(&dek, &header.payload_nonce, payload_ciphertext, &p_aad)?;
        let vault = Vault::from_payload_bytes(&plaintext)?;

        Ok((dek, vault))
    }

    /// Unlock a vault using emergency recovery code.
    pub fn unlock_with_recovery(
        header: &VaultHeader,
        vault_id: &VaultId,
        recovery_code: &str,
        payload_ciphertext: &[u8],
    ) -> VaultResult<(DataEncryptionKey, Vault)> {
        let recovery_secret = RecoverySecret::from_formatted_code(recovery_code)?;
        let rk = recovery_secret.derive_recovery_key()?;

        let rec_aad = recovery_wrap_aad(vault_id, 1, header.generation);
        let dek = unwrap_dek_recovery(
            &rk,
            &header.recovery_slot.nonce,
            &header.recovery_slot.ciphertext,
            &rec_aad,
        )?;

        // Decrypt and authenticate payload
        let p_aad = payload_aad(vault_id, 1, header.schema_version, header.generation);
        let plaintext = decrypt_payload(&dek, &header.payload_nonce, payload_ciphertext, &p_aad)?;
        let vault = Vault::from_payload_bytes(&plaintext)?;

        Ok((dek, vault))
    }

    /// Change master password: rewraps the existing DEK without re-encrypting the payload!
    pub fn change_master_password(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        new_password: &str,
        new_key_file_bytes: Option<&[u8]>,
        now: u64,
    ) -> VaultResult<()> {
        let new_kdf_params = KdfParams::new_random();
        let pwd_key = derive_password_key(new_password.as_bytes(), &new_kdf_params)?;
        let kek = combine_into_kek(&pwd_key, new_key_file_bytes, vault_id)?;

        let pwd_aad = password_wrap_aad(vault_id, 1, header.generation);
        let (pwd_nonce, pwd_ciphertext) = wrap_dek(&kek, dek, &pwd_aad)?;

        header.kdf_params = new_kdf_params;
        header.password_slot = WrappingSlot {
            algorithm: 1,
            nonce: pwd_nonce,
            ciphertext: pwd_ciphertext,
        };
        header.updated_at = now;

        Ok(())
    }

    /// Rotate recovery code: generates fresh 256-bit recovery code and rewraps existing DEK.
    pub fn rotate_recovery_code(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        now: u64,
    ) -> VaultResult<RecoverySecret> {
        let new_secret = RecoverySecret::generate();
        let rk = new_secret.derive_recovery_key()?;

        let rec_aad = recovery_wrap_aad(vault_id, 1, header.generation);
        let (rec_nonce, rec_ciphertext) = wrap_dek_recovery(&rk, dek, &rec_aad)?;

        header.recovery_slot = WrappingSlot {
            algorithm: 1,
            nonce: rec_nonce,
            ciphertext: rec_ciphertext,
        };
        header.updated_at = now;

        Ok(new_secret)
    }

    /// Full DEK Rotation (Compromise Recovery):
    /// Generates a new DEK, re-encrypts payload, rewraps DEK in all slots, increments generation.
    #[allow(clippy::too_many_arguments)]
    pub fn rotate_dek(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        _old_dek: &DataEncryptionKey,
        payload_plaintext: &[u8],
        password: &str,
        key_file_bytes: Option<&[u8]>,
        recovery_secret: &RecoverySecret,
        now: u64,
    ) -> VaultResult<(DataEncryptionKey, Vec<u8>)> {
        let new_dek = DataEncryptionKey::generate();
        header.generation += 1;
        header.updated_at = now;

        // 1. Rewrap under password
        let pwd_key = derive_password_key(password.as_bytes(), &header.kdf_params)?;
        let kek = combine_into_kek(&pwd_key, key_file_bytes, vault_id)?;
        let pwd_aad = password_wrap_aad(vault_id, 1, header.generation);
        let (pwd_nonce, pwd_ciphertext) = wrap_dek(&kek, &new_dek, &pwd_aad)?;
        header.password_slot = WrappingSlot {
            algorithm: 1,
            nonce: pwd_nonce,
            ciphertext: pwd_ciphertext,
        };

        // 2. Rewrap under recovery
        let rk = recovery_secret.derive_recovery_key()?;
        let rec_aad = recovery_wrap_aad(vault_id, 1, header.generation);
        let (rec_nonce, rec_ciphertext) = wrap_dek_recovery(&rk, &new_dek, &rec_aad)?;
        header.recovery_slot = WrappingSlot {
            algorithm: 1,
            nonce: rec_nonce,
            ciphertext: rec_ciphertext,
        };

        // 3. Re-encrypt payload
        let p_nonce = vault_crypto::generate_nonce();
        header.payload_nonce = p_nonce;
        header.payload_len = payload_plaintext.len() as u64;
        let p_aad = payload_aad(vault_id, 1, header.schema_version, header.generation);
        let p_ciphertext = vault_crypto::encrypt_payload_with_nonce(
            &new_dek,
            &p_nonce,
            payload_plaintext,
            &p_aad,
        )?;

        Ok((new_dek, p_ciphertext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_lifecycle_and_rotations() {
        let password = "initial-secure-password-123";
        let (vid, mut header, dek, rec_secret, ciphertext) =
            Lifecycle::initialize_vault(password, None, 1000).unwrap();

        // 1. Unlock with password
        let (unlocked_dek, vault) =
            Lifecycle::unlock_with_password(&header, &vid, password, None, &ciphertext).unwrap();
        assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());
        assert_eq!(vault.id, vid);

        // 2. Unlock with recovery code
        let rec_code = rec_secret.to_formatted_code();
        let (rec_dek, _) =
            Lifecycle::unlock_with_recovery(&header, &vid, &rec_code, &ciphertext).unwrap();
        assert_eq!(dek.as_bytes(), rec_dek.as_bytes());

        // 3. Password Change (rewrap DEK without re-encrypting payload)
        let new_password = "changed-password-456";
        Lifecycle::change_master_password(&mut header, &vid, &dek, new_password, None, 1005)
            .unwrap();

        // Old password must fail
        assert!(
            Lifecycle::unlock_with_password(&header, &vid, password, None, &ciphertext).is_err()
        );
        // New password succeeds
        let (new_pwd_dek, _) =
            Lifecycle::unlock_with_password(&header, &vid, new_password, None, &ciphertext)
                .unwrap();
        assert_eq!(dek.as_bytes(), new_pwd_dek.as_bytes());

        // 4. Recovery Rotation
        let new_rec_secret =
            Lifecycle::rotate_recovery_code(&mut header, &vid, &dek, 1010).unwrap();
        assert_ne!(rec_secret.as_bytes(), new_rec_secret.as_bytes());

        // Old recovery code must fail
        assert!(Lifecycle::unlock_with_recovery(&header, &vid, &rec_code, &ciphertext).is_err());
        // New recovery code succeeds
        let (new_rec_dek, _) = Lifecycle::unlock_with_recovery(
            &header,
            &vid,
            &new_rec_secret.to_formatted_code(),
            &ciphertext,
        )
        .unwrap();
        assert_eq!(dek.as_bytes(), new_rec_dek.as_bytes());

        // 5. DEK Rotation
        let plaintext = vault.to_payload_bytes().unwrap();
        let (rotated_dek, new_ciphertext) = Lifecycle::rotate_dek(
            &mut header,
            &vid,
            &dek,
            &plaintext,
            new_password,
            None,
            &new_rec_secret,
            1015,
        )
        .unwrap();
        assert_ne!(dek.as_bytes(), rotated_dek.as_bytes());
        assert_eq!(header.generation, 2);

        // Unlock with rotated DEK
        let (final_dek, _) =
            Lifecycle::unlock_with_password(&header, &vid, new_password, None, &new_ciphertext)
                .unwrap();
        assert_eq!(rotated_dek.as_bytes(), final_dek.as_bytes());
    }
}
