# ADR-015: Windows Hello Hardware-Backed Vault Unlock

## Status
Accepted

## Context
Users want optional biometric or Windows Hello PIN convenience for unlocking Keepr locally on Windows without entering their Master Password on every wake/unlock, while preserving offline, zero-cloud, cryptographically defensible security guarantees.

Using `UserConsentVerifier` (`RequestVerificationAsync`) paired with raw DPAPI (`CryptProtectData`) was explicitly evaluated and rejected because DPAPI decryption is decoupled from the UI prompt: any same-user process can call `CryptUnprotectData` silently without prompting the user (the "Bitwarden Heist" / CVE-2023-27706 pattern).

## Decision
1. **Hardware-Bound Signing API (`KeyCredentialManager`)**:
   Use `Windows::Security::Credentials::KeyCredentialManager` (backed by **Microsoft Passport Key Storage Provider** inside TPM 2.0 / VSM) to generate a non-exportable RSA-2048 signing key (`keepr-wh-<vault_id>-<slot_id>`). Calling `RequestSignAsync` gates cryptographic key usage directly behind fresh OS Windows Hello authentication (`Face`, `Fingerprint`, or `PIN`).
2. **Deterministic Challenge KEK Derivation**:
   - Store random `slot_id`, `challenge_nonce`, `hkdf_salt`, `pubkey_sha256`, `public_key_spki`, and XChaCha20-Poly1305 wrapped DEK inside optional `VaultHeader.windows_hello_slot`.
   - Challenge: `SHA-256("devvault:wh:challenge:v1" || vault_id || slot_id || challenge_nonce)`.
   - Verify returned RSASSA-PKCS1-v1_5 SHA-256 signature via Windows CNG (`CryptImportPublicKeyInfoEx2` + `BCryptVerifySignature`) against `public_key_spki`, derive 256-bit `KEK_wh = HKDF-SHA256(ikm=sig, salt=hkdf_salt, info="devvault:wh:kek:v1" || vault_id || slot_id)`, and unwrap DEK using domain-separated AAD (`devvault:aad:wrap:wh:v1`).
3. **Package Identity Isolation**:
   Ship an MSIX Sparse Package manifest (`apps/desktop/src-tauri/windows/AppxManifest.xml`) so Keepr executes with Package Family Name (PFN) isolation (`KeyCredential` keys cannot be opened by unrelated unpackaged same-user processes).
4. **Vault Format v2 Header Integrity**:
   Bump `CURRENT_FORMAT_VERSION` to `2` (`1..=2` readable) and bind `SHA-256(Raw CBOR Header Bytes)` into `devvault:aad:payload:v2`. Legacy `v1` vaults cannot carry `windows_hello_slot` and upgrade cleanly to `v2` on write while preserving existing Master Password and Recovery slots.
5. **Fail-Closed Fallback & OS Session Hardening**:
   Windows Hello is strictly opt-in, requires active unlocked session + Master Password re-verification to enroll, never replaces Master Password / Recovery Key slots, clears on `rotate_dek`, and pairs with `WDA_EXCLUDEFROMCAPTURE`, `WTS_SESSION_LOCK`, `PBT_APMSUSPEND`, and a proactive 5s backend idle watchdog.

## Consequences
- **Strong offline confidentiality**: Vault `.devvault` copies stolen offline or moved to another device cannot unwrap `windows_hello_slot`; user falls back cleanly to Master Password or Recovery Code.
- **No silent same-user DPAPI extraction**: Unsealing requires executing Passport KSP signing via native Windows Hello UI.
- **Residual boundaries acknowledged**: Windows PIN is accepted as Windows Hello fallback; same-user malware active while unlocked can still inspect process memory or inject UI hooks; unpackaged execution without Sparse Package/MSIX loses PFN credential isolation (and may fail `RequestCreateAsync` with `0x80073D54`).
