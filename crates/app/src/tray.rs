use crate::butler::Butler;
use crate::instance::show;
use crate::state::Desk;
use std::cell::RefCell;
use std::sync::Arc;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
use windows::Win32::UI::WindowsAndMessaging::*;

const EVENT: u32 = WM_APP + 1;
const OPEN: usize = 1;
const SWITCH: usize = 2;
const EXIT: usize = 3;
const NEXT: usize = 4;
const PROFILE: usize = 100;

struct Tray {
    desk: Arc<Desk>,
    main: isize,
    revived: u32,
    leave: u32,
}

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    static BUTLER: RefCell<Option<Butler>> = const { RefCell::new(None) };
}

fn ask(act: impl FnOnce(&mut Butler)) {
    BUTLER.with(|b| {
        if let Ok(mut held) = b.try_borrow_mut() {
            held.as_mut().map(act);
        }
    });
}

fn entry(window: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: EVENT, ..Default::default() };
    data.szTip.iter_mut().zip("Iridane".encode_utf16()).for_each(|(to, from)| *to = from);
    unsafe {
        if let Ok(module) = GetModuleHandleW(None) {
            data.hIcon = LoadIconW(module, PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        }
    }
    data
}

fn menu(window: HWND, desk: &Desk) -> usize {
    let config = desk.config();
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return 0 };
        let item = |id: usize, text: &str, on: bool| {
            let _ = AppendMenuW(menu, if on { MF_STRING | MF_CHECKED } else { MF_STRING }, id, &HSTRING::from(text));
        };
        let line = || {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        };
        item(OPEN, "Open", false);
        item(SWITCH, "Lights", config.on);
        line();
        for (at, profile) in config.profiles.iter().enumerate() {
            item(PROFILE + at, &profile.name, at == config.active);
        }
        if config.profiles.len() > 1 {
            item(NEXT, "Next profile", false);
        }
        line();
        item(EXIT, "Exit", false);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let _ = SetForegroundWindow(window);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, 0, window, None);
        let _ = DestroyMenu(menu);
        picked.0 as usize
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some((desk, main, revived, leave)) = TRAY.with_borrow(|t| t.as_ref().map(|t| (t.desk.clone(), t.main, t.revived, t.leave))) else {
        return DefWindowProcW(window, message, w, l);
    };
    if message == revived {
        let _ = Shell_NotifyIconW(NIM_ADD, &entry(window));
        return LRESULT(0);
    }
    if message == leave {
        desk.quit(false);
    }
    match message {
        WM_TIMER => ask(Butler::tick),
        WM_HOTKEY => ask(|b| b.hotkey(w.0)),
        WM_WTSSESSION_CHANGE if w.0 as u32 == WTS_SESSION_LOCK => ask(|b| b.lock(true)),
        WM_WTSSESSION_CHANGE if w.0 as u32 == WTS_SESSION_UNLOCK => ask(|b| b.lock(false)),
        WM_ENDSESSION if w.0 != 0 => {
            desk.settle(true);
            desk.dark(true);
        }
        WM_POWERBROADCAST if w.0 as u32 == PBT_APMSUSPEND => desk.dark(true),
        WM_POWERBROADCAST if w.0 as u32 == PBT_APMRESUMEAUTOMATIC => {
            desk.dark(false);
            ask(|b| b.woke());
        }
        WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE && l.0 != 0 => {
            let setting = &*(l.0 as *const POWERBROADCAST_SETTING);
            if setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                let on = setting.Data[0] != 0;
                ask(|b| b.screen(on));
            }
        }
        _ => {}
    }
    if message != EVENT {
        return DefWindowProcW(window, message, w, l);
    }
    match l.0 as u32 {
        WM_LBUTTONUP => show(main),
        WM_RBUTTONUP => match menu(window, &desk) {
            OPEN => show(main),
            SWITCH => desk.change(|c| c.on = !c.on),
            EXIT => desk.quit(true),
            NEXT => desk.change(|c| c.step(1)),
            picked if picked >= PROFILE => desk.change(|c| c.active = (picked - PROFILE).min(c.profiles.len() - 1)),
            _ => {}
        },
        _ => {}
    }
    LRESULT(0)
}

pub fn start(desk: Arc<Desk>, main: isize) {
    std::thread::spawn(move || unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: module.into(), lpszClassName: w!("IridaneTray"), ..Default::default() };
        RegisterClassW(&class);
        let Ok(window) = CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, w!("Iridane"), WS_POPUP, 0, 0, 0, 0, None, None, module, None) else { return };
        TRAY.set(Some(Tray { desk: desk.clone(), main, revived: RegisterWindowMessageW(w!("TaskbarCreated")), leave: RegisterWindowMessageW(w!("IridaneQuit")) }));
        let _ = Shell_NotifyIconW(NIM_ADD, &entry(window));
        desk.set_tray(window.0 as isize);
        BUTLER.set(Some(Butler::new(desk.clone(), window.0 as isize)));
        let _ = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(HANDLE(window.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        SetTimer(window, 1, 1000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    });
}

pub fn remove(window: isize) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &entry(HWND(window as *mut _)));
    }
}
