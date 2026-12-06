//! # vault-session
//!
//! Session manager owning active DEK in memory with idle timer auto-lock.

#![forbid(unsafe_code)]

pub mod session;

pub use session::*;

