# ADR-010: Windows Platform Hardening and ACL Enforcement

## Status
Accepted

## Context
Windows workstations can have multiple local accounts or background processes. Vault files and inter-process communication must be restricted to the specific authenticated user.

## Decision
1. NTFS Permissions: Set explicit Security Descriptors granting Full Control to `Current User SID` and `SYSTEM`, denying all other users (`CREATOR OWNER`, `BUILTIN\Users`).
2. Memory Locking: Apply Windows `VirtualLock` on sensitive key structures to deter swapping to `pagefile.sys`.
3. Screen Capture: Apply `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` on sensitive desktop windows.

## Consequences
- Protects vault data from unauthorized local users on multi-user machines.
- Acknowledges that administrator/SYSTEM level malware cannot be blocked by user-space controls.
