//! # vault-common
//!
//! Foundational types, custom errors, identifiers, and zeroizing secret memory containers.

#![forbid(unsafe_code)]

pub mod errors;
pub mod secrets;
pub mod types;

pub use errors::{VaultError, VaultResult};
pub use secrets::SecretString;
pub use types::{ProjectId, SecretId, VaultId};
