# DevVault Support & Operations

## 1. Supported Platforms & Environments

- **Windows 10 (Version 1903+) and Windows 11**: Supported on 64-bit x86 architecture (`x86_64`).
- **Filesystems**: NTFS (ReFS / FAT32 do not support standard Windows ACL protection).

---

## 2. Backup & Recovery Operations

### How to Create an Encrypted Backup
```bash
vault backup C:\Users\User\Backups\devvault-backup.bak
```

### Emergency Recovery
If you lose your master password or key file:
1. Launch DevVault and select "Emergency Recovery".
2. Enter your 256-bit recovery code (e.g., `DV1-XXXX-XXXX-XXXX-...`).
3. Set a new master password and back up the freshly generated recovery code.
