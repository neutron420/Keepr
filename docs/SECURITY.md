# DevVault Security Policy

## 1. Security Philosophy

DevVault is designed with defense-in-depth principles. Every security boundary is treated as significant:
- Storage confidentiality and authenticity must hold even if the raw storage device is stolen.
- IPC commands must be authenticated even though the client process runs under the same user.
- The desktop presentation layer is untrusted and separated from key custody.
- Secrets are never placed in shell command lines, URL query parameters, or terminal logs.

---

## 2. Reporting a Vulnerability

We welcome security audits and responsible vulnerability disclosures from researchers.

- **Primary Contact**: `security@devvault.local` (Placeholder: please update with production security contact).
- **PGP Key**: Fingerprint `DEVV-0000-SECR-KEYS-AUDT-VLT1` (Deploy production key before general distribution).
- **Response Timeline**:
  - **Initial Acknowledgement**: Within 24 hours.
  - **Severity Assessment & Triage**: Within 72 hours.
  - **Status Updates**: Every 3 days until resolved.
  - **Patch Release & Public Disclosure**: Coordinated disclosure within 30-90 days depending on severity.

---

## 3. Scope of Security Guarantees

### In-Scope
- Cryptographic vulnerabilities in key derivation, wrapping, or payload encryption.
- Authenticated Associated Data (AAD) bypasses or ciphertext substitution attacks.
- File format parsing overflows, memory safety flaws, or denial-of-service vulnerabilities.
- IPC named-pipe impersonation, request tampering, or approval bypasses.
- Plaintext leakage in logs, command line arguments, or error messages.
- Atomic commit race conditions, storage corruption, or crash-safety failures.

### Out-of-Scope
- Compromise of the host machine by malware running with administrative / SYSTEM privileges.
- Physical memory extraction via hardware debugging probes or cold-boot attacks.
- Shoulder-surfing or physical observation of screens.
- Loss of data due to user losing both master password and emergency recovery code.
- Restoring older valid vault files on offline machines (documented rollback limitation).

---

## 4. Supported Versions

| Version | Status | Security Support |
| :--- | :--- | :--- |
| `0.1.x` (Current Development) | Active Development | Best-effort security patches |
| `< 0.1.0` | Deprecated | None |

---

## 5. Vulnerability Disclosure & Bug Bounty

Security researchers who discover verified vulnerabilities in DevVault following responsible disclosure practices will be recognized in our Hall of Fame and credited in release notes.
