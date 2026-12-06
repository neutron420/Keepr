use std::sync::Arc;
use vault_core::format::{
    parse_vault_file, serialize_vault_file, serialize_vault_file_with_version,
    CURRENT_FORMAT_VERSION, VaultHeader, WrappingSlot,
};
use vault_core::lifecycle::Lifecycle;
use vault_core::models::Vault;
use vault_crypto::{
    combine_into_kek, derive_password_key, encrypt_payload_with_nonce, password_wrap_aad,
    payload_aad, recovery_wrap_aad, wrap_dek, wrap_dek_recovery, DataEncryptionKey, KdfParams,
    RecoverySecret,
};
use vault_platform::hello::testing::{MockBehavior, MockHelloProvider};

#[test]
fn test_vault_creation_and_successful_unlock() {
    let password = "correct-horse-battery-staple-2026!";
    let (vid, header, dek, _rec_secret, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    let (unlocked_dek, vault) = Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        password,
        None,
        &ciphertext,
    )
    .unwrap();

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
    let (unlocked_dek, _) = Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        password,
        Some(&key_file),
        &ciphertext,
    )
    .unwrap();
    assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());

    // 2. Fails if key file is missing
    assert!(Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        password,
        None,
        &ciphertext
    )
    .is_err());

    // 3. Fails if wrong key file is supplied
    let wrong_key_file = [0xAAu8; 32];
    assert!(Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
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

    let res = Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        "wrong-password",
        None,
        &ciphertext,
    );
    assert!(res.is_err());
}

