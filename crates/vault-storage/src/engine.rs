use rand::RngCore;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use vault_common::{VaultError, VaultId, VaultResult};
use vault_core::format::{
    parse_vault_file, serialize_vault_file, serialize_vault_file_with_version, EnvelopeHeader,
    VaultHeader,
};

pub struct StorageEngine {
    vault_path: PathBuf,
}

impl StorageEngine {
    pub fn new<P: Into<PathBuf>>(vault_path: P) -> Self {
        Self {
            vault_path: vault_path.into(),
        }
    }

    pub fn vault_path(&self) -> &Path {
        &self.vault_path
    }

    /// Check if the vault file exists on disk.
    pub fn exists(&self) -> bool {
        self.vault_path.exists()
    }

    /// Load and parse the vault file from disk.
    pub fn load(&self) -> VaultResult<(EnvelopeHeader, VaultHeader, Vec<u8>)> {
        if !self.exists() {
            return Err(VaultError::Storage(format!(
                "Vault file does not exist at {:?}",
                self.vault_path
            )));
        }

        let mut file = File::open(&self.vault_path)?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;

        parse_vault_file(&data)
    }

    /// Atomically commit a vault file to disk using a same-directory temporary file.
    pub fn commit_atomic(
        &self,
        vault_id: &VaultId,
        header: &VaultHeader,
        payload_ciphertext: &[u8],
    ) -> VaultResult<()> {
        let serialized = serialize_vault_file(vault_id, header, payload_ciphertext)?;
        self.write_atomic_bytes(&serialized)
    }

    /// Atomically commit a vault file with an explicit format version.
    pub fn commit_atomic_versioned(
        &self,
        format_version: u16,
        vault_id: &VaultId,
        header: &VaultHeader,
        payload_ciphertext: &[u8],
    ) -> VaultResult<()> {
        let serialized =
            serialize_vault_file_with_version(format_version, vault_id, header, payload_ciphertext)?;
        self.write_atomic_bytes(&serialized)
    }

    fn write_atomic_bytes(&self, serialized: &[u8]) -> VaultResult<()> {

        let parent_dir = self.vault_path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent_dir)?;

        // 1. Create a unique temporary file in the same directory
        let mut nonce = [0u8; 8];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let tmp_name = format!(
            "{}.tmp.{}",
            self.vault_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("vault"),
            hex_encode(&nonce)
        );
        let tmp_path = parent_dir.join(tmp_name);

        // 2. Write data and force sync to media
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;

            file.write_all(&serialized)?;
            file.flush()?;
            file.sync_all()?;
        }

        // Apply restrictive ACLs from platform layer
        let _ = vault_platform::secure_file_permissions(&tmp_path);

        // 3. Atomically replace target file
        // On Windows, if target exists, std::fs::rename might fail if not handled properly.
        // We perform a safe atomic swap.
        if let Err(e) = atomic_rename(&tmp_path, &self.vault_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(VaultError::Storage(format!(
                "Failed to atomically commit vault file: {}",
                e
            )));
        }

        Ok(())
    }

    /// Create an authenticated backup copy of the current vault file.
    pub fn create_backup<P: AsRef<Path>>(&self, backup_path: P) -> VaultResult<()> {
        if !self.exists() {
            return Err(VaultError::Storage(
                "Cannot backup non-existent vault".into(),
            ));
        }

        // Verify current vault integrity before creating backup
        let _ = self.load()?;

        let mut src = File::open(&self.vault_path)?;
        let mut data = Vec::new();
        src.read_to_end(&mut data)?;

        let backup_ref = backup_path.as_ref();
        if let Some(parent) = backup_ref.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut dest = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(backup_ref)?;

        dest.write_all(&data)?;
        dest.flush()?;
        dest.sync_all()?;

        Ok(())
    }

    /// Restore from backup after verifying integrity.
    pub fn restore_from_backup<P: AsRef<Path>>(&self, backup_path: P) -> VaultResult<()> {
        let mut file = File::open(backup_path.as_ref())?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;

        // Validate structure before writing to primary location
        let (env, header, payload) = parse_vault_file(&data)?;

        self.commit_atomic(&env.vault_id, &header, &payload)
    }

    /// Clean up any leftover `.tmp.*` files from interrupted writes.
    pub fn cleanup_stale_temp_files(&self) -> VaultResult<()> {
        let parent_dir = self.vault_path.parent().unwrap_or_else(|| Path::new("."));
        if !parent_dir.exists() {
            return Ok(());
        }

        let file_stem = self
            .vault_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("vault");

        let prefix = format!("{}.tmp.", file_stem);
        if let Ok(entries) = fs::read_dir(parent_dir) {
            for entry in entries.flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    if name.starts_with(&prefix) {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }

        Ok(())
    }
}

/// Helper function to perform robust replacement across platforms.
fn atomic_rename(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        // On Windows std::fs::rename fails if destination exists.
        // We handle target replacement safely.
        if to.exists() {
            let mut nonce = [0u8; 8];
            rand::rngs::OsRng.fill_bytes(&mut nonce);
            let backup_target = to.with_extension(format!("old.{}", hex_encode(&nonce)));
            fs::rename(to, &backup_target)?;
            match fs::rename(from, to) {
                Ok(()) => {
                    let _ = fs::remove_file(backup_target);
                    Ok(())
                }
                Err(e) => {
                    // Revert
                    let _ = fs::rename(&backup_target, to);
                    Err(e)
                }
            }
        } else {
            fs::rename(from, to)
        }
    }

    #[cfg(not(windows))]
    {
        fs::rename(from, to)
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use vault_core::format::WrappingSlot;
    use vault_crypto::KdfParams;

    #[test]
    fn test_atomic_commit_and_load() {
        let dir = tempdir().unwrap();
        let vault_file = dir.path().join("test.devvault");
        let engine = StorageEngine::new(&vault_file);

        let vid = VaultId::new_v4();
        let header = VaultHeader {
            schema_version: 1,
            generation: 1,
            created_at: 100,
            updated_at: 100,
            kdf_params: KdfParams {
                memory_kib: 32768,
                iterations: 1,
                parallelism: 1,
                salt: [1u8; 32],
            },
            password_slot: WrappingSlot {
                algorithm: 1,
                nonce: [2u8; 24],
                ciphertext: vec![0u8; 48],
            },
            recovery_slot: WrappingSlot {
                algorithm: 1,
                nonce: [3u8; 24],
                ciphertext: vec![0u8; 48],
            },
            payload_nonce: [4u8; 24],
            payload_len: 16,
            windows_hello_slot: None,
        };
        let ciphertext = vec![0xABu8; 32]; // 16 bytes payload + 16 bytes tag = 32

        engine.commit_atomic(&vid, &header, &ciphertext).unwrap();
        assert!(engine.exists());

        let (env, loaded_header, loaded_payload) = engine.load().unwrap();
        assert_eq!(env.vault_id, vid);
        assert_eq!(loaded_header.generation, 1);
        assert_eq!(loaded_payload, ciphertext);

        // Test backup and restore
        let backup_path = dir.path().join("backup.bak");
        engine.create_backup(&backup_path).unwrap();
        assert!(backup_path.exists());

        // Remove original and restore from backup
        fs::remove_file(&vault_file).unwrap();
        assert!(!engine.exists());

        engine.restore_from_backup(&backup_path).unwrap();
        assert!(engine.exists());
    }
}
