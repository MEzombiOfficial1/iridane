use std::path::PathBuf;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible};

const STARTUP: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const ENTRY: PCWSTR = w!("Iridane");

pub fn programs() -> Vec<(u32, String)> {
    let mut list = vec![];
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return list };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            list.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase()));
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    list
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    if IsWindowVisible(window).as_bool() && GetWindowTextLengthW(window) > 0 {
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        (*(list.0 as *mut Vec<u32>)).push(process);
    }
    true.into()
}

pub fn windows() -> Vec<String> {
    let mut open: Vec<u32> = vec![];
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut open as isize));
    }
    programs().into_iter().filter(|(id, _)| open.contains(id) && *id != std::process::id()).map(|(_, name)| name).collect()
}

pub fn idle() -> std::time::Duration {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let ticks = unsafe {
        let _ = GetLastInputInfo(&mut info);
        GetTickCount()
    };
    std::time::Duration::from_millis(ticks.wrapping_sub(info.dwTime) as u64)
}

pub fn clock() -> (u32, u32) {
    let now = unsafe { GetLocalTime() };
    (now.wHour as u32 * 60 + now.wMinute as u32, now.wSecond as u32)
}

pub fn memory() -> f32 {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut status) };
    status.dwMemoryLoad as f32 / 100.
}

pub fn focused() -> Option<u32> {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    (process != 0).then_some(process)
}

#[derive(Default)]
pub struct Load {
    last: Option<(u64, u64)>,
    pub value: f32,
}

impl Load {
    pub fn sample(&mut self) {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
            return;
        }
        let ticks = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        let now = (ticks(idle), ticks(kernel) + ticks(user));
        if let Some(last) = self.last {
            let whole = now.1.saturating_sub(last.1);
            if whole > 0 {
                let busy = 1. - now.0.saturating_sub(last.0) as f32 / whole as f32;
                self.value += (busy.clamp(0., 1.) - self.value) * 0.35;
            }
        }
        self.last = Some(now);
    }
}

fn read(root: HKEY, key: &HSTRING, value: PCWSTR) -> Option<String> {
    let mut size = 0;
    unsafe {
        RegGetValueW(root, key, value, RRF_RT_REG_SZ, None, None, Some(&mut size)).ok().ok()?;
        let mut data = vec![0u16; size as usize / 2 + 1];
        RegGetValueW(root, key, value, RRF_RT_REG_SZ, None, Some(data.as_mut_ptr().cast()), Some(&mut size)).ok().ok()?;
        PWSTR(data.as_mut_ptr()).to_string().ok()
    }
}

pub fn steam() -> Option<PathBuf> {
    read(HKEY_CURRENT_USER, &r"Software\Valve\Steam".into(), w!("SteamPath")).map(PathBuf::from)
}

pub fn installed() -> bool {
    let home = std::env::var_os("LOCALAPPDATA").map(|f| PathBuf::from(f).join("Programs").join("Iridane"));
    std::env::current_exe().ok().zip(home).is_some_and(|(me, home)| me.starts_with(home))
}

pub fn starts() -> bool {
    read(HKEY_CURRENT_USER, &unsafe { STARTUP.to_hstring() }.unwrap_or_default(), ENTRY).is_some()
}

pub fn start_with_windows(on: bool) -> windows::core::Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyW(HKEY_CURRENT_USER, STARTUP, &mut key).ok()?;
        let result = if on {
            let command = format!("\"{}\" --quiet\0", std::env::current_exe()?.display());
            let data: Vec<u8> = command.encode_utf16().flat_map(u16::to_le_bytes).collect();
            RegSetValueExW(key, ENTRY, 0, REG_SZ, Some(&data)).ok()
        } else {
            RegDeleteValueW(key, ENTRY).ok()
        };
        let _ = RegCloseKey(key);
        result
    }
}

#[test]
fn this_program_is_listed() {
    let me = std::process::id();
    assert!(programs().iter().any(|(id, name)| *id == me && name.ends_with(".exe")));
}
