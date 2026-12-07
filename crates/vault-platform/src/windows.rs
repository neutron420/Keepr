use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use vault_common::{VaultError, VaultResult};
use zeroize::Zeroize;

#[cfg(windows)]
use windows_sys::Win32::Security::*;
#[cfg(windows)]
use windows_sys::Win32::System::Memory::{VirtualLock, VirtualUnlock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionLockTrigger {
    SessionLocked,
    SessionLogoff,
    RemoteDisconnect,
    SystemSuspend,
}

pub fn create_private_file(path: &Path) -> VaultResult<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
        use windows_sys::Win32::Storage::FileSystem::WRITE_DAC;
        options
            .access_mode(GENERIC_READ | GENERIC_WRITE | WRITE_DAC)
            .share_mode(0);
    }
    let file = options.open(path)?;
    #[cfg(windows)]
    if let Err(error) = protect_file(&file) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(file)
}

#[cfg(windows)]
fn protect_file(file: &std::fs::File) -> VaultResult<()> {
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Authorization::*;
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationByHandleW;

    let handle = file.as_raw_handle();
    unsafe {
        let mut flags = 0;
        if GetVolumeInformationByHandleW(
            handle,
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        if flags & 0x8 == 0 {
            return Err(VaultError::Platform(
                "Destination does not support persistent file permissions".into(),
            ));
        }
        let mut descriptor = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorA(
            c"D:P(A;;FA;;;OW)(A;;FA;;;SY)".as_ptr().cast(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut acl = null_mut();
        let mut present = 0;
        let mut defaulted = 0;
        let result =
            if GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted) == 0
                || present == 0
                || acl.is_null()
            {
                Err(VaultError::Platform(
                    "Missing private file access rules".into(),
                ))
            } else {
                let code = SetSecurityInfo(
                    handle,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    null_mut(),
                    null_mut(),
                    acl,
                    null_mut(),
                );
                if code == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::from_raw_os_error(code as i32).into())
                }
            };
        windows_sys::Win32::Foundation::LocalFree(descriptor);
        result
    }
}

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
type SessionLockCallback = std::sync::Arc<dyn Fn(SessionLockTrigger) + Send + Sync>;

#[cfg(windows)]
static SESSION_LOCK_CALLBACK: std::sync::Mutex<Option<SessionLockCallback>> =
    std::sync::Mutex::new(None);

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

/// Writes `content` to a file protected with owner-only permissions.
pub fn write_private_file_atomic(
    path: &Path,
    content: &[u8],
    allow_overwrite: bool,
) -> VaultResult<()> {
    if path.exists() && !allow_overwrite {
        return Err(VaultError::Storage(format!(
            "Refusing to overwrite existing file {:?}",
            path
        )));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    if path.exists() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp_name = format!(".keepr-priv-{}-{}.tmp", std::process::id(), nonce);
        let temp_path = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(temp_name);
        let res = (|| -> VaultResult<()> {
            let mut f = create_private_file(&temp_path)?;
            f.write_all(content)?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&temp_path, path)?;
            Ok(())
        })();
        if res.is_err() {
            let _ = std::fs::remove_file(&temp_path);
        }
        return res;
    }

    let mut f = create_private_file(path)?;
    f.write_all(content)?;
    f.sync_all()?;
    Ok(())
}

/// Resolves a bare command name against `PATH` and Windows `PATHEXT` without a shell wrapper.
pub fn resolve_windows_executable(program: &str) -> PathBuf {
    let path_var = std::env::var_os("PATH");
    let pathext = std::env::var("PATHEXT").ok();
    resolve_executable_with(program, path_var.as_deref(), pathext.as_deref())
}

fn resolve_executable_with(
    program: &str,
    path_env: Option<&OsStr>,
    pathext_env: Option<&str>,
) -> PathBuf {
    let direct = Path::new(program);
    if program.is_empty() {
        return direct.to_path_buf();
    }

    let exts = allowed_windows_extensions(pathext_env);
    let has_separator = program.contains('\\') || program.contains('/');
    if has_separator {
        if direct.extension().is_some() || direct.is_file() {
            return direct.to_path_buf();
        }
        for ext in &exts {
            let candidate = PathBuf::from(format!("{}{}", program, ext));
            if candidate.is_file() {
                return candidate;
            }
        }
        return direct.to_path_buf();
    }

    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            if direct.extension().is_some() {
                let candidate = dir.join(program);
                if candidate.is_file() {
                    return candidate;
                }
            } else {
                for ext in &exts {
                    let candidate = dir.join(format!("{}{}", program, ext));
                    if candidate.is_file() {
                        return candidate;
                    }
                }
            }
        }
    }

    direct.to_path_buf()
}

fn allowed_windows_extensions(pathext_env: Option<&str>) -> Vec<String> {
    let defaults = [".com", ".exe", ".bat", ".cmd"];
    let Some(raw) = pathext_env else {
        return defaults.iter().map(|s| (*s).to_string()).collect();
    };
    let mut list: Vec<String> = raw
        .split(';')
        .map(str::trim)
        .filter(|ext| {
            let lower = ext.to_ascii_lowercase();
            matches!(lower.as_str(), ".com" | ".exe" | ".bat" | ".cmd")
        })
        .map(|ext| ext.to_ascii_lowercase())
        .collect();
    for fallback in defaults {
        if !list
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(fallback))
        {
            list.push(fallback.to_string());
        }
    }
    list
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

    #[test]
    fn test_resolve_windows_executable_and_private_atomic_write() {
        let dir = tempfile::tempdir().unwrap();
        let cmd_path = dir.path().join("mytool.cmd");
        std::fs::write(&cmd_path, "@echo off\r\n").unwrap();

        let resolved = resolve_executable_with(
            "mytool",
            Some(dir.path().as_os_str()),
            Some(".COM;.EXE;.BAT;.CMD"),
        );
        assert_eq!(resolved, cmd_path);

        let missing = resolve_executable_with(
            "nonexistent_keepr_tool_xyz",
            Some(dir.path().as_os_str()),
            Some(".COM;.EXE;.BAT;.CMD"),
        );
        assert_eq!(missing, PathBuf::from("nonexistent_keepr_tool_xyz"));

        let priv_file = dir.path().join("nested").join("private.key");
        write_private_file_atomic(&priv_file, b"first", false).unwrap();
        assert_eq!(std::fs::read(&priv_file).unwrap(), b"first");
        assert!(write_private_file_atomic(&priv_file, b"second", false).is_err());
        write_private_file_atomic(&priv_file, b"second", true).unwrap();
        assert_eq!(std::fs::read(&priv_file).unwrap(), b"second");
    }
}
