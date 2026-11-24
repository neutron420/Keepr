# ADR-013: Release Verification and Update Security

## Status
Accepted

## Context
Software updates are a high-value target for supply-chain attacks. Automatic update channels must prevent malicious payload injection.

## Decision
1. Binaries are signed with Windows Authenticode EV certificates.
2. Update metadata files include SHA-256 binary digests and Ed25519 cryptographic signatures.
3. The desktop updater verifies hashes and signatures before executing any installer package.

## Consequences
- Mitigates man-in-the-middle attacks and compromised CDN scenarios.
