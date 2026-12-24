use sha2::{Digest, Sha256};
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW};

pub struct Guard {
    _lock: HANDLE,
    wake: isize,
}

fn name(root: &Path) -> String {
    let full = std::path::absolute(root).unwrap_or(root.into());
    let text = full.to_string_lossy().trim_end_matches('\\').to_lowercase();
    let digest = Sha256::digest(text.as_bytes());
    "Local\\Iridane-".to_string() + &digest[..8].iter().map(|b| format!("{b:02X}")).collect::<String>()
}

pub fn claim(root: &Path) -> Option<Guard> {
    let name = name(root);
    unsafe {
        let lock = CreateMutexW(None, true, &HSTRING::from(&name)).ok()?;
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        let wake = CreateEventW(None, false, false, &HSTRING::from(format!("{name}-wake"))).ok()?;
        if taken {
            let _ = AllowSetForegroundWindow(u32::MAX);
            let _ = SetEvent(wake);
            return None;
        }
        Some(Guard { _lock: lock, wake: wake.0 as isize })
    }
}

pub fn show(window: isize) {
    let window = HWND(window as *mut _);
    unsafe {
        let _ = ShowWindow(window, if IsIconic(window).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(window);
    }
}

impl Guard {
    pub fn listen(&self, window: isize) {
        let wake = self.wake;
        std::thread::spawn(move || loop {
            unsafe { WaitForSingleObject(HANDLE(wake as *mut _), INFINITE) };
            show(window);
        });
    }
}

#[test]
fn a_second_copy_is_refused() {
    let root = std::env::temp_dir().join(format!("iridane-instance-{}", std::process::id()));
    let first = claim(&root);
    assert!(first.is_some());
    assert!(claim(&root).is_none());
    assert_eq!(name(Path::new("C:\\Data\\")), name(Path::new("c:\\data")));
}
