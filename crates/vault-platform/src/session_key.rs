use std::ops::Deref;
use vault_common::VaultResult;
use vault_crypto::DataEncryptionKey;

#[cfg(windows)]
use windows_sys::Win32::System::Memory::*;

// A dedicated allocation avoids unlocking pages shared with another live key.
pub struct SessionKey {
    #[cfg(windows)]
    ptr: std::ptr::NonNull<DataEncryptionKey>,
    #[cfg(not(windows))]
    key: DataEncryptionKey,
}

// Ownership is exclusive; immutable access exposes only the immutable key.
#[cfg(windows)]
unsafe impl Send for SessionKey {}
#[cfg(windows)]
unsafe impl Sync for SessionKey {}

impl SessionKey {
    pub fn new(key: DataEncryptionKey) -> VaultResult<Self> {
        #[cfg(windows)]
        unsafe {
            let len = std::mem::size_of::<DataEncryptionKey>();
            let allocation = VirtualAlloc(
                std::ptr::null(),
                len,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            );
            let ptr = std::ptr::NonNull::new(allocation.cast::<DataEncryptionKey>())
                .ok_or_else(std::io::Error::last_os_error)?;
            if VirtualLock(allocation, len) == 0 {
                let error = std::io::Error::last_os_error();
                VirtualFree(allocation, 0, MEM_RELEASE);
                return Err(error.into());
            }
            ptr.as_ptr().write(key);
            Ok(Self { ptr })
        }
        #[cfg(not(windows))]
        {
            Ok(Self { key })
        }
    }
}

impl Deref for SessionKey {
    type Target = DataEncryptionKey;
    fn deref(&self) -> &Self::Target {
        #[cfg(windows)]
        unsafe {
            self.ptr.as_ref()
        }
        #[cfg(not(windows))]
        {
            &self.key
        }
    }
}

#[cfg(windows)]
impl Drop for SessionKey {
    fn drop(&mut self) {
        unsafe {
            // DataEncryptionKey zeroizes on drop, while the page is still locked.
            self.ptr.as_ptr().drop_in_place();
            VirtualUnlock(
                self.ptr.as_ptr().cast(),
                std::mem::size_of::<DataEncryptionKey>(),
            );
            VirtualFree(self.ptr.as_ptr().cast(), 0, MEM_RELEASE);
        }
    }
}
