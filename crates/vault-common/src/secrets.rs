use serde::{de::Visitor, Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// A memory-safe string container for sensitive text (passwords, secret values).
///
/// Implements `ZeroizeOnDrop` so underlying byte buffers are securely cleared
/// when dropped.
/// `Debug` and `Display` are intentionally redacted to `[REDACTED]` to prevent
/// inadvertent leaking into logs, terminal output, or error messages.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct SecretString {
    inner: String,
}

impl SecretString {
    /// Create a new secret string from an owned String.
    pub fn new(val: String) -> Self {
        Self { inner: val }
    }

    /// Create from a string slice.
    pub fn from_slice(val: &str) -> Self {
        Self {
            inner: val.to_string(),
        }
    }

    /// Expose the plaintext string slice for strictly authorized operations.
    pub fn expose_secret(&self) -> &str {
        &self.inner
    }

    /// Returns length in bytes.
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Checks if the secret string is empty.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl From<String> for SecretString {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

impl From<&str> for SecretString {
    fn from(s: &str) -> Self {
        Self::from_slice(s)
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl Serialize for SecretString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.inner)
    }
}

struct SecretStringVisitor;

impl<'de> Visitor<'de> for SecretStringVisitor {
    type Value = SecretString;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a string representing a secret")
    }

    fn visit_str<E>(self, value: &str) -> Result<SecretString, E>
    where
        E: serde::de::Error,
    {
        Ok(SecretString::from(value))
    }

    fn visit_string<E>(self, value: String) -> Result<SecretString, E>
    where
        E: serde::de::Error,
    {
        Ok(SecretString::new(value))
    }
}

impl<'de> Deserialize<'de> for SecretString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_string(SecretStringVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secret_string_redaction_and_serde() {
        let secret = SecretString::from("super-sensitive-api-key");
        assert_eq!(format!("{:?}", secret), "[REDACTED]");
        assert_eq!(format!("{}", secret), "[REDACTED]");
        assert_eq!(secret.expose_secret(), "super-sensitive-api-key");

        let serialized = serde_json::to_string(&secret).unwrap();
        assert_eq!(serialized, "\"super-sensitive-api-key\"");

        let deserialized: SecretString = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.expose_secret(), "super-sensitive-api-key");
    }
}
