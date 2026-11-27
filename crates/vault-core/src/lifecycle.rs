use crate::format::{VaultHeader, WindowsHelloSlot, WrappingSlot, CURRENT_FORMAT_VERSION};
use crate::models::Vault;
use rand::RngCore;
use sha2::{Digest, Sha256};
use vault_common::{VaultError, VaultId, VaultResult};
use vault_crypto::{
    combine_into_kek, decrypt_payload, derive_password_key, derive_windows_hello_kek,
    password_wrap_aad, recovery_wrap_aad, unwrap_dek, unwrap_dek_recovery, windows_hello_challenge,
    windows_hello_wrap_aad, wrap_dek, wrap_dek_recovery, DataEncryptionKey, KdfParams,
    RecoverySecret,
};
use vault_platform::hello::PlatformHelloProvider;

pub struct Lifecycle;

impl Lifecycle {
    /// Initialize a brand new encrypted vault container (Format v2 with full header-hash payload AAD).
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

        // 3. Encrypt initial empty vault payload (payload_aad binds full CBOR header hash for v2)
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
            windows_hello_slot: None,
        };

        let p_aad = header.payload_aad(&vault_id, CURRENT_FORMAT_VERSION)?;
        let p_ciphertext =
            vault_crypto::encrypt_payload_with_nonce(&dek, &p_nonce, &payload_bytes, &p_aad)?;

        Ok((vault_id, header, dek, recovery_secret, p_ciphertext))
    }

    /// Re-encrypt the active vault payload under Format v2 (upgrading legacy v1 containers cleanly
    /// and re-binding any header changes into payload AAD).
    pub fn seal_payload_v2(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        vault: &Vault,
        now: u64,
    ) -> VaultResult<Vec<u8>> {
        let payload_bytes = vault.to_payload_bytes()?;
        let p_nonce = vault_crypto::generate_nonce();
        header.payload_nonce = p_nonce;
        header.payload_len = payload_bytes.len() as u64;
        header.updated_at = now;

        let p_aad = header.payload_aad(vault_id, CURRENT_FORMAT_VERSION)?;
        vault_crypto::encrypt_payload_with_nonce(dek, &p_nonce, &payload_bytes, &p_aad)
    }

    /// Unlock a vault using master password and optional key file.
    pub fn unlock_with_password(
        header: &VaultHeader,
        vault_id: &VaultId,
        format_version: u16,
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

        // Decrypt and authenticate payload (v2 verifies SHA-256 of raw CBOR header)
        let p_aad = header.payload_aad(vault_id, format_version)?;
        let plaintext = decrypt_payload(&dek, &header.payload_nonce, payload_ciphertext, &p_aad)?;
        let vault = Vault::from_payload_bytes(&plaintext)?;

        Ok((dek, vault))
    }

    /// Unlock a vault using emergency recovery code.
    pub fn unlock_with_recovery(
        header: &VaultHeader,
        vault_id: &VaultId,
        format_version: u16,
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
        let p_aad = header.payload_aad(vault_id, format_version)?;
        let plaintext = decrypt_payload(&dek, &header.payload_nonce, payload_ciphertext, &p_aad)?;
        let vault = Vault::from_payload_bytes(&plaintext)?;

        Ok((dek, vault))
    }

    /// Enroll optional hardware-backed Windows Hello unlock on the current vault DEK and seal as v2.
    /// Does not modify Master Password or Recovery slots.
    #[allow(clippy::too_many_arguments)]
    pub fn enroll_windows_hello(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        vault: &Vault,
        provider: &dyn PlatformHelloProvider,
        parent_hwnd: Option<isize>,
        now: u64,
    ) -> VaultResult<(Option<String>, Vec<u8>)> {
        let previous_credential = header
            .windows_hello_slot
            .as_ref()
            .map(|s| s.credential_name(vault_id));

        let mut slot_id = [0u8; 16];
        let mut challenge_nonce = [0u8; 32];
        let mut hkdf_salt = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut slot_id);
        rand::rngs::OsRng.fill_bytes(&mut challenge_nonce);
        rand::rngs::OsRng.fill_bytes(&mut hkdf_salt);

        let draft_slot = WindowsHelloSlot {
            version: 1,
            provider: 1,
            slot_id,
            challenge_nonce,
            hkdf_salt,
            pubkey_sha256: [0u8; 32],
            public_key_spki: Vec::new(),
            wrapping_slot: WrappingSlot {
                algorithm: 1,
                nonce: [0u8; 24],
                ciphertext: Vec::new(),
            },
            enrolled_at: now,
        };
        let cred_name = draft_slot.credential_name(vault_id);
        let challenge = windows_hello_challenge(vault_id, &slot_id, &challenge_nonce);

        let enroll_res = provider.enroll_key(&cred_name, &challenge, parent_hwnd)?;

        let mut pubkey_sha256 = [0u8; 32];
        let pub_digest = Sha256::digest(&enroll_res.public_key_spki);
        pubkey_sha256.copy_from_slice(&pub_digest);

        let kek = derive_windows_hello_kek(
            &enroll_res.challenge_signature,
            &hkdf_salt,
            vault_id,
            &slot_id,
        )?;
        let wh_aad = windows_hello_wrap_aad(
            vault_id,
            CURRENT_FORMAT_VERSION,
            header.generation,
            &slot_id,
            &pubkey_sha256,
        );
        let (wrap_nonce, wrapped_dek) = wrap_dek(&kek, dek, &wh_aad)?;

        header.windows_hello_slot = Some(WindowsHelloSlot {
            version: 1,
            provider: 1,
            slot_id,
            challenge_nonce,
            hkdf_salt,
            pubkey_sha256,
            public_key_spki: enroll_res.public_key_spki,
            wrapping_slot: WrappingSlot {
                algorithm: 1,
                nonce: wrap_nonce,
                ciphertext: wrapped_dek,
            },
            enrolled_at: now,
        });

        let p_ciphertext = Self::seal_payload_v2(header, vault_id, dek, vault, now)?;
        Ok((previous_credential, p_ciphertext))
    }

    /// Unlock vault using Windows Hello hardware signing key. Fails closed on cancel, reset, or tampering.
    pub fn unlock_with_windows_hello(
        header: &VaultHeader,
        vault_id: &VaultId,
        format_version: u16,
        provider: &dyn PlatformHelloProvider,
        parent_hwnd: Option<isize>,
        payload_ciphertext: &[u8],
    ) -> VaultResult<(DataEncryptionKey, Vault)> {
        if format_version < 2 {
            return Err(VaultError::Unsupported(
                "Windows Hello unlock requires vault format v2".into(),
            ));
        }

        let slot = header.windows_hello_slot.as_ref().ok_or_else(|| {
            VaultError::Unsupported("Windows Hello unlock is not enabled for this vault".into())
        })?;
        slot.validate()?;

        let challenge = windows_hello_challenge(vault_id, &slot.slot_id, &slot.challenge_nonce);
        let cred_name = slot.credential_name(vault_id);

        let sig = provider.sign_challenge(&cred_name, &challenge, parent_hwnd)?;

        if !provider.verify_rsa_pkcs1_sha256(&slot.public_key_spki, &challenge, &sig)? {
            return Err(VaultError::InvalidCredentials);
        }

        let kek = derive_windows_hello_kek(&sig, &slot.hkdf_salt, vault_id, &slot.slot_id)?;
        let wh_aad = windows_hello_wrap_aad(
            vault_id,
            CURRENT_FORMAT_VERSION,
            header.generation,
            &slot.slot_id,
            &slot.pubkey_sha256,
        );

        let dek = unwrap_dek(
            &kek,
            &slot.wrapping_slot.nonce,
            &slot.wrapping_slot.ciphertext,
            &wh_aad,
        )?;

        let p_aad = header.payload_aad(vault_id, format_version)?;
        let plaintext = decrypt_payload(&dek, &header.payload_nonce, payload_ciphertext, &p_aad)?;
        let vault = Vault::from_payload_bytes(&plaintext)?;

        Ok((dek, vault))
    }

    /// Disable Windows Hello unlock by removing the wrapping slot and re-sealing payload under v2.
    pub fn disable_windows_hello(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        vault: &Vault,
        now: u64,
    ) -> VaultResult<(Option<String>, Vec<u8>)> {
        let removed_cred = header
            .windows_hello_slot
            .take()
            .map(|s| s.credential_name(vault_id));
        let p_ciphertext = Self::seal_payload_v2(header, vault_id, dek, vault, now)?;
        Ok((removed_cred, p_ciphertext))
    }

    /// Change master password: rewraps the existing DEK without changing the DEK.
    /// For v2 containers (or when `vault` is present), re-seals payload AAD against the updated header hash.
    pub fn change_master_password(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        vault: &Vault,
        new_password: &str,
        new_key_file_bytes: Option<&[u8]>,
        now: u64,
    ) -> VaultResult<Vec<u8>> {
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

        Self::seal_payload_v2(header, vault_id, dek, vault, now)
    }

    /// Rotate recovery code: generates fresh 256-bit recovery code and rewraps existing DEK.
    pub fn rotate_recovery_code(
        header: &mut VaultHeader,
        vault_id: &VaultId,
        dek: &DataEncryptionKey,
        vault: &Vault,
        now: u64,
    ) -> VaultResult<(RecoverySecret, Vec<u8>)> {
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

        let p_ciphertext = Self::seal_payload_v2(header, vault_id, dek, vault, now)?;
        Ok((new_secret, p_ciphertext))
    }

    /// Full DEK Rotation (Compromise Recovery):
    /// Generates a new DEK, re-encrypts payload under v2, rewraps password & recovery slots,
    /// increments generation, and invalidates any stale Windows Hello slot (returning credential name to delete).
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
    ) -> VaultResult<(DataEncryptionKey, Option<String>, Vec<u8>)> {
        let new_dek = DataEncryptionKey::generate();
        let removed_wh = header
            .windows_hello_slot
            .take()
            .map(|s| s.credential_name(vault_id));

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
        let p_aad = header.payload_aad(vault_id, CURRENT_FORMAT_VERSION)?;
        let p_ciphertext = vault_crypto::encrypt_payload_with_nonce(
            &new_dek,
            &p_nonce,
            payload_plaintext,
            &p_aad,
        )?;

        Ok((new_dek, removed_wh, p_ciphertext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vault_platform::hello::testing::{MockBehavior, MockHelloProvider};

    #[test]
    fn test_full_lifecycle_and_rotations() {
        let password = "initial-secure-password-123";
        let (vid, mut header, dek, rec_secret, ciphertext) =
            Lifecycle::initialize_vault(password, None, 1000).unwrap();

        // 1. Unlock with password
        let (unlocked_dek, vault) = Lifecycle::unlock_with_password(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            password,
            None,
            &ciphertext,
        )
        .unwrap();
        assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());
        assert_eq!(vault.id, vid);

        // 2. Unlock with recovery code
        let rec_code = rec_secret.to_formatted_code();
        let (rec_dek, _) = Lifecycle::unlock_with_recovery(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &rec_code,
            &ciphertext,
        )
        .unwrap();
        assert_eq!(dek.as_bytes(), rec_dek.as_bytes());

        // 3. Enroll & unlock with mocked Windows Hello
        let mock_wh = MockHelloProvider::new();
        let (_, wh_ciphertext) =
            Lifecycle::enroll_windows_hello(&mut header, &vid, &dek, &vault, &mock_wh, None, 1002)
                .unwrap();
        assert!(header.windows_hello_slot.is_some());

        let (wh_dek, _) = Lifecycle::unlock_with_windows_hello(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &mock_wh,
            None,
            &wh_ciphertext,
        )
        .unwrap();
        assert_eq!(dek.as_bytes(), wh_dek.as_bytes());

        // User cancellation / missing key / non-deterministic sig must fail closed
        mock_wh.set_behavior(MockBehavior::UserCanceled);
        assert!(Lifecycle::unlock_with_windows_hello(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &mock_wh,
            None,
            &wh_ciphertext
        )
        .is_err());

        mock_wh.set_behavior(MockBehavior::NonDeterministicSignature);
        assert!(Lifecycle::unlock_with_windows_hello(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &mock_wh,
            None,
            &wh_ciphertext
        )
        .is_err());
        mock_wh.set_behavior(MockBehavior::Success);

        // 4. Password Change (rewrap DEK & re-seal v2 payload AAD)
        let new_password = "changed-password-456";
        let pwd_ciphertext = Lifecycle::change_master_password(
            &mut header,
            &vid,
            &dek,
            &vault,
            new_password,
            None,
            1005,
        )
        .unwrap();

        assert!(Lifecycle::unlock_with_password(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            password,
            None,
            &pwd_ciphertext
        )
        .is_err());
        let (new_pwd_dek, _) = Lifecycle::unlock_with_password(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            new_password,
            None,
            &pwd_ciphertext,
        )
        .unwrap();
        assert_eq!(dek.as_bytes(), new_pwd_dek.as_bytes());

        // Windows Hello still unlocks cleanly after password change
        assert!(Lifecycle::unlock_with_windows_hello(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &mock_wh,
            None,
            &pwd_ciphertext
        )
        .is_ok());

        // 5. Recovery Rotation
        let (new_rec_secret, rec_rot_ciphertext) =
            Lifecycle::rotate_recovery_code(&mut header, &vid, &dek, &vault, 1010).unwrap();
        assert_ne!(rec_secret.as_bytes(), new_rec_secret.as_bytes());
        assert!(Lifecycle::unlock_with_recovery(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &rec_code,
            &rec_rot_ciphertext
        )
        .is_err());

        let (new_rec_dek, _) = Lifecycle::unlock_with_recovery(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            &new_rec_secret.to_formatted_code(),
            &rec_rot_ciphertext,
        )
        .unwrap();
        assert_eq!(dek.as_bytes(), new_rec_dek.as_bytes());

        // 6. DEK Rotation clears Windows Hello slot cleanly
        let plaintext = vault.to_payload_bytes().unwrap();
        let (rotated_dek, removed_cred, new_ciphertext) = Lifecycle::rotate_dek(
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
        assert!(removed_cred.is_some());
        assert!(header.windows_hello_slot.is_none());
        assert_ne!(dek.as_bytes(), rotated_dek.as_bytes());
        assert_eq!(header.generation, 2);

        let (final_dek, _) = Lifecycle::unlock_with_password(
            &header,
            &vid,
            CURRENT_FORMAT_VERSION,
            new_password,
            None,
            &new_ciphertext,
        )
        .unwrap();
        assert_eq!(rotated_dek.as_bytes(), final_dek.as_bytes());
    }
}
