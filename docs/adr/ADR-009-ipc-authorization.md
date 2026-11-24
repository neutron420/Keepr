# ADR-009: Local IPC Protocol and Desktop Approval Model

## Status
Accepted

## Context
When the CLI requests secrets from the background desktop session, malicious local processes running under the same user could attempt to spoof requests or replay approvals.

## Decision
1. Transport: Windows Named Pipe with current user SID security descriptor.
2. Protocol: Framed binary protocol with unique request nonces, timestamps, and SHA-256 request digests over `(project, executable, arguments, cwd)`.
3. Approval: The desktop displays the exact command and digest. Approvals issue single-use tokens valid for 60 seconds.
4. Execution: The server validates that the requested command exactly matches the approved digest.

## Consequences
- Request tampering or replay is cryptographically impossible.
- Re-authorization is required if executable or arguments change.
