use std::path::Path;
use vault_common::{VaultError, VaultResult};

#[cfg(windows)]
use windows_sys::Win32::Security::*;
#[cfg(windows)]
use windows_sys::Win32::System::Memory::{VirtualLock, VirtualUnlock};

/// Apply restrictive NTFS ACLs granting Full Control to current user and SYSTEM only.
pub fn secure_file_permissions(path: &Path) -> VaultResult<()> {
    #[cfg(windows)]
    {
        use std::ffi::CString;
        use windows_sys::Win32::Security::Authorization::*;

        let path_str = path
            .to_str()
            .ok_or_else(|| VaultError::Platform("Path contains invalid UTF-8 characters".into()))?;
        let c_path = CString::new(path_str).map_err(|e| VaultError::Platform(e.to_string()))?;

        // SDDL string:
        // D:P = Protected DACL (inheritance blocked)
        // (A;;FA;;;OW) = Allow Full Access to Owner Rights
        // (A;;FA;;;SY) = Allow Full Access to Local System
        let sddl = CString::new("D:P(A;;FA;;;OW)(A;;FA;;;SY)")
            .map_err(|e| VaultError::Platform(e.to_string()))?;

        unsafe {
            let mut p_sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorA(
                sddl.as_ptr() as *const u8,
                SDDL_REVISION_1,
                &mut p_sd,
                std::ptr::null_mut(),
            ) == 0
            {
                return Err(VaultError::Platform(
                    "Failed to create security descriptor".into(),
                ));
            }

            let mut dacl_present = 0;
            let mut p_dacl: *mut ACL = std::ptr::null_mut();
            let mut dacl_defaulted = 0;

            GetSecurityDescriptorDacl(p_sd, &mut dacl_present, &mut p_dacl, &mut dacl_defaulted);

            let res = SetNamedSecurityInfoA(
                c_path.as_ptr() as *mut u8,
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                p_dacl,
                std::ptr::null_mut(),
            );

            windows_sys::Win32::Foundation::LocalFree(p_sd as _);

            if res != 0 {
                return Err(VaultError::Platform(format!(
                    "SetNamedSecurityInfo failed with code {}",
                    res
                )));
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        // On Unix, apply 0600 (owner read/write only)
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms).map_err(|e| VaultError::Platform(e.to_string()))
    }
}

/// RAII wrapper to lock memory buffer in physical RAM using VirtualLock, deterring swapping to disk.
pub struct LockedMemoryBuffer {
    ptr: *mut u8,
    len: usize,
}

impl LockedMemoryBuffer {
    pub fn new(len: usize) -> VaultResult<Self> {
        let mut buf = vec![0u8; len];
        let ptr = buf.as_mut_ptr();
        std::mem::forget(buf);

        #[cfg(windows)]
        unsafe {
            let res = VirtualLock(ptr as *const std::ffi::c_void, len);
            if res == 0 {
                // VirtualLock failure is a non-fatal warning on Windows (quota limitations)
            }
        }

        Ok(Self { ptr, len })
    }

    pub fn as_slice_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for LockedMemoryBuffer {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            let _ = VirtualUnlock(self.ptr as *const std::ffi::c_void, self.len);
        }
        unsafe {
            let slice = std::slice::from_raw_parts_mut(self.ptr, self.len);
            for b in slice.iter_mut() {
                *b = 0;
            }
            let _ = Vec::from_raw_parts(self.ptr, self.len, self.len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locked_memory_buffer() {
        let mut buf = LockedMemoryBuffer::new(64).unwrap();
        let slice = buf.as_slice_mut();
        slice[0] = 42;
        assert_eq!(slice[0], 42);
    }
}
