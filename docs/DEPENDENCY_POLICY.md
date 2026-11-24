# DevVault Dependency Review & Supply-Chain Policy

## 1. Dependency Review Criteria
Every third-party crate in the Cargo workspace must satisfy:
1. Maintained by reputable cryptographic or Rust working group authors.
2. Zero open critical security advisories on RustSec (`cargo audit`).
3. Clean licensing (MIT, Apache-2.0, BSD-3-Clause).
4. Deterministic builds with pinned `Cargo.lock`.

## 2. Core Approved Crates
- `chacha20poly1305` (RustCrypto)
- `argon2` (RustCrypto)
- `hkdf` & `sha2` (RustCrypto)
- `zeroize` (RustCrypto)
- `rand_core` / `getrandom`
- `ciborium` (deterministic CBOR)
- `serde` / `serde_json`
- `thiserror`
