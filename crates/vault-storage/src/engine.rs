use rand::RngCore;
use std::fs::{self, File};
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

    /// Hold across a vault read, modification, and replacement. The sidecar
    /// stays in place so concurrent writers always lock the same file.
    pub fn lock_writer(&self) -> VaultResult<File> {
        if let Some(parent) = self.vault_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut name = self.vault_path.as_os_str().to_owned();
        name.push(".lock");
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        let file = options.open(Path::new(&name))?;
        file.try_lock().map_err(|e| VaultError::Storage(format!(
            "Could not lock vault for writing; retry after other Keepr operations finish ({e})"
        )))?;
        Ok(file)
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
        let serialized = serialize_vault_file_with_version(
            format_version,
            vault_id,
            header,
            payload_ciphertext,
        )?;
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

        let mut file = vault_platform::create_private_file(&tmp_path)?;
        let result = (|| {
            file.write_all(serialized)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp_path, &self.vault_path)
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(&tmp_path);
            return Err(error.into());
        }
        Ok(())
    }

    /// Copy the structurally validated vault bytes into a private backup.
    pub fn create_backup<P: AsRef<Path>>(&self, backup_path: P) -> VaultResult<()> {
        if !self.exists() {
            return Err(VaultError::Storage(
                "Cannot backup non-existent vault".into(),
            ));
        }

        let data = fs::read(&self.vault_path)?;
        parse_vault_file(&data)?;
        StorageEngine::new(backup_path.as_ref()).write_atomic_bytes(&data)
    }

    /// Remove the vault only after its private backup has been committed.
    pub fn backup_and_remove(&self, backup_path: &Path) -> VaultResult<()> {
        self.create_backup(backup_path)?;
        fs::remove_file(&self.vault_path)?;
        Ok(())
    }

    /// Restore from backup after verifying integrity.
    pub fn restore_from_backup<P: AsRef<Path>>(&self, backup_path: P) -> VaultResult<()> {
        let data = fs::read(backup_path)?;
        parse_vault_file(&data)?;
        self.write_atomic_bytes(&data)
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

        // A failed reset backup must preserve the original bytes.
        let original = fs::read(&vault_file).unwrap();
        assert!(engine
            .backup_and_remove(&backup_path.join("invalid"))
            .is_err());
        assert_eq!(fs::read(&vault_file).unwrap(), original);
        engine.backup_and_remove(&backup_path).unwrap();
        assert!(!engine.exists());

        engine.restore_from_backup(&backup_path).unwrap();
        assert!(engine.exists());
    }
}
