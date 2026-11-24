# ADR-012: Offline License Verification Architecture

## Status
Accepted

## Context
DevVault Pro licenses must be verified without requiring an online server connection, account creation, or phone-home telemetry.

## Decision
1. License format: Canonical JSON payload with an Ed25519 digital signature.
2. Verification: Desktop app validates the signature using an embedded Ed25519 public key.
3. Isolation: Licensing logic is completely decoupled from vault encryption and recovery. Free tier uses the identical cryptographic core and algorithms.

## Consequences
- Operates 100% offline.
- No personal user information is collected.
