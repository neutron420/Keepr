use vault_common::{VaultError, VaultResult};
use zeroize::Zeroizing;

/// Availability state of native Windows Hello hardware key protection on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelloAvailability {
    Available { provider_name: String },
    Unavailable { reason: String },
    Unsupported,
}

/// Output produced by enrolling a hardware-backed Windows Hello signing key.
#[derive(Clone)]
pub struct HelloEnrollmentResult {
    pub public_key_spki: Vec<u8>,
    pub challenge_signature: Zeroizing<Vec<u8>>,
}

/// Platform abstraction for OS-native hardware-gated user verification + cryptographic signing.
///
/// Implementations must ensure that private key material never leaves the OS/TPM security boundary
/// and that every signing operation enforces fresh interactive user verification.
pub trait PlatformHelloProvider: Send + Sync {
    fn check_availability(&self) -> HelloAvailability;

    fn enroll_key(
        &self,
        credential_name: &str,
        challenge: &[u8],
        parent_hwnd: Option<isize>,
    ) -> VaultResult<HelloEnrollmentResult>;

    fn sign_challenge(
        &self,
        credential_name: &str,
        challenge: &[u8],
        parent_hwnd: Option<isize>,
    ) -> VaultResult<Zeroizing<Vec<u8>>>;

    fn delete_key(&self, credential_name: &str) -> VaultResult<()>;

    fn verify_rsa_pkcs1_sha256(
        &self,
        public_key_spki: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> VaultResult<bool>;
}

/// Native Windows implementation backed by WinRT `KeyCredentialManager` (Microsoft Passport KSP)
/// and CNG (`BCryptVerifySignature`) verification.
pub struct WindowsHelloProvider;

#[cfg(windows)]
mod win_impl {
    use super::*;
    use crate::windows::bring_window_to_foreground;
    use sha2::{Digest, Sha256};
    use windows::core::{HRESULT, HSTRING, PCWSTR};
    use windows::Security::Credentials::{
        KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
    };
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Win32::Foundation::{LocalFree, HLOCAL, RPC_E_CHANGED_MODE};
    use windows::Win32::Security::Cryptography::{
        BCryptDestroyKey, BCryptVerifySignature, CryptDecodeObjectEx, CryptImportPublicKeyInfoEx2,
        BCRYPT_KEY_HANDLE, BCRYPT_PAD_PKCS1, BCRYPT_PKCS1_PADDING_INFO, BCRYPT_SHA256_ALGORITHM,
        CERT_PUBLIC_KEY_INFO, CRYPT_DECODE_ALLOC_FLAG, CRYPT_IMPORT_PUBLIC_KEY_FLAGS,
        PKCS_7_ASN_ENCODING, X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    const ERROR_NO_PACKAGE_IDENTITY_HRESULT: i32 = 0x80073D54_u32 as i32;

    struct ComMtaGuard {
        should_uninit: bool,
    }

    impl ComMtaGuard {
        fn enter() -> VaultResult<Self> {
            let hr: HRESULT = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr.is_ok() {
                Ok(Self {
                    should_uninit: true,
                })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self {
                    should_uninit: false,
                })
            } else {
                Err(VaultError::Platform(format!(
                    "COM MTA initialization failed (HRESULT 0x{:08X})",
                    hr.0 as u32
                )))
            }
        }
    }

