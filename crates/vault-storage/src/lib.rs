//! # vault-storage
//!
//! Binary envelope format, deterministic CBOR metadata header parsing,
//! atomic commits, encrypted backups, and crash recovery.

#![forbid(unsafe_code)]

pub mod engine;

pub use engine::*;
pub use vault_core::format::*;
