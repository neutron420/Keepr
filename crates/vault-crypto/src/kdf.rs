use crate::keys::{DerivedPasswordKey, KeyEncryptionKey};
use argon2::{Algorithm, Argon2, Params, Version};
use hkdf::Hkdf;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use vault_common::{VaultError, VaultId, VaultResult};

pub const MIN_MEMORY_KIB: u32 = 32 * 1024; // 32 MiB
pub const MAX_MEMORY_KIB: u32 = 1024 * 1024; // 1 GiB
pub const DEFAULT_MEMORY_KIB: u32 = 64 * 1024; // 64 MiB

pub const MIN_ITERATIONS: u32 = 1;
pub const MAX_ITERATIONS: u32 = 20;
pub const DEFAULT_ITERATIONS: u32 = 3;

pub const MIN_PARALLELISM: u32 = 1;
pub const MAX_PARALLELISM: u32 = 16;
pub const DEFAULT_PARALLELISM: u32 = 4;

/// Serialized Argon2id parameters stored in the vault metadata.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    #[serde(with = "serde_salt")]
    pub salt: [u8; 32],
}

mod serde_salt {
    use serde::{Deserializer, Serializer};

    pub fn serialize<S>(salt: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_bytes(salt)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 32], D::Error>
    where
        D: Deserializer<'de>,
    {
        let bytes: Vec<u8> = serde::Deserialize::deserialize(deserializer)?;
        if bytes.len() != 32 {
            return Err(serde::de::Error::custom("Salt must be exactly 32 bytes"));
        }
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&bytes);
        Ok(arr)
    }
}

impl KdfParams {
    /// Create new default Argon2id parameters with a fresh OS CSPRNG salt.
    pub fn new_random() -> Self {
        let mut salt = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        Self {
            memory_kib: DEFAULT_MEMORY_KIB,
            iterations: DEFAULT_ITERATIONS,
            parallelism: DEFAULT_PARALLELISM,
            salt,
        }
    }

    /// Strict parameter validation to reject resource exhaustion attacks.
    pub fn validate(&self) -> VaultResult<()> {
        if !(MIN_MEMORY_KIB..=MAX_MEMORY_KIB).contains(&self.memory_kib) {
            return Err(VaultError::InvalidKdfParam(format!(
                "Memory cost {} KiB outside allowed range [{}..{}]",
                self.memory_kib, MIN_MEMORY_KIB, MAX_MEMORY_KIB
            )));
        }
        if !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&self.iterations) {
            return Err(VaultError::InvalidKdfParam(format!(
                "Iterations {} outside allowed range [{}..{}]",
                self.iterations, MIN_ITERATIONS, MAX_ITERATIONS
            )));
        }
        if !(MIN_PARALLELISM..=MAX_PARALLELISM).contains(&self.parallelism) {
            return Err(VaultError::InvalidKdfParam(format!(
                "Parallelism {} outside allowed range [{}..{}]",
                self.parallelism, MIN_PARALLELISM, MAX_PARALLELISM
            )));
        }
        Ok(())
    }
}

impl Default for KdfParams {
    fn default() -> Self {
        Self::new_random()
    }
}

/// Derive a 32-byte password key using Argon2id.
pub fn derive_password_key(password: &[u8], params: &KdfParams) -> VaultResult<DerivedPasswordKey> {
    params.validate()?;

    let argon_params = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(32),
    )
    .map_err(|e| VaultError::InvalidKdfParam(e.to_string()))?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);

    let mut output = [0u8; 32];
    argon2
        .hash_password_into(password, &params.salt, &mut output)
        .map_err(|e| VaultError::InvalidKdfParam(e.to_string()))?;

    Ok(DerivedPasswordKey::from_bytes(output))
}

/// Combine derived password key and optional key-file bytes using HKDF-SHA256
/// into the final 32-byte Key Encryption Key (KEK).
pub fn combine_into_kek(
    password_key: &DerivedPasswordKey,
    key_file_bytes: Option<&[u8]>,
    vault_id: &VaultId,
) -> VaultResult<KeyEncryptionKey> {
    let mut ikm = zeroize::Zeroizing::new(Vec::with_capacity(
        32 + key_file_bytes.map_or(0, |k| k.len()),
    ));
    ikm.extend_from_slice(password_key.as_bytes());
    if let Some(kf) = key_file_bytes {
        ikm.extend_from_slice(kf);
    }

    let hk = Hkdf::<Sha256>::new(Some(vault_id.as_bytes()), &ikm);
    let mut kek = [0u8; 32];
    hk.expand(b"devvault:kek:v1", &mut kek)
        .map_err(|_| VaultError::AeadError)?;

    Ok(KeyEncryptionKey::from_bytes(kek))
}

/// Derive a 32-byte Key Encryption Key (KEK) from a deterministic Windows Hello signature
/// using HKDF-SHA256 bound to vault_id, slot_id, and random hkdf_salt.
pub fn derive_windows_hello_kek(
    signature: &[u8],
    hkdf_salt: &[u8; 32],
    vault_id: &VaultId,
    slot_id: &[u8; 16],
) -> VaultResult<KeyEncryptionKey> {
    if signature.is_empty() {
        return Err(VaultError::InvalidCredentials);
    }

    let mut info = Vec::with_capacity(18 + 16 + 16);
    info.extend_from_slice(b"devvault:wh:kek:v1");
    info.extend_from_slice(vault_id.as_bytes());
    info.extend_from_slice(slot_id);

    let hk = Hkdf::<Sha256>::new(Some(hkdf_salt), signature);
    let mut kek = [0u8; 32];
    hk.expand(&info, &mut kek)
        .map_err(|_| VaultError::AeadError)?;

    Ok(KeyEncryptionKey::from_bytes(kek))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kdf_params_validation_bounds() {
        let mut params = KdfParams::new_random();
        assert!(params.validate().is_ok());

        params.memory_kib = 1024; // Too low (< 32MB)
        assert!(params.validate().is_err());

        params.memory_kib = 2 * 1024 * 1024; // Too high (> 1GB)
        assert!(params.validate().is_err());
    }

    #[test]
    fn test_derive_and_combine_kek() {
        let params = KdfParams {
            memory_kib: 32768, // 32MB for quick test
            iterations: 1,
            parallelism: 1,
            salt: [42u8; 32],
        };
        let pkey = derive_password_key(b"test-password-123", &params).unwrap();
        let vid = VaultId::new_v4();

        let kek1 = combine_into_kek(&pkey, None, &vid).unwrap();
        let kek2 = combine_into_kek(&pkey, None, &vid).unwrap();
        assert_eq!(kek1, kek2);

        let key_file = [7u8; 32];
        let kek_with_file = combine_into_kek(&pkey, Some(&key_file), &vid).unwrap();
        assert_ne!(kek1, kek_with_file);
    }
}
