use crate::keys::{DataEncryptionKey, KeyEncryptionKey, RecoveryKey};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use vault_common::{VaultError, VaultResult};

pub const NONCE_SIZE: usize = 24;
pub const TAG_SIZE: usize = 16;
pub const WRAPPED_DEK_SIZE: usize = 32 + TAG_SIZE; // 48 bytes

/// Generate a fresh 24-byte nonce using the OS CSPRNG.
pub fn generate_nonce() -> [u8; NONCE_SIZE] {
    let mut nonce = [0u8; NONCE_SIZE];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    nonce
}

/// Encrypt arbitrary payload bytes using the DEK, a specific nonce, and domain-separated AAD.
pub fn encrypt_payload_with_nonce(
    dek: &DataEncryptionKey,
    nonce: &[u8; NONCE_SIZE],
    plaintext: &[u8],
    aad: &[u8],
) -> VaultResult<Vec<u8>> {
    let cipher =
        XChaCha20Poly1305::new_from_slice(dek.as_bytes()).map_err(|_| VaultError::AeadError)?;
    let xnonce = XNonce::from_slice(nonce);

    cipher
        .encrypt(
            xnonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| VaultError::AeadError)
}

/// Encrypt arbitrary payload bytes using the DEK and domain-separated AAD.
pub fn encrypt_payload(
    dek: &DataEncryptionKey,
    plaintext: &[u8],
    aad: &[u8],
) -> VaultResult<([u8; NONCE_SIZE], Vec<u8>)> {
    let nonce = generate_nonce();
    let ciphertext = encrypt_payload_with_nonce(dek, &nonce, plaintext, aad)?;
    Ok((nonce, ciphertext))
}

/// Decrypt payload bytes using the DEK, verifying the Poly1305 authentication tag and AAD.
pub fn decrypt_payload(
    dek: &DataEncryptionKey,
    nonce: &[u8; NONCE_SIZE],
    ciphertext: &[u8],
    aad: &[u8],
) -> VaultResult<Vec<u8>> {
    let cipher =
        XChaCha20Poly1305::new_from_slice(dek.as_bytes()).map_err(|_| VaultError::AeadError)?;
    let xnonce = XNonce::from_slice(nonce);

    cipher
        .decrypt(
            xnonce,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| VaultError::AeadError)
}

/// Wrap a DEK under a Key Encryption Key (KEK).
pub fn wrap_dek(
    kek: &KeyEncryptionKey,
    dek: &DataEncryptionKey,
    aad: &[u8],
) -> VaultResult<([u8; NONCE_SIZE], Vec<u8>)> {
    let nonce = generate_nonce();
    let cipher =
        XChaCha20Poly1305::new_from_slice(kek.as_bytes()).map_err(|_| VaultError::AeadError)?;
    let xnonce = XNonce::from_slice(&nonce);

    let ciphertext = cipher
        .encrypt(
            xnonce,
            Payload {
                msg: dek.as_bytes(),
                aad,
            },
        )
        .map_err(|_| VaultError::AeadError)?;

    Ok((nonce, ciphertext))
}

/// Unwrap a DEK using a Key Encryption Key (KEK).
pub fn unwrap_dek(
    kek: &KeyEncryptionKey,
    nonce: &[u8; NONCE_SIZE],
    wrapped_dek: &[u8],
    aad: &[u8],
) -> VaultResult<DataEncryptionKey> {
    if wrapped_dek.len() != WRAPPED_DEK_SIZE {
        return Err(VaultError::Corrupted(format!(
            "Wrapped DEK length is {} bytes, expected {}",
            wrapped_dek.len(),
            WRAPPED_DEK_SIZE
        )));
    }

    let cipher =
        XChaCha20Poly1305::new_from_slice(kek.as_bytes()).map_err(|_| VaultError::AeadError)?;
    let xnonce = XNonce::from_slice(nonce);

    let plaintext = cipher
        .decrypt(
            xnonce,
            Payload {
                msg: wrapped_dek,
                aad,
            },
        )
        .map_err(|_| VaultError::InvalidCredentials)?;

    if plaintext.len() != 32 {
        return Err(VaultError::Corrupted(
            "Unwrapped key length != 32 bytes".into(),
        ));
    }

    let mut key = [0u8; 32];
    key.copy_from_slice(&plaintext);
    Ok(DataEncryptionKey::from_bytes(key))
}

