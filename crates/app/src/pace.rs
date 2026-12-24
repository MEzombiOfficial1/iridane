use eframe::egui::{Context, Event};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, WindowFromPoint};

const STILL: Duration = Duration::from_millis(1500);
const RESTING: Duration = Duration::from_secs(10);
const GENTLE: f64 = 60.;
const SLOW: f64 = 30.;

pub struct Pace {
    begun: Instant,
    looked: Option<Instant>,
    screen: f64,
    stirred: Instant,
    peeked: Option<Instant>,
    covered: bool,
}

impl Default for Pace {
    fn default() -> Self {
        Self { begun: Instant::now(), looked: None, screen: 60., stirred: Instant::now(), peeked: None, covered: false }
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

fn background(ctx: &Context) -> bool {
    let calm = ctx.input(|i| !i.pointer.any_down() && i.events.iter().all(|e| matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_) | Event::PointerGone)));
    calm && ctx.repaint_causes().iter().all(|c| ["context.rs", "main.rs"].iter().any(|name| c.file.ends_with(name)))
}

fn next(begun: Instant, now: Instant, rate: f64) -> (Instant, Duration) {
    let step = Duration::from_secs_f64(1. / rate);
    let due = begun + step;
    if now > due + step {
        (now, Duration::ZERO)
    } else {
        (due, due.saturating_duration_since(now))
    }
}

impl Pace {
    pub fn unseen(&mut self, focused: bool, window: isize) -> bool {
        if focused {
            (self.peeked, self.covered) = (None, false);
        } else if self.peeked.is_none_or(|at| at.elapsed() > Duration::from_millis(500)) {
            (self.peeked, self.covered) = (Some(Instant::now()), covered(window));
        }
        self.covered
    }

    pub fn wait(&mut self, ctx: &Context, lock: f64, gentle: bool, window: isize) {
        let now = Instant::now();
        let calm = background(ctx);
        if !calm || ctx.input(|i| !i.events.is_empty()) {
            self.stirred = now;
        }
        let still = gentle && calm && now - self.stirred > STILL;
        let rate = if still {
            let ease = if now - self.stirred > RESTING { SLOW } else { GENTLE };
            if lock > 0. { lock.min(ease) } else { ease }
        } else if lock > 0. {
            lock
        } else if calm {
            if self.looked.is_none_or(|at| now - at > Duration::from_secs(1)) {
                self.looked = Some(now);
                self.screen = refresh_rate(window).unwrap_or(60.);
            }
            self.screen
        } else {
            self.begun = now;
            return;
        };
        let (begun, wait) = next(self.begun, now, rate);
        self.begun = begun;
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }
}

#[test]
fn a_lock_keeps_its_average() {
    let start = Instant::now();
    let (mut begun, mut now) = (start, start);
    for _ in 0..144 {
        let (at, wait) = next(begun, now, 144.);
        begun = at;
        now += wait + Duration::from_micros(600);
    }
    let took = (now - start).as_secs_f64();
    assert!((0.99..1.01).contains(&took), "{took}");
    let late = now + Duration::from_secs(5);
    assert_eq!(next(begun, late, 144.), (late, Duration::ZERO));
}
