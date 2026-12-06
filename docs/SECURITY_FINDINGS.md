# Keepr Windows release review

## Scope

Internal source and local build review, 27 November 2026. The user requested review on the current Windows account only. Use disposable secrets for all checks. The packaged UI, interactive Windows Hello consent, physical power loss, and access from a second signed-in account require separate evidence.

## Findings and evidence

| Item | Disposition | Evidence or remaining work |
| --- | --- | --- |
| SEC-001, interrupted saves | Partial verification | The shared storage engine writes a private temporary file, syncs its contents and renames it. Storage tests cover normal replacement, malformed files and backup failure. Forced power loss and filesystem metadata durability still need testing. |
| SEC-002, Argon2 resource limits | Bounds implemented | Header parsing and derivation validate memory (32 MiB to 1 GiB), iterations (1 to 20), and parallelism (1 to 16). Integration tests reject out-of-bounds parameters. Valid upper bounds can still demand substantial resources. |
| SEC-003, named-pipe client impersonation | Inapplicable to the reviewed CLI | The shipping CLI opens the vault directly. The desktop exposes Tauri commands. Named-pipe client checks described in the design are not implemented runtime controls for either entry point. |
| SEC-004, key material in pageable memory | Session key protected on Windows | Session unlock allocates a dedicated page and requires VirtualLock before storing the key. Dropping the session zeroizes the key before releasing the page. Temporary cryptographic copies, crash dumps and other plaintext buffers remain outside this guarantee. |
| Child inherits Keepr authentication variables | Fixed in CLI | Command inherits the ordinary environment, removes both supported password variables, then overlays the explicitly selected project variables. |
| Desktop overwrites newer CLI changes | Fixed for cooperating builds | Normal desktop and CLI vault mutations take the same file lock. The desktop authenticates and reloads the latest model before changing it. A regression test starts with an old desktop session and verifies both writers' projects after reopening. Use matching builds on both sides. |
| Recovery from backup | Storage fix and regression coverage | Restore preserves the original encrypted bytes and format. The current-format recovery test reopens a restored backup with the recovery code and checks the saved marker. The legacy test authenticates the restored version 1 file. |
| Cross-project revealed value cache | Fixed in source | Switching project or environment remounts the secret table, discarding cached revealed values. Manual UI retest pending. |
| Clipboard retention | Verified on Windows | Sensitive copies carry the Windows history/cloud exclusion format. The live dummy-data test confirmed expiry at 30 seconds and preservation of a replacement clipboard entry. Abnormal process termination can prevent cleanup. Other programs can read the current clipboard before expiry. |
| Plaintext in shell history | Documented limitation | CLI options accepting a password and positional secret values can be recorded by the invoking shell. Prefer the hidden password prompt and desktop secret entry for sensitive values. |
| Windows Hello and recovery UI | Pending manual verification | The tests exercise the cryptographic paths and mock provider. Test enrollment, cancellation, successful unlock and recovery on the installed package. |
| Account isolation | Partial verification | Data files have protected Windows ACLs granting owner and SYSTEM access. A second interactive standard-account denial is still pending. |

## Manual acceptance record

Use a clean test vault. Record installer SHA-256, Windows build, expected and observed result for each step. Keep passwords, recovery codes and clipboard contents out of reports.

1. Install the matching package on a test profile. Create a vault, save a recognizable disposable value, record the recovery code offline and create a backup.
2. Close the app and open a private working copy of the backup. Use recovery-key login and check the exact saved value. Keep the original vault intact throughout the drill.
3. Enroll Windows Hello, lock Keepr, cancel a prompt and confirm the vault remains locked. Repeat and approve on the device. Record whether Windows recognized the installed application's package identity.
4. In a second ordinary account, try reading the test vault and backup. Record access denied and confirm the owner can still open both.
5. Reveal a value, then switch between projects and environments containing the same variable name with different values. Confirm every reveal and copy matches the current selection.
6. Compare the delivered package signature, contents and executable hash against the internal release record. Verify any advertised CLI distribution separately.

Keep the public release decision open until the manual results and outstanding limitations have been reviewed.

## Verified local build

All 38 automated workspace tests passed, plus the opt-in live Windows clipboard test. Both installers are unsigned. No valid code-signing certificate with a private key was available in the current-user or local-machine personal stores. The release CLI child received the test project variable and neither Keepr password variable. Both installers were unpacked and the embedded desktop executable matched the release executable byte for byte.

| Artifact | SHA-256 |
| --- | --- |
| Keepr_0.1.0_x64_en-US.msi | `810e2430e77fb84a4a8014a6f1a7a7064aa6c9a972c7a81baabf4f84fd2bc80a` |
| Keepr_0.1.0_x64-setup.exe | `422ae87d3bc0f3fac78e85579ce6172b7041910ba31673213c174abf8b439d84` |
| keepr-desktop.exe | `2e3873b5f61a486a0e957c351d99bf1dc1038c0957e87f74631f080d9c82ae51` |
| vault.exe | `20ce176e05b971577c4ad08f785f56af188e20d6b7358f0576489579c1c6a286` |
