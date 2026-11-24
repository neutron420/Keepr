# DevVault Contributing Guidelines

## 1. Code of Conduct & Principles

DevVault protects developers' most critical secrets. Contributions must adhere to strict security practices:
1. **No Unsafe Code**: `#![forbid(unsafe_code)]` is enforced in all core crates. Unsafe code is allowed only in `vault-platform` where Windows FFI calls (`VirtualLock`, `CreateProcessW`) are strictly required, isolated, and documented.
2. **Never Weaken Cryptography**: No algorithmic downgrades, no hardcoded salts, no static nonces, and no reduced KDF iterations.
3. **No Secret Leaks**: Never print secret buffers in error messages, format strings, or `Debug` implementations.

---

## 2. Rust Code Standards

- Rust 2021 Edition.
- All errors must use explicit typed error enums (`thiserror`).
- Sensitive structures must implement `zeroize::Zeroize` and `zeroize::ZeroizeOnDrop`.
- Format before commit: `cargo fmt --all`.
- Pass all lints: `cargo clippy --workspace --all-targets -- -D warnings`.
- Every pull request must include unit and integration tests covering positive and adversarial failure modes.
