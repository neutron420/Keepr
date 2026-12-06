use std::fs;
use tempfile::tempdir;
use vault_core::lifecycle::Lifecycle;
use vault_storage::StorageEngine;

#[test]
fn test_atomic_storage_and_corrupted_magic() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("vault.devvault");
    let engine = StorageEngine::new(&vault_path);

    let (vid, header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault("test-pass", None, 1000).unwrap();

    // 1. Commit initial vault
    engine.commit_atomic(&vid, &header, &ciphertext).unwrap();
    assert!(engine.exists());

    let (env, loaded_header, loaded_payload) = engine.load().unwrap();
    assert_eq!(env.vault_id, vid);
    assert_eq!(loaded_header.generation, 1);
    assert_eq!(loaded_payload, ciphertext);

    // 2. Corrupt magic identifier
    let mut data = fs::read(&vault_path).unwrap();
    data[0] = b'Z';
    data[1] = b'A';
    fs::write(&vault_path, &data).unwrap();

    let load_res = engine.load();
    assert!(load_res.is_err());
}

#[test]
fn test_truncated_file_handling() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("truncated.devvault");
    let engine = StorageEngine::new(&vault_path);

    let (vid, header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault("test-pass", None, 1000).unwrap();
    engine.commit_atomic(&vid, &header, &ciphertext).unwrap();

    let full_data = fs::read(&vault_path).unwrap();

    // Truncate to 16 bytes (smaller than envelope header)
    fs::write(&vault_path, &full_data[..16]).unwrap();
    assert!(engine.load().is_err());

    // Truncate in middle of header
    fs::write(&vault_path, &full_data[..45]).unwrap();
    assert!(engine.load().is_err());
}

#[test]
fn test_backup_and_recovery_flow() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("primary.devvault");
    let backup_path = dir.path().join("backups").join("vault.bak");
    let engine = StorageEngine::new(&vault_path);

    let (vid, mut header, dek, recovery, _) =
        Lifecycle::initialize_vault("backup-pass", None, 1000).unwrap();
    let mut vault = vault_core::models::Vault::new(vid);
    let mut project = vault_core::models::Project::new("review", None, 1000).unwrap();
    project.set_variable("development", "MARKER", "disposable-check".into(), true, None, 1000).unwrap();
    vault.add_project(project).unwrap();
    let ciphertext = Lifecycle::seal_payload_v2(&mut header, &vid, &dek, &vault, 1001).unwrap();
    engine.commit_atomic(&vid, &header, &ciphertext).unwrap();

    // Create backup
    engine.create_backup(&backup_path).unwrap();
    assert!(backup_path.exists());

    // Destroy primary file
    fs::remove_file(&vault_path).unwrap();
    assert!(!engine.exists());

    // Restore from backup
    engine.restore_from_backup(&backup_path).unwrap();
    assert!(engine.exists());

    // Validate restored vault
    let (env, loaded_header, loaded_payload) = engine.load().unwrap();
    assert_eq!(env.vault_id, vid);
    assert_eq!(loaded_header.generation, header.generation);
    let (_, recovered) = Lifecycle::unlock_with_recovery(
        &loaded_header, &vid, env.format_version, &recovery.to_formatted_code(), &loaded_payload
    ).unwrap();
    let vars = recovered.get_project_by_name("review").unwrap()
        .get_environment_variables("development").unwrap();
    assert_eq!(vars[0].value.expose_secret(), "disposable-check");
    assert_eq!(loaded_payload, ciphertext);
}

#[test]
fn test_stale_temp_file_cleanup() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("main.devvault");
    let engine = StorageEngine::new(&vault_path);

    let (vid, header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault("cleanup-pass", None, 1000).unwrap();
    engine.commit_atomic(&vid, &header, &ciphertext).unwrap();

    // Create simulated stale temp files from crashed processes
    let stale1 = dir.path().join("main.devvault.tmp.1234abcd");
    let stale2 = dir.path().join("main.devvault.tmp.5678ef01");
    fs::write(&stale1, b"partial data").unwrap();
    fs::write(&stale2, b"corrupted data").unwrap();

    assert!(stale1.exists());
    assert!(stale2.exists());

    engine.cleanup_stale_temp_files().unwrap();

    assert!(!stale1.exists());
    assert!(!stale2.exists());
    assert!(engine.exists()); // Primary vault unaffected
}
