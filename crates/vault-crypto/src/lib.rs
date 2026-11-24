//! # vault-crypto
//!
//! Cryptographic engine: Argon2id KDF, XChaCha20-Poly1305 AEAD,
//! typed zeroizing keys, recovery codes, and domain-separated AADs.

#![forbid(unsafe_code)]

pub mod aad;
pub mod aead;
pub mod kdf;
pub mod keys;
pub mod recovery;

pub use aad::*;
pub use aead::*;
pub use kdf::*;
pub use keys::*;
pub use recovery::*;
