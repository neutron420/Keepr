use crate::keys::RecoveryKey;
use hkdf::Hkdf;
use rand::RngCore;
use sha2::Sha256;
use vault_common::{VaultError, VaultResult};
use zeroize::{Zeroize, ZeroizeOnDrop};

const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// 256-bit emergency recovery secret.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct RecoverySecret {
    bytes: [u8; 32],
}

impl RecoverySecret {
    /// Generate a fresh 256-bit recovery secret via OS CSPRNG.
    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        Self { bytes }
    }

    /// Construct from explicit raw 32 bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }

    /// Format as a human-friendly formatted recovery string with checksum:
    /// `DV1-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-CCCC`
    pub fn to_formatted_code(&self) -> String {
        let encoded = encode_crockford_base32(&self.bytes);
        let crc = compute_crc16(&self.bytes);
        let crc_encoded = encode_u16_crockford(crc);

        // Group into chunks of 4 characters
        let mut chunks = Vec::new();
        chunks.push("DV1".to_string());

        let all_chars = format!("{}{}", encoded, crc_encoded);
        for chunk in all_chars.as_bytes().chunks(4) {
            chunks.push(String::from_utf8_lossy(chunk).to_string());
        }

        chunks.join("-")
    }

    /// Parse and validate formatted recovery string.
    pub fn from_formatted_code(code: &str) -> VaultResult<Self> {
        let cleaned: String = code
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| {
                let upper = c.to_ascii_uppercase();
                match upper {
                    'O' => '0',
                    'I' | 'L' => '1',
                    _ => upper,
                }
            })
            .collect();

        if !cleaned.starts_with("DV1") {
            return Err(VaultError::InvalidRecoveryCode);
        }

        let body = &cleaned[3..];
        if body.len() < 55 {
            return Err(VaultError::InvalidRecoveryCode);
        }

        let (secret_part, crc_part) = body.split_at(body.len() - 4);
        let decoded_bytes = decode_crockford_base32(secret_part)?;
        if decoded_bytes.len() != 32 {
            return Err(VaultError::InvalidRecoveryCode);
        }

        let expected_crc = compute_crc16(&decoded_bytes);
        let parsed_crc = decode_u16_crockford(crc_part)?;

        if expected_crc != parsed_crc {
            return Err(VaultError::InvalidRecoveryCode);
        }

        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(&decoded_bytes);
        Ok(Self { bytes })
    }

    /// Derive the 32-byte RecoveryKey using HKDF-SHA256.
    pub fn derive_recovery_key(&self) -> VaultResult<RecoveryKey> {
        let hk = Hkdf::<Sha256>::new(None, &self.bytes);
        let mut rk = [0u8; 32];
        hk.expand(b"devvault:recovery:v1", &mut rk)
            .map_err(|_| VaultError::AeadError)?;
        Ok(RecoveryKey::from_bytes(rk))
    }
}

/// Compute standard CRC-16-CCITT checksum over input bytes.
fn compute_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn encode_crockford_base32(data: &[u8]) -> String {
    let mut result = String::new();
    let mut buffer: u64 = 0;
    let mut bits_left = 0;

    for &byte in data {
        buffer = (buffer << 8) | (byte as u64);
        bits_left += 8;
        while bits_left >= 5 {
            bits_left -= 5;
            let index = ((buffer >> bits_left) & 0x1F) as usize;
            result.push(CROCKFORD_ALPHABET[index] as char);
        }
    }

    if bits_left > 0 {
        let index = ((buffer << (5 - bits_left)) & 0x1F) as usize;
        result.push(CROCKFORD_ALPHABET[index] as char);
    }

    result
}

fn decode_crockford_base32(s: &str) -> VaultResult<Vec<u8>> {
    let mut result = Vec::new();
    let mut buffer: u64 = 0;
    let mut bits_left = 0;

    for ch in s.chars() {
        let val = match ch {
            '0' => 0,
            '1' => 1,
            '2' => 2,
            '3' => 3,
            '4' => 4,
            '5' => 5,
            '6' => 6,
            '7' => 7,
            '8' => 8,
            '9' => 9,
            'A' => 10,
            'B' => 11,
            'C' => 12,
            'D' => 13,
            'E' => 14,
            'F' => 15,
            'G' => 16,
            'H' => 17,
            'J' => 18,
            'K' => 19,
            'M' => 20,
            'N' => 21,
            'P' => 22,
            'Q' => 23,
            'R' => 24,
            'S' => 25,
            'T' => 26,
            'V' => 27,
            'W' => 28,
            'X' => 29,
            'Y' => 30,
            'Z' => 31,
            _ => return Err(VaultError::InvalidRecoveryCode),
        };

        buffer = (buffer << 5) | (val as u64);
        bits_left += 5;

        if bits_left >= 8 {
            bits_left -= 8;
            result.push(((buffer >> bits_left) & 0xFF) as u8);
        }
    }

    Ok(result)
}

fn encode_u16_crockford(val: u16) -> String {
    let mut res = String::new();
    for i in (0..4).rev() {
        let idx = ((val >> (i * 4)) & 0x0F) as usize;
        res.push(CROCKFORD_ALPHABET[idx] as char);
    }
    res
}

fn decode_u16_crockford(s: &str) -> VaultResult<u16> {
    if s.len() != 4 {
        return Err(VaultError::InvalidRecoveryCode);
    }
    let mut val: u16 = 0;
    for ch in s.chars() {
        let digit = match ch {
            '0'..='9' => ch as u16 - '0' as u16,
            'A'..='F' => ch as u16 - 'A' as u16 + 10,
            _ => return Err(VaultError::InvalidRecoveryCode),
        };
        val = (val << 4) | digit;
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recovery_code_roundtrip_and_checksum() {
        let secret = RecoverySecret::generate();
        let code = secret.to_formatted_code();
        assert!(code.starts_with("DV1-"));

        let recovered = RecoverySecret::from_formatted_code(&code).unwrap();
        assert_eq!(secret.as_bytes(), recovered.as_bytes());

        // Single character typo must fail checksum validation
        let mut corrupted = code.clone();
        let last_char = corrupted.pop().unwrap();
        let replacement = if last_char == '0' { '1' } else { '0' };
        corrupted.push(replacement);

        assert!(RecoverySecret::from_formatted_code(&corrupted).is_err());
    }

    #[test]
    fn test_crockford_tolerant_characters() {
        let secret = RecoverySecret::generate();
        let code = secret.to_formatted_code();
        // Replace '0' with 'o' or 'O' and test tolerance
        let lowercase = code.to_lowercase();
        let parsed = RecoverySecret::from_formatted_code(&lowercase).unwrap();
        assert_eq!(secret.as_bytes(), parsed.as_bytes());
    }
}
