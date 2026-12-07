use rand::RngCore;
use std::fmt;
use vault_common::{SecretString, VaultError, VaultResult};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct DataEncryptionKey(pub [u8; 32]);

impl DataEncryptionKey {
    pub fn generate() -> Self {
        let mut key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key);
        Self(key)
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for DataEncryptionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DataEncryptionKey([REDACTED])")
    }
}

#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct KeyEncryptionKey(pub [u8; 32]);

impl KeyEncryptionKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for KeyEncryptionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyEncryptionKey([REDACTED])")
    }
}

#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct RecoveryKey(pub [u8; 32]);

impl RecoveryKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for RecoveryKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryKey([REDACTED])")
    }
}

#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct DerivedPasswordKey(pub [u8; 32]);

impl DerivedPasswordKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for DerivedPasswordKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DerivedPasswordKey([REDACTED])")
    }
}

const SECRET_ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^&*-_=+";

/// Generates 32 CSPRNG bytes for an optional Vault key-file.
pub fn generate_key_file_bytes() -> Zeroizing<[u8; 32]> {
    let mut bytes = Zeroizing::new([0u8; 32]);
    rand::rngs::OsRng.fill_bytes(&mut *bytes);
    bytes
}

/// Generates an unbiased high-entropy secret token of `length` (`16..=128`) characters.
pub fn generate_secret_string(length: usize) -> VaultResult<SecretString> {
    if !(16..=128).contains(&length) {
        return Err(VaultError::Storage(
            "Generated secret length must be between 16 and 128 characters".into(),
        ));
    }

    let charset_len = SECRET_ALPHABET.len() as u32;
    let limit = (u32::MAX / charset_len) * charset_len;
    let mut out = Zeroizing::new(String::with_capacity(length));
    let mut rng = rand::rngs::OsRng;

    while out.len() < length {
        let val = rng.next_u32();
        if val < limit {
            let idx = (val % charset_len) as usize;
            out.push(SECRET_ALPHABET[idx] as char);
        }
    }

    Ok(SecretString::from(out.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dek_generation_and_debug_redaction() {
        let dek1 = DataEncryptionKey::generate();
        let dek2 = DataEncryptionKey::generate();
        assert_ne!(dek1.as_bytes(), dek2.as_bytes());
        assert_eq!(format!("{:?}", dek1), "DataEncryptionKey([REDACTED])");
    }

    #[test]
    fn test_secret_and_keyfile_generation() {
        let kf1 = generate_key_file_bytes();
        let kf2 = generate_key_file_bytes();
        assert_ne!(&*kf1, &*kf2);

        assert!(generate_secret_string(8).is_err());
        assert!(generate_secret_string(200).is_err());
        let s1 = generate_secret_string(32).unwrap();
        let s2 = generate_secret_string(32).unwrap();
        assert_eq!(s1.expose_secret().len(), 32);
        assert_ne!(s1.expose_secret(), s2.expose_secret());
    }
}
