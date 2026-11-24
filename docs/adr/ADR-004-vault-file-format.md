# ADR-004: Binary Envelope and Authenticated File Format

## Status
Accepted

## Context
The vault file format must be tamper-proof, versioned, corruption-resistant, and parseable with strictly bounded resource consumption.

## Decision
DevVault uses a binary format comprising:
1. Fixed 32-byte envelope header (`DEVV` magic, format version, header length, vault UUID).
2. Deterministic CBOR metadata header containing KDF parameters, wrapping records, and payload metadata.
3. XChaCha20-Poly1305 encrypted payload where AAD binds the entire serialized CBOR header.

## Consequences
- Any alteration of metadata (salt, iterations, generation) invalidates payload authentication.
- Strict size bounds (header $\le 64 \text{ KiB}$) prevent memory-exhaustion DoS attacks.
