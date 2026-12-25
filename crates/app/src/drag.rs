use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{RedrawWindow, ValidateRect, RDW_INTERNALPAINT};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetCursorPos, KillTimer, PostMessageW, SetTimer, HTCAPTION, SWP_NOSIZE, WINDOWPOS, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_LBUTTONUP, WM_NCLBUTTONDOWN, WM_PAINT,
    WM_TIMER, WM_WINDOWPOSCHANGED,
};

const TIMER: usize = 0x4852;
const GAP: u64 = 48;

static HELD: AtomicBool = AtomicBool::new(false);
static BEGUN: AtomicBool = AtomicBool::new(false);
static MOVING: AtomicBool = AtomicBool::new(false);
static PAINTED: AtomicU64 = AtomicU64::new(0);

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match message {
        WM_ENTERSIZEMOVE => HELD.store(true, Relaxed),
        WM_EXITSIZEMOVE => {
            HELD.store(false, Relaxed);
            if BEGUN.swap(false, Relaxed) {
                let _ = PostMessageW(window, WM_LBUTTONUP, WPARAM(0), l);
            }
            if MOVING.swap(false, Relaxed) {
                let _ = KillTimer(window, TIMER);
                let _ = RedrawWindow(window, None, None, RDW_INTERNALPAINT);
            }
        }
        WM_WINDOWPOSCHANGED if HELD.load(Relaxed) => {
            let position = &*(l.0 as *const WINDOWPOS);
            if position.flags.contains(SWP_NOSIZE) {
                MOVING.store(true, Relaxed);
                return DefWindowProcW(window, message, w, l);
            }
        }
        WM_PAINT if MOVING.load(Relaxed) => {
            let now = GetTickCount64();
            let since = now.saturating_sub(PAINTED.load(Relaxed));
            if since < GAP {
                let _ = ValidateRect(window, None);
                SetTimer(window, TIMER, (GAP - since) as u32, None);
                return LRESULT(0);
            }
            PAINTED.store(now, Relaxed);
        }
        WM_TIMER if w.0 == TIMER => {
            let _ = KillTimer(window, TIMER);
            let _ = RedrawWindow(window, None, None, RDW_INTERNALPAINT);
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(window, message, w, l)
}

pub fn held() -> bool {
    HELD.load(Relaxed)
}

pub fn begin(window: isize) {
    unsafe {
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let _ = ReleaseCapture();
        BEGUN.store(true, Relaxed);
        let spot = LPARAM(((at.y as u16 as isize) << 16) | at.x as u16 as isize);
        let _ = PostMessageW(HWND(window as *mut _), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), spot);
    }
}

pub fn smooth(window: isize) {
    let _ = unsafe { SetWindowSubclass(HWND(window as *mut _), Some(procedure), 1, 0) };
}
