//! # vault-platform
//!
//! Windows platform security: Restrictive NTFS ACLs, VirtualLock memory locking.

pub mod windows;

pub use windows::*;
