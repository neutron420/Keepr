# DevVault Known Limitations

1. **Same-User Malware Limitation**: On Windows, processes running under the same user account have equal privilege to inspect each other's memory or inject threads (e.g. via `OpenProcess` with `PROCESS_ALL_ACCESS`) unless prevented by administrative sandboxing. DevVault is not an anti-malware engine.
2. **Rollback Attacks on Offline Vaults**: Because DevVault is fully offline with no central consensus server, an attacker who steals an older valid vault file and knows the password can unlock that older generation. Generation counters detect rollback when comparing known state, but cannot hardware-enforce rollback prevention across air-gapped disks.
3. **Webview Memory Cleanup**: Plaintext secrets temporarily revealed in the React UI enter V8 string memory until garbage collection reclaims them.
