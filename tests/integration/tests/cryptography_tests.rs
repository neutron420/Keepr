use vault_core::lifecycle::Lifecycle;
use vault_crypto::{derive_password_key, KdfParams, RecoverySecret};

#[test]
fn test_vault_creation_and_successful_unlock() {
    let password = "correct-horse-battery-staple-2026!";
    let (vid, header, dek, _rec_secret, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    let (unlocked_dek, vault) =
        Lifecycle::unlock_with_password(&header, &vid, password, None, &ciphertext).unwrap();

    assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());
    assert_eq!(vault.id, vid);
}

#[test]
fn test_unlock_with_independent_key_file() {
    let password = "master-password-123";
    let key_file = [0x55u8; 32];

    let (vid, header, dek, _rec, ciphertext) =
        Lifecycle::initialize_vault(password, Some(&key_file), 1000).unwrap();

    // 1. Success with correct password and correct key file
    let (unlocked_dek, _) =
        Lifecycle::unlock_with_password(&header, &vid, password, Some(&key_file), &ciphertext)
            .unwrap();
    assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());

    // 2. Fails if key file is missing
    assert!(Lifecycle::unlock_with_password(&header, &vid, password, None, &ciphertext).is_err());

    // 3. Fails if wrong key file is supplied
    let wrong_key_file = [0xAAu8; 32];
    assert!(Lifecycle::unlock_with_password(
        &header,
        &vid,
        password,
        Some(&wrong_key_file),
        &ciphertext
    )
    .is_err());
}

#[test]
fn test_wrong_password_fails() {
    let password = "correct-password";
    let (vid, header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    let res = Lifecycle::unlock_with_password(&header, &vid, "wrong-password", None, &ciphertext);
    assert!(res.is_err());
}

#[test]
fn test_recovery_code_unlock_and_invalid_codes() {
    let password = "original-password";
    let (vid, header, dek, rec_secret, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    let valid_code = rec_secret.to_formatted_code();

    // 1. Valid recovery code unlocks
    let (unlocked_dek, _) =
        Lifecycle::unlock_with_recovery(&header, &vid, &valid_code, &ciphertext).unwrap();
    assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());

    // 2. Transposed character / invalid checksum fails
    let mut bad_code = valid_code.clone();
    let last = bad_code.pop().unwrap();
    bad_code.push(if last == 'A' { 'B' } else { 'A' });
    assert!(Lifecycle::unlock_with_recovery(&header, &vid, &bad_code, &ciphertext).is_err());

    // 3. Different valid recovery code from another vault fails
    let other_secret = RecoverySecret::generate();
    let other_code = other_secret.to_formatted_code();
    assert!(Lifecycle::unlock_with_recovery(&header, &vid, &other_code, &ciphertext).is_err());
}

#[test]
fn test_ciphertext_tampering_triggers_aead_failure() {
    let password = "password";
    let (vid, header, _dek, _rec, mut ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // Tamper with one bit of the payload ciphertext
    let len = ciphertext.len();
    ciphertext[len / 2] ^= 0x01;

    let res = Lifecycle::unlock_with_password(&header, &vid, password, None, &ciphertext);
    assert!(res.is_err());
}

#[test]
fn test_aad_tampering_triggers_aead_failure() {
    let password = "password";
    let (vid, mut header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // Tamper with generation in the header (which is bound into payload AAD)
    header.generation = 999;

    let res = Lifecycle::unlock_with_password(&header, &vid, password, None, &ciphertext);
    assert!(res.is_err());
}

#[test]
fn test_cross_vault_ciphertext_substitution_attack() {
    let password = "common-password";

    // Vault A
    let (_vid_a, header_a, _dek_a, _rec_a, ciphertext_a) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // Vault B
    let (vid_b, _header_b, _dek_b, _rec_b, _ciphertext_b) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // Attempting to unlock Vault A's ciphertext using Vault B's ID must fail
    // because VaultID is cryptographically bound into both KEK derivation and payload AAD
    let res = Lifecycle::unlock_with_password(&header_a, &vid_b, password, None, &ciphertext_a);
    assert!(res.is_err());
}

#[test]
fn test_unbounded_kdf_parameters_rejected() {
    let mut params = KdfParams::new_random();
    params.memory_kib = 2 * 1024 * 1024; // 2 GiB (exceeds 1 GiB limit)

    assert!(params.validate().is_err());
    assert!(derive_password_key(b"pwd", &params).is_err());

    params.memory_kib = 16 * 1024; // 16 MiB (below 32 MiB minimum)
    assert!(params.validate().is_err());

    params.memory_kib = 64 * 1024;
    params.iterations = 50; // exceeds 20 iterations max
    assert!(params.validate().is_err());
}