/// Wrap a DEK under a RecoveryKey.
pub fn wrap_dek_recovery(
    rk: &RecoveryKey,
    dek: &DataEncryptionKey,
    aad: &[u8],
) -> VaultResult<([u8; NONCE_SIZE], Vec<u8>)> {
    let nonce = generate_nonce();
    let cipher =
        XChaCha20Poly1305::new_from_slice(rk.as_bytes()).map_err(|_| VaultError::AeadError)?;
    let xnonce = XNonce::from_slice(&nonce);

    let ciphertext = cipher
        .encrypt(
            xnonce,
            Payload {
                msg: dek.as_bytes(),
                aad,
            },
        )
        .map_err(|_| VaultError::AeadError)?;

    Ok((nonce, ciphertext))
}

/// Unwrap a DEK using a RecoveryKey.
pub fn unwrap_dek_recovery(
    rk: &RecoveryKey,
    nonce: &[u8; NONCE_SIZE],
    wrapped_dek: &[u8],
    aad: &[u8],
) -> VaultResult<DataEncryptionKey> {
    if wrapped_dek.len() != WRAPPED_DEK_SIZE {
        return Err(VaultError::Corrupted(format!(
            "Recovery wrapped DEK length is {} bytes, expected {}",
            wrapped_dek.len(),
            WRAPPED_DEK_SIZE
        )));
    }

    let cipher =
        XChaCha20Poly1305::new_from_slice(rk.as_bytes()).map_err(|_| VaultError::AeadError)?;
    let xnonce = XNonce::from_slice(nonce);

    let plaintext = cipher
        .decrypt(
            xnonce,
            Payload {
                msg: wrapped_dek,
                aad,
            },
        )
        .map_err(|_| VaultError::InvalidCredentials)?;

    if plaintext.len() != 32 {
        return Err(VaultError::Corrupted(
            "Unwrapped recovery key != 32 bytes".into(),
        ));
    }

    let mut key = [0u8; 32];
    key.copy_from_slice(&plaintext);
    Ok(DataEncryptionKey::from_bytes(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap_and_unwrap_dek() {
        let dek = DataEncryptionKey::generate();
        let kek = KeyEncryptionKey::from_bytes([99u8; 32]);
        let aad = b"test:wrap:aad";

        let (nonce, wrapped) = wrap_dek(&kek, &dek, aad).unwrap();
        assert_eq!(wrapped.len(), 48);

        let unwrapped = unwrap_dek(&kek, &nonce, &wrapped, aad).unwrap();
        assert_eq!(dek.as_bytes(), unwrapped.as_bytes());

        // Tampering with ciphertext should fail
        let mut tampered = wrapped.clone();
        tampered[0] ^= 0x01;
        assert!(unwrap_dek(&kek, &nonce, &tampered, aad).is_err());

        // Tampering with AAD should fail
        assert!(unwrap_dek(&kek, &nonce, &wrapped, b"wrong:aad").is_err());
    }

    #[test]
    fn test_payload_encryption_and_decryption() {
        let dek = DataEncryptionKey::generate();
        let plaintext = b"DATABASE_URL=postgresql://localhost:5432/secrets";
        let aad = b"test:payload:aad";

        let (nonce, ciphertext) = encrypt_payload(&dek, plaintext, aad).unwrap();
        let decrypted = decrypt_payload(&dek, &nonce, &ciphertext, aad).unwrap();
        assert_eq!(plaintext.as_slice(), decrypted.as_slice());

        // Bit flip in ciphertext must fail authentication
        let mut corrupted = ciphertext.clone();
        corrupted[5] ^= 0xFF;
        assert!(decrypt_payload(&dek, &nonce, &corrupted, aad).is_err());
    }
}
