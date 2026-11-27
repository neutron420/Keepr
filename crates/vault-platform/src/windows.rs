use std::path::Path;
use vault_common::{VaultError, VaultResult};
use zeroize::Zeroize;

#[cfg(windows)]
use windows_sys::Win32::Security::*;
#[cfg(windows)]
use windows_sys::Win32::System::Memory::{VirtualLock, VirtualUnlock};

/// Reason the operating system signaled the vault to lock immediately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionLockTrigger {
    SessionLocked,
    SessionLogoff,
    RemoteDisconnect,
    SystemSuspend,
}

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
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms).map_err(|e| VaultError::Platform(e.to_string()))
    }
}

/// Prevent standard OS screen capture / recording APIs from capturing the given native window handle.
pub fn exclude_window_from_capture(hwnd_raw: isize) -> VaultResult<()> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
        };

        if hwnd_raw == 0 {
            return Err(VaultError::Platform("Invalid null window handle".into()));
        }

        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.map_err(|e| {
            VaultError::Platform(format!(
                "SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) failed: {}",
                e
            ))
        })
    }

    #[cfg(not(windows))]
    {
        let _ = hwnd_raw;
        Ok(())
    }
}

/// Best-effort bring an application window to the foreground prior to launching OS consent UI.
pub fn bring_window_to_foreground(hwnd_raw: Option<isize>) {
    #[cfg(windows)]
    if let Some(raw) = hwnd_raw.filter(|&v| v != 0) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
        unsafe {
            let _ = SetForegroundWindow(HWND(raw as *mut core::ffi::c_void));
        }
    }

    #[cfg(not(windows))]
    {
        let _ = hwnd_raw;
    }
}

#[cfg(windows)]
static SESSION_LOCK_CALLBACK: std::sync::Mutex<
    Option<std::sync::Arc<dyn Fn(SessionLockTrigger) + Send + Sync>>,
> = std::sync::Mutex::new(None);

#[cfg(windows)]
unsafe extern "system" fn session_monitor_wnd_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, PostQuitMessage, PBT_APMSUSPEND, WM_DESTROY, WM_POWERBROADCAST,
        WM_WTSSESSION_CHANGE, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_LOGOFF,
    };

    let trigger = match msg {
        WM_WTSSESSION_CHANGE => match wparam.0 as u32 {
            WTS_SESSION_LOCK => Some(SessionLockTrigger::SessionLocked),
            WTS_SESSION_LOGOFF => Some(SessionLockTrigger::SessionLogoff),
            WTS_REMOTE_DISCONNECT => Some(SessionLockTrigger::RemoteDisconnect),
            _ => None,
        },
        WM_POWERBROADCAST => {
            if wparam.0 as u32 == PBT_APMSUSPEND {
                Some(SessionLockTrigger::SystemSuspend)
            } else {
                None
            }
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            None
        }
        _ => None,
    };

    if let Some(event) = trigger {
        if let Ok(guard) = SESSION_LOCK_CALLBACK.lock() {
            if let Some(cb) = guard.as_ref() {
                cb(event);
            }
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Spawn a background Windows message loop listening for workstation lock, logoff,
/// remote disconnect, and system suspend events.
pub fn spawn_session_lock_monitor<F>(on_lock_event: F) -> VaultResult<()>
where
    F: Fn(SessionLockTrigger) + Send + Sync + 'static,
{
    #[cfg(windows)]
    {
        use std::sync::{mpsc, Arc};
        use windows::core::w;
        use windows::Win32::Foundation::HINSTANCE;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::RemoteDesktop::{
            WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
            NOTIFY_FOR_THIS_SESSION,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, GetMessageW, RegisterClassW, TranslateMessage, MSG,
            WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
        };

        {
            let mut guard = SESSION_LOCK_CALLBACK.lock().map_err(|_| {
                VaultError::Platform("Failed to acquire session lock callback mutex".into())
            })?;
            *guard = Some(Arc::new(on_lock_event));
        }

        let (tx, rx) = mpsc::channel::<VaultResult<()>>();
        std::thread::Builder::new()
            .name("keepr-session-monitor".into())
            .spawn(move || unsafe {
                let hinstance: HINSTANCE = match GetModuleHandleW(None) {
                    Ok(h) => h.into(),
                    Err(e) => {
                        let _ = tx.send(Err(VaultError::Platform(e.to_string())));
                        return;
                    }
                };

                let class_name = w!("KeeprSessionLockMonitorClass");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(session_monitor_wnd_proc),
                    hInstance: hinstance,
                    lpszClassName: class_name,
                    ..Default::default()
                };

                // Ignore "class already exists" error if spawned twice; CreateWindowExW verifies usability.
                let _ = RegisterClassW(&wc);

                let hwnd = match CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class_name,
                    w!("Keepr Session Lock Listener"),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(hinstance),
                    None,
                ) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = tx.send(Err(VaultError::Platform(format!(
                            "CreateWindowExW for session monitor failed: {}",
                            e
                        ))));
                        return;
                    }
                };

                if let Err(e) = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) {
                    let _ = tx.send(Err(VaultError::Platform(format!(
                        "WTSRegisterSessionNotification failed: {}",
                        e
                    ))));
                    return;
                }

                let _ = tx.send(Ok(()));

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let _ = WTSUnRegisterSessionNotification(hwnd);
            })
            .map_err(|e| VaultError::Platform(format!("Failed to spawn session monitor: {}", e)))?;

        rx.recv().map_err(|_| {
            VaultError::Platform("Session lock monitor thread terminated prematurely".into())
        })?
    }

    #[cfg(not(windows))]
    {
        let _ = on_lock_event;
        Ok(())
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
            let _res = VirtualLock(ptr as *const std::ffi::c_void, len);
        }

        Ok(Self { ptr, len })
    }

    pub fn as_slice_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for LockedMemoryBuffer {
    fn drop(&mut self) {
        // Zeroize while memory is still locked before unlocking and returning pages to allocator.
        unsafe {
            let slice = std::slice::from_raw_parts_mut(self.ptr, self.len);
            slice.zeroize();
        }
        #[cfg(windows)]
        unsafe {
            let _ = VirtualUnlock(self.ptr as *const std::ffi::c_void, self.len);
        }
        unsafe {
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
