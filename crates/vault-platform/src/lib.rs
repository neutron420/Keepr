//! # vault-platform
//!
//! Windows platform security: Restrictive NTFS ACLs, VirtualLock memory locking,
//! Windows Hello hardware credential integration, capture protection, and OS session lock monitoring.

pub mod hello;
pub mod session_key;
pub mod windows;

pub use hello::*;
pub use windows::*;
