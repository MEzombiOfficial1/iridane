use eframe::egui::{Context, Event};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST};

pub struct Pace {
    begun: Instant,
    looked: Option<Instant>,
    screen: f64,
}

impl Default for Pace {
    fn default() -> Self {
        Self { begun: Instant::now(), looked: None, screen: 60. }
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
    pub fn wait(&mut self, ctx: &Context, lock: f64, window: isize) {
        let now = Instant::now();
        let rate = if lock > 0. {
            lock
        } else if background(ctx) {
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
