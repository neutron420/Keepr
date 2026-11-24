//! # vault-core
//!
//! Domain data models (Vault, Project, EnvironmentVariable), .env parser,
//! vault format definitions, and high-level vault lifecycle operations.

#![forbid(unsafe_code)]

pub mod env_parser;
pub mod format;
pub mod lifecycle;
pub mod models;

pub use env_parser::*;
pub use format::*;
pub use lifecycle::*;
pub use models::*;