    impl Drop for ComMtaGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    struct LocalAllocGuard(*mut core::ffi::c_void);
    impl Drop for LocalAllocGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = LocalFree(Some(HLOCAL(self.0)));
                }
            }
        }
    }

    struct BCryptKeyGuard(BCRYPT_KEY_HANDLE);
    impl Drop for BCryptKeyGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = BCryptDestroyKey(self.0);
                }
            }
        }
    }

    /// Execute blocking WinRT `.join()` calls safely off the UI thread inside a dedicated MTA thread.
    fn run_on_mta<F, R>(op: F) -> VaultResult<R>
    where
        F: FnOnce() -> VaultResult<R> + Send + 'static,
        R: Send + 'static,
    {
        let handle = std::thread::Builder::new()
            .name("keepr-winhello-mta".into())
            .spawn(move || -> VaultResult<R> {
                let _com = ComMtaGuard::enter()?;
                op()
            })
            .map_err(|e| VaultError::Platform(format!("Failed to spawn WinRT thread: {}", e)))?;

        handle.join().map_err(|_| {
            VaultError::Platform("Windows Hello worker thread panicked unexpectedly".into())
        })?
    }

    fn map_winrt_error(context: &str, err: windows::core::Error) -> VaultError {
        if err.code().0 == ERROR_NO_PACKAGE_IDENTITY_HRESULT {
            return VaultError::Unsupported(
                "Windows Hello key creation requires a Windows Package Identity (MSIX or Sparse Package). Register the manifest via scripts/register-dev-identity.ps1 or unlock using your Master Password."
                    .into(),
            );
        }
        VaultError::Platform(format!(
            "{} failed (HRESULT 0x{:08X}): {}",
            context,
            err.code().0 as u32,
            err.message()
        ))
    }

    fn map_credential_status(action: &str, status: KeyCredentialStatus) -> VaultError {
        match status {
            KeyCredentialStatus::UserCanceled => {
                VaultError::Unauthorized("Windows Hello prompt was canceled by the user".into())
            }
            KeyCredentialStatus::UserPrefersPassword => {
                VaultError::Unauthorized("User opted to unlock with Master Password instead".into())
            }
            KeyCredentialStatus::NotFound => VaultError::Platform(
                "Windows Hello credential not found on this device (Windows Hello may have been reset or this vault was created on another machine)"
                    .into(),
            ),
            KeyCredentialStatus::SecurityDeviceLocked => VaultError::Unauthorized(
                "Windows Hello security device (TPM) is temporarily locked due to too many failed attempts"
                    .into(),
            ),
            KeyCredentialStatus::CredentialAlreadyExists => VaultError::Platform(
                "A Windows Hello key credential with this identifier already exists".into(),
            ),
            _ => VaultError::Platform(format!(
                "Windows Hello {} failed with status {:?}",
                action, status
            )),
        }
    }

    fn ibuffer_to_vec(
        buf: &windows::Storage::Streams::IBuffer,
    ) -> VaultResult<Zeroizing<Vec<u8>>> {
        let mut array = windows_core::Array::<u8>::new();
        CryptographicBuffer::CopyToByteArray(buf, &mut array)
            .map_err(|e| map_winrt_error("CryptographicBuffer::CopyToByteArray", e))?;
        Ok(Zeroizing::new(array.to_vec()))
    }

    impl PlatformHelloProvider for WindowsHelloProvider {
        fn check_availability(&self) -> HelloAvailability {
            let res = run_on_mta(|| {
                let async_op = KeyCredentialManager::IsSupportedAsync()
                    .map_err(|e| map_winrt_error("KeyCredentialManager::IsSupportedAsync", e))?;
                async_op
                    .join()
                    .map_err(|e| map_winrt_error("IsSupportedAsync::join", e))
            });

            match res {
                Ok(true) => HelloAvailability::Available {
                    provider_name: "Windows Hello (Microsoft Passport KSP / KeyCredentialManager)"
                        .into(),
                },
                Ok(false) => HelloAvailability::Unavailable {
                    reason: "Windows Hello (PIN, fingerprint, or facial recognition) is not configured for this Windows account."
                        .into(),
                },
                Err(VaultError::Unsupported(msg)) => HelloAvailability::Unavailable { reason: msg },
                Err(e) => HelloAvailability::Unavailable {
                    reason: e.to_string(),
                },
            }
        }

        fn enroll_key(
            &self,
            credential_name: &str,
            challenge: &[u8],
            parent_hwnd: Option<isize>,
        ) -> VaultResult<HelloEnrollmentResult> {
            let name = credential_name.to_owned();
            let challenge_owned = challenge.to_vec();

            let (public_key_spki, challenge_signature) = run_on_mta(move || {
                bring_window_to_foreground(parent_hwnd);

                let h_name = HSTRING::from(&name);
                let create_op = KeyCredentialManager::RequestCreateAsync(
                    &h_name,
                    KeyCredentialCreationOption::ReplaceExisting,
                )
                .map_err(|e| map_winrt_error("KeyCredentialManager::RequestCreateAsync", e))?;

                let retrieval = create_op
                    .join()
                    .map_err(|e| map_winrt_error("RequestCreateAsync::join", e))?;

                let status = retrieval
                    .Status()
                    .map_err(|e| map_winrt_error("KeyCredentialRetrievalResult::Status", e))?;
                if status != KeyCredentialStatus::Success {
                    return Err(map_credential_status("key creation", status));
                }

                let credential = retrieval
                    .Credential()
                    .map_err(|e| map_winrt_error("KeyCredentialRetrievalResult::Credential", e))?;

                let pubkey_buf = credential
                    .RetrievePublicKeyWithDefaultBlobType()
                    .map_err(|e| map_winrt_error("RetrievePublicKeyWithDefaultBlobType", e))?;
                let pubkey_zeroizing = ibuffer_to_vec(&pubkey_buf)?;
                let pubkey_vec = pubkey_zeroizing.to_vec();

                let challenge_buf = CryptographicBuffer::CreateFromByteArray(&challenge_owned)
                    .map_err(|e| map_winrt_error("CryptographicBuffer::CreateFromByteArray", e))?;
                let sign_op = credential
                    .RequestSignAsync(&challenge_buf)
                    .map_err(|e| map_winrt_error("KeyCredential::RequestSignAsync", e))?;
                let op_result = sign_op
                    .join()
                    .map_err(|e| map_winrt_error("RequestSignAsync::join", e))?;

                let sign_status = op_result
                    .Status()
                    .map_err(|e| map_winrt_error("KeyCredentialOperationResult::Status", e))?;
                if sign_status != KeyCredentialStatus::Success {
                    return Err(map_credential_status("initial signing", sign_status));
                }

                let sig_buf = op_result
                    .Result()
                    .map_err(|e| map_winrt_error("KeyCredentialOperationResult::Result", e))?;
                let sig = ibuffer_to_vec(&sig_buf)?;

                Ok((pubkey_vec, sig))
            })?;

            // Confirm the enrolled Passport KSP key signed using standard RSASSA-PKCS1-v1_5 SHA-256
            // before accepting the credential.
            if !self.verify_rsa_pkcs1_sha256(&public_key_spki, challenge, &challenge_signature)? {
                let _ = self.delete_key(credential_name);
                return Err(VaultError::Platform(
                    "Enrolled Windows Hello key failed RSA-PKCS1-v1_5 SHA-256 verification"
                        .into(),
                ));
            }

            Ok(HelloEnrollmentResult {
                public_key_spki,
                challenge_signature,
            })
        }

        fn sign_challenge(
            &self,
            credential_name: &str,
            challenge: &[u8],
            parent_hwnd: Option<isize>,
        ) -> VaultResult<Zeroizing<Vec<u8>>> {
            let name = credential_name.to_owned();
            let challenge_owned = challenge.to_vec();

            run_on_mta(move || {
                bring_window_to_foreground(parent_hwnd);

                let h_name = HSTRING::from(&name);
                let open_op = KeyCredentialManager::OpenAsync(&h_name)
                    .map_err(|e| map_winrt_error("KeyCredentialManager::OpenAsync", e))?;
                let retrieval = open_op
                    .join()
                    .map_err(|e| map_winrt_error("OpenAsync::join", e))?;

                let status = retrieval
                    .Status()
                    .map_err(|e| map_winrt_error("KeyCredentialRetrievalResult::Status", e))?;
                if status != KeyCredentialStatus::Success {
                    return Err(map_credential_status("key retrieval", status));
                }

                let credential = retrieval
                    .Credential()
                    .map_err(|e| map_winrt_error("KeyCredentialRetrievalResult::Credential", e))?;

                let challenge_buf = CryptographicBuffer::CreateFromByteArray(&challenge_owned)
                    .map_err(|e| map_winrt_error("CryptographicBuffer::CreateFromByteArray", e))?;
                let sign_op = credential
                    .RequestSignAsync(&challenge_buf)
                    .map_err(|e| map_winrt_error("KeyCredential::RequestSignAsync", e))?;
                let op_result = sign_op
                    .join()
                    .map_err(|e| map_winrt_error("RequestSignAsync::join", e))?;

                let sign_status = op_result
                    .Status()
                    .map_err(|e| map_winrt_error("KeyCredentialOperationResult::Status", e))?;
                if sign_status != KeyCredentialStatus::Success {
                    return Err(map_credential_status("authentication signing", sign_status));
                }

                let sig_buf = op_result
                    .Result()
                    .map_err(|e| map_winrt_error("KeyCredentialOperationResult::Result", e))?;
                ibuffer_to_vec(&sig_buf)
            })
        }

        fn delete_key(&self, credential_name: &str) -> VaultResult<()> {
            let name = credential_name.to_owned();
            run_on_mta(move || {
                let h_name = HSTRING::from(&name);
                let op = KeyCredentialManager::DeleteAsync(&h_name)
                    .map_err(|e| map_winrt_error("KeyCredentialManager::DeleteAsync", e))?;
                match op.join() {
                    Ok(()) => Ok(()),
                    Err(e) => {
                        // Treat missing key cleanly so disable_windows_hello remains idempotent.
                        if (e.code().0 as u32) == 0x80070490 {
                            Ok(())
                        } else {
                            Err(map_winrt_error("KeyCredentialManager::DeleteAsync::join", e))
                        }
                    }
                }
            })
        }

        fn verify_rsa_pkcs1_sha256(
            &self,
            public_key_spki: &[u8],
            message: &[u8],
            signature: &[u8],
        ) -> VaultResult<bool> {
            if public_key_spki.is_empty() || signature.is_empty() {
                return Ok(false);
            }

            let mut decoded_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut decoded_len: u32 = 0;

            unsafe {
                CryptDecodeObjectEx(
                    X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                    X509_PUBLIC_KEY_INFO,
                    public_key_spki,
                    CRYPT_DECODE_ALLOC_FLAG,
                    None,
                    Some(&mut decoded_ptr as *mut _ as *mut core::ffi::c_void),
                    &mut decoded_len,
                )
            }
            .map_err(|e| {
                VaultError::Platform(format!("Invalid X.509 SPKI public key: {}", e))
            })?;

            let _alloc_guard = LocalAllocGuard(decoded_ptr);
            let p_info = decoded_ptr as *const CERT_PUBLIC_KEY_INFO;

            let mut h_key = BCRYPT_KEY_HANDLE::default();
            unsafe {
                CryptImportPublicKeyInfoEx2(
                    X509_ASN_ENCODING,
                    p_info,
                    CRYPT_IMPORT_PUBLIC_KEY_FLAGS(0),
                    None,
                    &mut h_key,
                )
            }
            .map_err(|e| {
                VaultError::Platform(format!("CryptImportPublicKeyInfoEx2 failed: {}", e))
            })?;

            let _key_guard = BCryptKeyGuard(h_key);
            let digest = Sha256::digest(message);
            let padding_info = BCRYPT_PKCS1_PADDING_INFO {
                pszAlgId: PCWSTR(BCRYPT_SHA256_ALGORITHM.as_ptr()),
            };

            let status = unsafe {
                BCryptVerifySignature(
                    h_key,
                    Some(&padding_info as *const BCRYPT_PKCS1_PADDING_INFO as *const _),
                    &digest,
                    signature,
                    BCRYPT_PAD_PKCS1,
                )
            };

            Ok(status.is_ok())
        }
    }
}

