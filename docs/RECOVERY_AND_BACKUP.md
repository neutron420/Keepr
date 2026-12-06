# DevVault Recovery and Backup Strategy

## 1. Emergency Recovery Architecture
- 256-bit entropy recovery secret generated from OS CSPRNG.
- Encoded in Crockford's Base32 format with a 4-character CRC-16 checksum (`DV1-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-CCCC`).
- Recovery key unwraps the same DEK, restoring full access without requiring the forgotten password.

## 2. Restore a working copy on Windows

A Keepr backup contains the original encrypted vault bytes, including the key slots active when the backup was made. Use the recovery code belonging to that backup. Keep it separately.

For a recovery drill, close Keepr and choose a **new** file path. From PowerShell in the release directory, create a private working copy and open that copy in the desktop app. Substitute your backup and working paths below.

```powershell
$sourceBackup = 'C:\KeeprTest\original.bak'
$workingVault = 'C:\KeeprTest\recovery-check.devvault'
if (Test-Path -LiteralPath $workingVault) { throw 'Choose a new working file' }
.\vault.exe --vault-file $sourceBackup backup $workingVault
if ($LASTEXITCODE -ne 0) { throw 'Copy failed' }
$env:KEEPR_PATH = $workingVault
try {
    Start-Process -FilePath .\keepr-desktop.exe -Wait
} finally {
    Remove-Item Env:KEEPR_PATH
}
```

In the desktop app, select recovery-key login, enter the saved code, open the test project, and verify the exact value. Copying the backup validates its structure. Unlocking authenticates its encrypted contents.
