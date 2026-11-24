# ADR-006: Crash-Safe Atomic Storage and Commit Protocol

## Status
Accepted

## Context
An unhandled application crash, power failure, or disk error during vault save must never truncate or destroy the user's only copy of their secrets.

## Decision
Implement a dual-stage atomic commit protocol:
1. Write new generation data to a temporary file in the same directory (`.devvault.tmp.<nonce>`).
2. Force write buffers to physical media via `flush()` and `sync_all()`.
3. Atomically replace the target vault file using OS-level replace (`std::fs::rename` on Windows with appropriate retry/replace handling).
4. Maintain generation counters and verify replacement success before removing previous state.

## Consequences
- Guaranteed crash consistency; incomplete writes leave the original file untouched.