#[cfg(not(windows))]
impl PlatformHelloProvider for WindowsHelloProvider {
    fn check_availability(&self) -> HelloAvailability {
        HelloAvailability::Unsupported
    }

    fn enroll_key(
        &self,
        _credential_name: &str,
        _challenge: &[u8],
        _parent_hwnd: Option<isize>,
    ) -> VaultResult<HelloEnrollmentResult> {
        Err(VaultError::Unsupported(
            "Windows Hello is only supported on Windows".into(),
        ))
    }

    fn sign_challenge(
        &self,
        _credential_name: &str,
        _challenge: &[u8],
        _parent_hwnd: Option<isize>,
    ) -> VaultResult<Zeroizing<Vec<u8>>> {
        Err(VaultError::Unsupported(
            "Windows Hello is only supported on Windows".into(),
        ))
    }

    fn delete_key(&self, _credential_name: &str) -> VaultResult<()> {
        Ok(())
    }

    fn verify_rsa_pkcs1_sha256(
        &self,
        _public_key_spki: &[u8],
        _message: &[u8],
        _signature: &[u8],
    ) -> VaultResult<bool> {
        Err(VaultError::Unsupported(
            "Windows Hello verification is only supported on Windows".into(),
        ))
    }
}

/// Deterministic software test provider compiled only for tests / `test-util` verification.
/// Simulates hardware-backed key lifecycle, cancellation, missing-key reset, and wrong-key failures
/// without requiring interactive Windows Hello biometric hardware in CI.
#[cfg(any(test, feature = "test-util"))]
pub mod testing {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MockBehavior {
        Success,
        Unavailable,
        UserCanceled,
        KeyMissing,
        NonDeterministicSignature,
    }

