# ADR-014: Cross-Platform Abstraction Strategy

## Status
Accepted

## Context
While Windows 10/11 is the primary initial target, DevVault's design must accommodate Linux and macOS without architectural rewrites.

## Decision
Isolate all OS-specific functionality inside `vault-platform`:
- Windows: Named pipes, NTFS ACLs, `VirtualLock`.
- Linux: Unix domain sockets, `0600` POSIX permissions, `mlock`.
- macOS: Unix domain sockets, POSIX permissions, `mlock`, Keychain integration.

## Consequences
- `vault-core`, `vault-crypto`, and `vault-storage` remain 100% platform-agnostic and portable.