#[test]
fn test_recovery_code_unlock_and_invalid_codes() {
    let password = "original-password";
    let (vid, header, dek, rec_secret, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    let valid_code = rec_secret.to_formatted_code();

    // 1. Valid recovery code unlocks
    let (unlocked_dek, _) = Lifecycle::unlock_with_recovery(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        &valid_code,
        &ciphertext,
    )
    .unwrap();
    assert_eq!(dek.as_bytes(), unlocked_dek.as_bytes());

    // 2. Transposed character / invalid checksum fails
    let mut bad_code = valid_code.clone();
    let last = bad_code.pop().unwrap();
    bad_code.push(if last == 'A' { 'B' } else { 'A' });
    assert!(Lifecycle::unlock_with_recovery(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        &bad_code,
        &ciphertext
    )
    .is_err());

    // 3. Different valid recovery code from another vault fails
    let other_secret = RecoverySecret::generate();
    let other_code = other_secret.to_formatted_code();
    assert!(Lifecycle::unlock_with_recovery(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        &other_code,
        &ciphertext
    )
    .is_err());
}

#[test]
fn test_ciphertext_tampering_triggers_aead_failure() {
    let password = "password";
    let (vid, header, _dek, _rec, mut ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // Tamper with one bit of the payload ciphertext
    let len = ciphertext.len();
    ciphertext[len / 2] ^= 0x01;

    let res = Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        password,
        None,
        &ciphertext,
    );
    assert!(res.is_err());
}

#[test]
fn test_aad_tampering_triggers_aead_failure() {
    let password = "password";
    let (vid, mut header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // Tamper with generation in the header (which is bound into payload AAD)
    header.generation = 999;

    let res = Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        password,
        None,
        &ciphertext,
    );
    assert!(res.is_err());
}

#[test]
fn test_v2_header_hash_tampering_detected_on_metadata_fields() {
    let password = "header-hash-integrity-test";
    let (vid, mut header, _dek, _rec, ciphertext) =
        Lifecycle::initialize_vault(password, None, 1000).unwrap();

    // In Format v2, tampering with metadata fields like `created_at` (without touching slots/generation)
    // must fail payload AEAD authentication because SHA256(header) is bound into AAD_payload.
    header.created_at += 1;

    let res = Lifecycle::unlock_with_password(
        &header,
        &vid,
        CURRENT_FORMAT_VERSION,
        password,
        None,
        &ciphertext,
    );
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
    let res = Lifecycle::unlock_with_password(
        &header_a,
        &vid_b,
        CURRENT_FORMAT_VERSION,
        password,
        None,
        &ciphertext_a,
    );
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

#[test]
fn test_v1_legacy_vault_upgrade_to_v2_and_windows_hello_preserves_recovery() {
    let password = "legacy-v1-password-2026";
    let vid = vault_common::VaultId::new_v4();
    let dek = DataEncryptionKey::generate();
    let rec = RecoverySecret::generate();
    let kdf_params = KdfParams::new_random();

    let pwd_key = derive_password_key(password.as_bytes(), &kdf_params).unwrap();
    let kek = combine_into_kek(&pwd_key, None, &vid).unwrap();
    let (pwd_nonce, pwd_ct) = wrap_dek(&kek, &dek, &password_wrap_aad(&vid, 1, 1)).unwrap();

    let rk = rec.derive_recovery_key().unwrap();
    let (rec_nonce, rec_ct) = wrap_dek_recovery(&rk, &dek, &recovery_wrap_aad(&vid, 1, 1)).unwrap();

    let vault = Vault::new(vid);
    let payload_bytes = vault.to_payload_bytes().unwrap();
    let p_nonce = vault_crypto::generate_nonce();
    let p_ct = encrypt_payload_with_nonce(
        &dek,
        &p_nonce,
        &payload_bytes,
        &payload_aad(&vid, 1, 1, 1),
    )
    .unwrap();

    let mut header = VaultHeader {
        schema_version: 1,
        generation: 1,
        created_at: 900,
        updated_at: 900,
        kdf_params,
        password_slot: WrappingSlot {
            algorithm: 1,
            nonce: pwd_nonce,
            ciphertext: pwd_ct,
        },
        recovery_slot: WrappingSlot {
            algorithm: 1,
            nonce: rec_nonce,
            ciphertext: rec_ct,
        },
        payload_nonce: p_nonce,
        payload_len: payload_bytes.len() as u64,
        windows_hello_slot: None,
    };

    let v1_bytes = serialize_vault_file_with_version(1, &vid, &header, &p_ct).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let backup = dir.path().join("legacy.bak");
    std::fs::write(&backup, &v1_bytes).unwrap();
    let restored = vault_storage::StorageEngine::new(dir.path().join("restored.devvault"));
    restored.restore_from_backup(&backup).unwrap();
    let (env_v1, hdr_v1, pay_v1) = restored.load().unwrap();
    assert_eq!(env_v1.format_version, 1);

    let (v1_dek, v1_vault) = Lifecycle::unlock_with_password(
        &hdr_v1,
        &env_v1.vault_id,
        env_v1.format_version,
        password,
        None,
        &pay_v1,
    )
    .unwrap();
    assert_eq!(v1_dek.as_bytes(), dek.as_bytes());

    // Upgrade to v2 + enroll Windows Hello
    let mock_wh = Arc::new(MockHelloProvider::new());
    let (_, v2_payload) = Lifecycle::enroll_windows_hello(
        &mut header,
        &vid,
        &v1_dek,
        &v1_vault,
        mock_wh.as_ref(),
        None,
        1500,
    )
    .unwrap();

    // Serializing WH slot into v1 format must be rejected
    assert!(serialize_vault_file_with_version(1, &vid, &header, &v2_payload).is_err());

    let v2_bytes = serialize_vault_file(&vid, &header, &v2_payload).unwrap();
    let (env_v2, hdr_v2, pay_v2) = parse_vault_file(&v2_bytes).unwrap();
    assert_eq!(env_v2.format_version, 2);

    // Master password, Windows Hello, and original Recovery Code all unlock v2 vault cleanly
    assert!(Lifecycle::unlock_with_password(
        &hdr_v2,
        &env_v2.vault_id,
        2,
        password,
        None,
        &pay_v2
    )
    .is_ok());
    assert!(Lifecycle::unlock_with_windows_hello(
        &hdr_v2,
        &env_v2.vault_id,
        2,
        mock_wh.as_ref(),
        None,
        &pay_v2
    )
    .is_ok());
    assert!(Lifecycle::unlock_with_recovery(
        &hdr_v2,
        &env_v2.vault_id,
        2,
        &rec.to_formatted_code(),
        &pay_v2
    )
    .is_ok());
}

#[test]
fn test_windows_hello_cross_vault_transplantation_and_fail_closed() {
    let mock_wh = MockHelloProvider::new();

    let (vid_a, mut hdr_a, dek_a, _, pay_a) =
        Lifecycle::initialize_vault("password-vault-a", None, 1000).unwrap();
    let (_, vault_a) =
        Lifecycle::unlock_with_password(&hdr_a, &vid_a, 2, "password-vault-a", None, &pay_a)
            .unwrap();
    let (_, pay_a_wh) = Lifecycle::enroll_windows_hello(
        &mut hdr_a, &vid_a, &dek_a, &vault_a, &mock_wh, None, 1001,
    )
    .unwrap();

    let (vid_b, mut hdr_b, _, _, pay_b) =
        Lifecycle::initialize_vault("password-vault-b", None, 1000).unwrap();

    // Transplant Vault A's WindowsHelloSlot into Vault B
    hdr_b.windows_hello_slot = hdr_a.windows_hello_slot.clone();
    assert!(Lifecycle::unlock_with_windows_hello(
        &hdr_b, &vid_b, 2, &mock_wh, None, &pay_b
    )
    .is_err());

    // Simulate OS key loss/reset -> must fail closed
    mock_wh.set_behavior(MockBehavior::KeyMissing);
    assert!(Lifecycle::unlock_with_windows_hello(
        &hdr_a, &vid_a, 2, &mock_wh, None, &pay_a_wh
    )
    .is_err());
    mock_wh.set_behavior(MockBehavior::Success);

    // Master password remains unaffected after Windows Hello key loss
    assert!(Lifecycle::unlock_with_password(
        &hdr_a, &vid_a, 2, "password-vault-a", None, &pay_a_wh
    )
    .is_ok());

    // Disabling Windows Hello removes slot & cleans OS key
    let (removed, no_wh_payload) =
        Lifecycle::disable_windows_hello(&mut hdr_a, &vid_a, &dek_a, &vault_a, 1005).unwrap();
    assert!(removed.is_some());
    assert!(hdr_a.windows_hello_slot.is_none());
    assert!(Lifecycle::unlock_with_windows_hello(
        &hdr_a,
        &vid_a,
        2,
        &mock_wh,
        None,
        &no_wh_payload
    )
    .is_err());
    assert!(Lifecycle::unlock_with_password(
        &hdr_a,
        &vid_a,
        2,
        "password-vault-a",
        None,
        &no_wh_payload
    )
    .is_ok());
}
