# DevVault Incident Response Plan

## 1. Severity Classifications
- **Critical (P0)**: Cryptographic compromise, remote code execution, plaintext secret exfiltration without local user privileges.
- **High (P1)**: Local privilege escalation, IPC authorization bypass, crash-induced data destruction.
- **Medium (P2)**: Denial of service, memory lingering after lock, clipboard clearing failures.

## 2. Response Workflow
1. **Triage**: Confirm vulnerability reproduction within 24 hours.
2. **Mitigation**: Develop regression unit tests and fix in private branch.
3. **Review**: Security peer review of fix.
4. **Release**: Publish signed release advisory and update crates.
