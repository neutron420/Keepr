# DevVault Release & Supply-Chain Security

## 1. Reproducible Builds & Provenance

DevVault release builds are compiled via automated GitHub Actions on pinned runners:
- Cargo dependencies are locked via committed `Cargo.lock`.
- Compiler versions are pinned to stable Rust releases.
- Release binaries generate SHA-256 checksum manifests signed by the release maintainer key.

---

## 2. Windows Authenticode Signing

Release installers (`.msi`, `.exe`) must be digitally signed with a valid EV Code Signing Certificate using Microsoft `signtool.exe`:
- Timestamping server: RFC 3161 compliant.
- Minimum hashing algorithm: SHA-256.

---

## 3. Secure Update Architecture

When automatic or manual update checking is enabled:
- Update manifests are fetched over HTTPS.
- Manifests contain the release binary SHA-256 checksum and an Ed25519 digital signature.
- The desktop app validates the signature using an embedded public key before initiating installation.