    pub struct MockHelloProvider {
        pub behavior: Mutex<MockBehavior>,
        keys: Mutex<HashMap<String, Vec<u8>>>,
        counter: Mutex<u64>,
    }

    impl Default for MockHelloProvider {
        fn default() -> Self {
            Self {
                behavior: Mutex::new(MockBehavior::Success),
                keys: Mutex::new(HashMap::new()),
                counter: Mutex::new(0),
            }
        }
    }

    impl MockHelloProvider {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn set_behavior(&self, b: MockBehavior) {
            *self.behavior.lock().unwrap() = b;
        }

        fn derive_sig(secret_seed: &[u8], challenge: &[u8]) -> Zeroizing<Vec<u8>> {
            let mut hasher = Sha256::new();
            hasher.update(b"keepr-mock-wh-sig-v1");
            hasher.update(secret_seed);
            hasher.update(challenge);
            Zeroizing::new(hasher.finalize().to_vec())
        }
    }

    impl PlatformHelloProvider for MockHelloProvider {
        fn check_availability(&self) -> HelloAvailability {
            match *self.behavior.lock().unwrap() {
                MockBehavior::Unavailable => HelloAvailability::Unavailable {
                    reason: "Mock Windows Hello unavailable".into(),
                },
                _ => HelloAvailability::Available {
                    provider_name: "Mock Windows Hello Provider".into(),
                },
            }
        }

