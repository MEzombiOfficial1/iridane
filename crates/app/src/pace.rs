use crate::beat;
use eframe::egui::{Context, Event};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, WindowFromPoint};

const STILL: Duration = Duration::from_millis(1500);
const RESTING: Duration = Duration::from_secs(10);
const GENTLE: f64 = 60.;
const SLOW: f64 = 30.;

pub struct Pace {
    looked: Option<Instant>,
    screen: f64,
    stirred: Instant,
    peeked: Option<Instant>,
    covered: bool,
}

impl Default for Pace {
    fn default() -> Self {
        Self { looked: None, screen: 60., stirred: Instant::now(), peeked: None, covered: false }
    }
}

fn refresh_rate(window: isize) -> Option<f64> {
    unsafe {
        let monitor = MonitorFromWindow(HWND(window as *mut _), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        let known = GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() && EnumDisplaySettingsW(PCWSTR(info.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool();
        Some(mode.dmDisplayFrequency as f64).filter(|rate| known && *rate >= 24.)
    }
}

fn covered(window: isize) -> bool {
    let (window, mut r) = (HWND(window as *mut _), RECT::default());
    unsafe {
        if GetWindowRect(window, &mut r).is_err() {
            return false;
        }
        !(0..40).any(|i| {
            let (x, y) = (i % 8 * 2 + 1, i / 8 * 2 + 1);
            WindowFromPoint(POINT { x: r.left + (r.right - r.left) * x / 16, y: r.top + (r.bottom - r.top) * y / 10 }) == window
        })
    }
}

pub fn front(window: isize) -> bool {
    unsafe { GetForegroundWindow() }.0 as isize == window
}

fn background(ctx: &Context) -> bool {
    let calm = ctx.input(|i| !i.pointer.any_down() && i.events.iter().all(|e| matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_) | Event::PointerGone)));
    calm && ctx.repaint_causes().iter().all(|c| ["context.rs", "main.rs"].iter().any(|name| c.file.ends_with(name)))
}

impl Pace {
    pub fn unseen(&mut self, front: bool, window: isize) -> bool {
        if front {
            (self.peeked, self.covered) = (None, false);
        } else if self.peeked.is_none_or(|at| at.elapsed() > Duration::from_millis(500)) {
            (self.peeked, self.covered) = (Some(Instant::now()), covered(window));
        }
        self.covered
    }

    pub fn follow(&mut self, ctx: &Context, lock: f64, gentle: bool, window: isize) {
        let now = Instant::now();
        let calm = background(ctx);
        if !calm || ctx.input(|i| !i.events.is_empty()) {
            self.stirred = now;
        }
        if self.looked.is_none_or(|at| now - at > Duration::from_secs(1)) {
            self.looked = Some(now);
            self.screen = refresh_rate(window).unwrap_or(60.);
        }
        let quick = if lock > 0. { lock } else { self.screen };
        let quiet = now - self.stirred;
        let ease = if quiet > RESTING { SLOW } else { GENTLE };
        beat::set(if gentle && calm && quiet > STILL { quick.min(ease) } else { quick }, quick);
    }
}
