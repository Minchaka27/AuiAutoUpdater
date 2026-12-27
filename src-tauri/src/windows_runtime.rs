use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;
use std::time::Duration;
use tauri::AppHandle;
use tauri_winrt_notification::Toast;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW,
    GetWindowThreadProcessId, RegisterClassExW, SendMessageTimeoutW, SMTO_NORMAL, WM_COPYDATA,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

const COPYDATA_LEGACY: usize = 1542;
const COPYDATA_NUL: usize = 1543;
const FORWARD_TIMEOUT_MS: u32 = 10_000;

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

pub struct PrimaryInstance {
    mutex: isize,
    window: isize,
}

impl Drop for PrimaryInstance {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window as HWND);
            CloseHandle(self.mutex as _);
        }
    }
}

pub enum InstanceGuard {
    Primary(PrimaryInstance),
    Secondary,
}

impl InstanceGuard {
    pub fn acquire(app: &AppHandle) -> io::Result<Self> {
        let names = InstanceNames::new(&app.config().identifier);
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, names.mutex_name.as_ptr()) };
        if mutex.is_null() {
            return Err(io::Error::last_os_error());
        }

        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(mutex) };
            forward_to_running_instance(&names)?;
            return Ok(Self::Secondary);
        }

        match create_event_window(app, &names) {
            Ok(window) => Ok(Self::Primary(PrimaryInstance {
                mutex: mutex as isize,
                window: window as isize,
            })),
            Err(error) => {
                unsafe { CloseHandle(mutex) };
                Err(error)
            }
        }
    }
}

struct InstanceNames {
    class_name: Vec<u16>,
    window_name: Vec<u16>,
    mutex_name: Vec<u16>,
}

impl InstanceNames {
    fn new(identifier: &str) -> Self {
        Self {
            class_name: encode_wide(format!("{identifier}-sic")),
            window_name: encode_wide(format!("{identifier}-siw")),
            mutex_name: encode_wide(format!("{identifier}-sim")),
        }
    }
}

fn encode_wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value
        .as_ref()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn create_event_window(app: &AppHandle, names: &InstanceNames) -> io::Result<HWND> {
    APP_HANDLE.set(app.clone()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "The native single-instance handler was already initialized",
        )
    })?;

    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(event_window_proc),
            hInstance: instance,
            lpszClassName: names.class_name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(io::Error::last_os_error());
        }

        let window = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            names.class_name.as_ptr(),
            names.window_name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if window.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(window)
        }
    }
}

unsafe extern "system" fn event_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA && lparam != 0 {
        let data = unsafe { &*(lparam as *const COPYDATASTRUCT) };
        if matches!(data.dwData, COPYDATA_LEGACY | COPYDATA_NUL) {
            if let Some(app) = APP_HANDLE.get() {
                crate::show_main_window(app);
            }
            return 1;
        }
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn forward_to_running_instance(names: &InstanceNames) -> io::Result<()> {
    let mut window = std::ptr::null_mut();
    for attempt in 0..40 {
        window = unsafe { FindWindowW(names.class_name.as_ptr(), names.window_name.as_ptr()) };
        if !window.is_null() {
            break;
        }
        if attempt < 39 {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    if window.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "The running AuiUpdater instance did not create its message window",
        ));
    }

    unsafe {
        let mut process_id = 0;
        GetWindowThreadProcessId(window, &mut process_id);
        if process_id != 0 {
            AllowSetForegroundWindow(process_id);
        }

        let payload = forward_payload();
        let payload_len = u32::try_from(payload.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "The single-instance payload is too large",
            )
        })?;
        let data = COPYDATASTRUCT {
            dwData: COPYDATA_NUL,
            cbData: payload_len,
            lpData: payload.as_ptr() as *mut _,
        };
        let sent = SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            0,
            &data as *const _ as LPARAM,
            SMTO_NORMAL,
            FORWARD_TIMEOUT_MS,
            std::ptr::null_mut(),
        );
        if sent == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn forward_payload() -> Vec<u8> {
    let cwd = std::env::current_dir()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let args = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    encode_forward_payload(&cwd, &args)
}

fn encode_forward_payload(cwd: &str, args: &[String]) -> Vec<u8> {
    let mut data = cwd.to_string();
    for arg in args {
        data.push('\0');
        data.push_str(arg);
    }
    data.into_bytes()
}

pub fn show_toast(app_id: &str, title: &str, body: &str) -> Result<(), Box<dyn std::error::Error>> {
    Toast::new(app_id).title(title).text1(body).show()?;
    Ok(())
}

pub fn toast_app_id(identifier: &str, is_dev: bool) -> &str {
    if is_dev {
        Toast::POWERSHELL_APP_ID
    } else {
        identifier
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_names_match_the_existing_windows_protocol() {
        let names = InstanceNames::new("io.github.minchaka27.auiupdater");
        assert_eq!(
            String::from_utf16_lossy(&names.class_name),
            "io.github.minchaka27.auiupdater-sic\0"
        );
        assert_eq!(
            String::from_utf16_lossy(&names.window_name),
            "io.github.minchaka27.auiupdater-siw\0"
        );
        assert_eq!(
            String::from_utf16_lossy(&names.mutex_name),
            "io.github.minchaka27.auiupdater-sim\0"
        );
    }

    #[test]
    fn forwarding_payload_preserves_argument_boundaries() {
        let args = vec![
            "C:\\AuiUpdater\\aui-updater.exe".to_string(),
            "--flag".to_string(),
            "value with spaces".to_string(),
        ];
        assert_eq!(
            encode_forward_payload("C:\\work", &args),
            b"C:\\work\0C:\\AuiUpdater\\aui-updater.exe\0--flag\0value with spaces"
        );
    }

    #[test]
    fn toast_identity_matches_development_and_installed_behavior() {
        assert_eq!(
            toast_app_id("io.github.minchaka27.auiupdater", true),
            Toast::POWERSHELL_APP_ID
        );
        assert_eq!(
            toast_app_id("io.github.minchaka27.auiupdater", false),
            "io.github.minchaka27.auiupdater"
        );
    }
}