        fn enroll_key(
            &self,
            credential_name: &str,
            challenge: &[u8],
            _parent_hwnd: Option<isize>,
        ) -> VaultResult<HelloEnrollmentResult> {
            match *self.behavior.lock().unwrap() {
                MockBehavior::Unavailable => {
                    return Err(VaultError::Unsupported("Windows Hello unavailable".into()))
                }
                MockBehavior::UserCanceled => {
                    return Err(VaultError::Unauthorized("Windows Hello canceled".into()))
                }
                _ => {}
            }

            let mut seed_hasher = Sha256::new();
            seed_hasher.update(b"mock-seed:");
            seed_hasher.update(credential_name.as_bytes());
            let secret_seed = seed_hasher.finalize().to_vec();

            self.keys
                .lock()
                .unwrap()
                .insert(credential_name.to_owned(), secret_seed.clone());

            let sig = Self::derive_sig(&secret_seed, challenge);
            Ok(HelloEnrollmentResult {
                public_key_spki: secret_seed,
                challenge_signature: sig,
            })
        }

        fn sign_challenge(
            &self,
            credential_name: &str,
            challenge: &[u8],
            _parent_hwnd: Option<isize>,
        ) -> VaultResult<Zeroizing<Vec<u8>>> {
            let behavior = *self.behavior.lock().unwrap();
            match behavior {
                MockBehavior::Unavailable => {
                    return Err(VaultError::Unsupported("Windows Hello unavailable".into()))
                }
                MockBehavior::UserCanceled => {
                    return Err(VaultError::Unauthorized("Windows Hello canceled".into()))
                }
                MockBehavior::KeyMissing => {
                    return Err(VaultError::Platform(
                        "Windows Hello credential not found".into(),
                    ))
                }
                _ => {}
            }

            let keys = self.keys.lock().unwrap();
            let secret_seed = keys
                .get(credential_name)
                .ok_or_else(|| VaultError::Platform("Windows Hello key not found".into()))?;

            if behavior == MockBehavior::NonDeterministicSignature {
                let mut c = self.counter.lock().unwrap();
                *c += 1;
                let mut mixed = secret_seed.clone();
                mixed.extend_from_slice(&c.to_le_bytes());
                return Ok(Self::derive_sig(&mixed, challenge));
            }

            Ok(Self::derive_sig(secret_seed, challenge))
        }

