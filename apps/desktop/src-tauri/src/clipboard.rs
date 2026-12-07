#[tauri::command]
pub fn copy_sensitive_text(window: tauri::WebviewWindow, value: String) -> Result<(), String> {
    let value = zeroize::Zeroizing::new(value);
    #[cfg(windows)]
    {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        windows::copy(hwnd.0 as _, &value).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("Private clipboard requires Windows".into())
    }
}

#[cfg(windows)]
pub use windows::clear_current;

#[cfg(windows)]
mod windows {
    use std::io::{Error, Result};
    use std::ptr::{copy_nonoverlapping, null_mut};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{GlobalFree, HWND};
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    use zeroize::Zeroizing;

    static CURRENT: AtomicU32 = AtomicU32::new(0);

    struct Open;
    impl Open {
        fn new(owner: HWND) -> Result<Self> {
            if unsafe { OpenClipboard(owner) } == 0 {
                Err(Error::last_os_error())
            } else {
                Ok(Self)
            }
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    fn put(format: u32, bytes: &[u8]) -> Result<()> {
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if handle.is_null() {
                return Err(Error::last_os_error());
            }
            let ptr = GlobalLock(handle);
            if ptr.is_null() {
                let error = Error::last_os_error();
                GlobalFree(handle);
                return Err(error);
            }
            copy_nonoverlapping(bytes.as_ptr(), ptr.cast(), bytes.len());
            GlobalUnlock(handle);
            if SetClipboardData(format, handle).is_null() {
                let error = Error::last_os_error();
                let ptr = GlobalLock(handle);
                if !ptr.is_null() {
                    use zeroize::Zeroize;
                    std::slice::from_raw_parts_mut(ptr.cast::<u8>(), bytes.len()).zeroize();
                    GlobalUnlock(handle);
                }
                GlobalFree(handle);
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn copy(owner: HWND, value: &str) -> Result<()> {
        let mut bytes = Zeroizing::new(Vec::new());
        for c in value.encode_utf16().chain(std::iter::once(0)) {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
        let sequence = {
            let _open = Open::new(owner)?;
            unsafe {
                let excluded = RegisterClipboardFormatA(
                    c"ExcludeClipboardContentFromMonitorProcessing"
                        .as_ptr()
                        .cast(),
                );
                if excluded == 0 || EmptyClipboard() == 0 {
                    return Err(Error::last_os_error());
                }
                put(excluded, &1u32.to_le_bytes())?;
                let format = marker_format();
                if format == 0 {
                    return Err(Error::last_os_error());
                }
                let sequence = (uuid::Uuid::new_v4().as_u128() as u32).max(1);
                put(format, &sequence.to_le_bytes())?;
                put(13, &bytes)?;
                CURRENT.store(sequence, Ordering::Release);
                sequence
            }
        };
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(30));
            while CURRENT.load(Ordering::Acquire) == sequence && sequence != 0 {
                if clear(sequence) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        Ok(())
    }

    fn marker_format() -> u32 {
        unsafe { RegisterClipboardFormatA(c"Keepr.PrivateCopyId".as_ptr().cast()) }
    }

    fn clear(sequence: u32) -> bool {
        let Ok(_open) = Open::new(null_mut()) else {
            return false;
        };
        unsafe {
            let marker = GetClipboardData(marker_format());
            let mut matches = false;
            if !marker.is_null() && GlobalSize(marker) >= 4 {
                let data = GlobalLock(marker);
                if data.is_null() {
                    return false;
                }
                matches = data.cast::<u32>().read_unaligned() == sequence;
                GlobalUnlock(marker);
            }
            if matches && EmptyClipboard() == 0 {
                return false;
            }
        }
        let _ = CURRENT.compare_exchange(sequence, 0, Ordering::AcqRel, Ordering::Acquire);
        true
    }

    pub fn clear_current() {
        let sequence = CURRENT.load(Ordering::Acquire);
        if sequence != 0 {
            clear(sequence);
        }
    }
}
#[cfg(all(test, windows))]
mod tests {
    use super::windows::{clear_current, copy};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::System::DataExchange::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    #[test]
    #[ignore = "overwrites the interactive Windows clipboard; run only with user approval"]
    fn private_clipboard_expiry() {
        unsafe {
            let hwnd = CreateWindowExA(
                0,
                c"STATIC".as_ptr().cast(),
                null(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            copy(hwnd, "disposable").unwrap();
            assert_ne!(IsClipboardFormatAvailable(13), 0);
            let flag = RegisterClipboardFormatA(
                c"ExcludeClipboardContentFromMonitorProcessing"
                    .as_ptr()
                    .cast(),
            );
            assert_ne!(IsClipboardFormatAvailable(flag), 0);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(35);
            while IsClipboardFormatAvailable(13) != 0 && std::time::Instant::now() < deadline {
                let mut msg = std::mem::zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(IsClipboardFormatAvailable(13), 0);
            copy(hwnd, "old").unwrap();
            assert_ne!(OpenClipboard(hwnd), 0);
            assert_ne!(EmptyClipboard(), 0);
            SetClipboardData(13, null_mut());
            CloseClipboard();
            clear_current();
            assert_ne!(IsClipboardFormatAvailable(13), 0);
            DestroyWindow(hwnd);
        }
    }
}