        fn delete_key(&self, credential_name: &str) -> VaultResult<()> {
            self.keys.lock().unwrap().remove(credential_name);
            Ok(())
        }

        fn verify_rsa_pkcs1_sha256(
            &self,
            public_key_spki: &[u8],
            message: &[u8],
            signature: &[u8],
        ) -> VaultResult<bool> {
            let expected = Self::derive_sig(public_key_spki, message);
            Ok(expected.as_slice() == signature)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{MockBehavior, MockHelloProvider};
    use super::*;

    #[test]
    fn test_mock_hello_provider_lifecycle_and_fail_closed() {
        let provider = MockHelloProvider::new();
        let chal = b"test-challenge-32-bytes-01234567";

        let enrolled = provider.enroll_key("keepr-test", chal, None).unwrap();
        assert!(provider
            .verify_rsa_pkcs1_sha256(&enrolled.public_key_spki, chal, &enrolled.challenge_signature)
            .unwrap());

        let sig2 = provider.sign_challenge("keepr-test", chal, None).unwrap();
        assert_eq!(enrolled.challenge_signature.as_slice(), sig2.as_slice());

        // Canceled must fail
        provider.set_behavior(MockBehavior::UserCanceled);
        assert!(provider.sign_challenge("keepr-test", chal, None).is_err());

        // Delete removes key
        provider.set_behavior(MockBehavior::Success);
        provider.delete_key("keepr-test").unwrap();
        assert!(provider.sign_challenge("keepr-test", chal, None).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn test_cng_spki_rejects_malformed_key_or_bad_sig() {
        let provider = WindowsHelloProvider;
        assert!(!provider
            .verify_rsa_pkcs1_sha256(&[], b"msg", b"sig")
            .unwrap());
        assert!(provider
            .verify_rsa_pkcs1_sha256(b"not-asn1-der", b"msg", b"sig")
            .is_err());
    }
}
