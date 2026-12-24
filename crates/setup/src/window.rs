use crate::install;
use crate::panel::{on_button, on_card, on_cross, Look, Panel, SIZE};
use std::cell::RefCell;
use std::io::{Error, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE as Extent, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW, MonitorFromPoint, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Mode {
    Install,
    Update,
    Remove(PathBuf),
}

const READY: u8 = 0;
const WORKING: u8 = 1;
const DONE: u8 = 2;
const FAILED: u8 = 3;
const LOCKED: u8 = 4;
const CANCELED: u8 = 5;
const HOLD: f32 = 0.66;

#[derive(Default)]
struct Work {
    done: AtomicU32,
    stage: AtomicU8,
    shown: AtomicU32,
}

#[derive(Default)]
struct Hand {
    scale: f32,
    over: bool,
    cross: bool,
    pressed: bool,
    crossed: bool,
    drag: Option<(POINT, POINT)>,
    clicked: bool,
    closed: bool,
}

thread_local! {
    static HAND: RefCell<Hand> = RefCell::default();
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    side: usize,
}

impl Surface {
    fn new(side: usize) -> Result<Self> {
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side as i32, biHeight: -(side as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(dc, &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let before = SelectObject(dc, bitmap);
            Ok(Self { dc, bitmap, before, bits: bits.cast(), side })
        }
    }

    fn present(&self, window: HWND, pixels: &[u32], opacity: f32) {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (opacity * 255.) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let size = Extent { cx: self.side as i32, cy: self.side as i32 };
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.bits, self.side * self.side);
            let _ = UpdateLayeredWindow(window, None, None, Some(&size), self.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

fn screen(at: POINT) -> (RECT, f32) {
    unsafe {
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (info.rcWork, x as f32 / 96.)
    }
}

fn number(text: &str, key: &str) -> Option<f32> {
    let rest = text.split_once(&format!("\"{key}\""))?.1.trim_start().strip_prefix(':')?.trim_start();
    rest[..rest.find([',', '}', ' ', '\n', '\r']).unwrap_or(rest.len())].parse().ok()
}

fn last_center(text: &str) -> Option<(f32, f32)> {
    Some((number(text, "x")? + number(text, "width")? / 2., number(text, "y")? + number(text, "height")? / 2.))
}

fn data() -> PathBuf {
    std::env::var_os("IRIDANE_DATA").map_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("iridane"), PathBuf::from)
}

fn place(update: bool) -> (i32, i32, f32) {
    let saved = std::fs::read_to_string(data().join("window.json")).ok().filter(|_| update);
    let center = saved.as_deref().and_then(last_center);
    let mut at = POINT::default();
    match center {
        Some((x, y)) => at = POINT { x: x as i32, y: y as i32 },
        None => unsafe {
            let _ = GetCursorPos(&mut at);
        },
    }
    let (area, scale) = screen(at);
    let side = (SIZE * scale).round() as i32;
    let middle = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
    let (x, y) = center.map_or(middle, |(x, y)| ((x * scale) as i32, (y * scale) as i32));
    let fit = |at: i32, from: i32, to: i32| (at - side / 2).min(to - side).max(from);
    (fit(x, area.left, area.right), fit(y, area.top, area.bottom), scale)
}

unsafe extern "system" fn find(window: HWND, wanted: LPARAM) -> BOOL {
    let (wanted, found) = &mut *(wanted.0 as *mut (u32, bool));
    let (mut pid, mut area) = (0, RECT::default());
    if IsWindowVisible(window).as_bool() && GetWindowRect(window, &mut area).is_ok() && area.right - area.left > 200 {
        GetWindowThreadProcessId(window, Some(&mut pid));
        *found |= pid == *wanted;
    }
    (!*found).into()
}

fn open(pid: u32) -> bool {
    let mut search = (pid, false);
    unsafe {
        let _ = EnumWindows(Some(find), LPARAM(&raw mut search as isize));
    }
    search.1
}

fn commit(work: &Work) -> bool {
    while work.stage.load(Relaxed) == WORKING && f32::from_bits(work.shown.load(Relaxed)) < HOLD {
        std::thread::sleep(Duration::from_millis(10));
    }
    work.stage.compare_exchange(WORKING, LOCKED, Relaxed, Relaxed).is_ok()
}

fn begin(mode: &Mode, work: &Arc<Work>) {
    work.done.store(0, Relaxed);
    work.stage.store(WORKING, Relaxed);
    let state = work.clone();
    let gate = work.clone();
    let task: Box<dyn FnOnce(&dyn Fn(f32)) -> Result<()> + Send> = match mode {
        Mode::Remove(folder) => {
            let folder = folder.clone();
            Box::new(move |progress| install::uninstall(&folder, progress))
        }
        Mode::Update => Box::new(move |progress| install::install(true, progress, || commit(&gate)).map(drop)),
        Mode::Install => Box::new(|progress| install::install(false, progress, || true).map(drop)),
    };
    std::thread::spawn(move || {
        let result = task(&|part| state.done.store(part.to_bits(), Relaxed));
        if state.stage.load(Relaxed) != CANCELED {
            state.stage.store(if result.is_ok() { DONE } else { FAILED }, Relaxed);
        }
    });
}

fn at(place: LPARAM) -> (f32, f32) {
    let scale = HAND.with_borrow(|hand| hand.scale);
    ((place.0 as i16) as f32 / scale, ((place.0 >> 16) as i16) as f32 / scale)
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_MOUSEMOVE => {
            let (x, y) = at(l);
            let drag = HAND.with_borrow_mut(|hand| {
                hand.over = on_button(x, y);
                hand.cross = on_cross(x, y);
                hand.drag
            });
            if let Some((mouse, origin)) = drag {
                let mut now = POINT::default();
                let _ = GetCursorPos(&mut now);
                let _ = SetWindowPos(window, None, origin.x + now.x - mouse.x, origin.y + now.y - mouse.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 });
        }
        WM_MOUSELEAVE => HAND.with_borrow_mut(|hand| (hand.over, hand.cross) = (false, false)),
        WM_LBUTTONDOWN => {
            let (x, y) = at(l);
            let (mut mouse, mut area) = (POINT::default(), RECT::default());
            let _ = GetCursorPos(&mut mouse);
            let _ = GetWindowRect(window, &mut area);
            HAND.with_borrow_mut(|hand| {
                hand.pressed = on_button(x, y);
                hand.crossed = on_cross(x, y);
                hand.drag = (!hand.pressed && !hand.crossed && on_card(x, y)).then_some((mouse, POINT { x: area.left, y: area.top }));
            });
            SetCapture(window);
        }
        WM_LBUTTONUP => {
            let (x, y) = at(l);
            HAND.with_borrow_mut(|hand| {
                hand.clicked |= hand.pressed && on_button(x, y);
                hand.closed |= hand.crossed && on_cross(x, y);
                (hand.pressed, hand.crossed) = (false, false);
                hand.drag = None;
            });
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => HAND.with_borrow_mut(|hand| (hand.pressed, hand.crossed, hand.drag) = (false, false, None)),
        WM_CLOSE => HAND.with_borrow_mut(|hand| hand.closed = true),
        WM_DPICHANGED => HAND.with_borrow_mut(|hand| hand.scale = (w.0 & 0xffff) as f32 / 96.),
        _ => return DefWindowProcW(window, message, w, l),
    }
    LRESULT(0)
}

pub fn show(mode: Mode) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let updating = matches!(mode, Mode::Update);
        let (x, y, mut scale) = place(updating);
        HAND.with_borrow_mut(|hand| hand.scale = scale);
        let module = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(module, windows::core::PCWSTR(1 as _)).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: module, lpszClassName: w!("IridaneSetup"), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, ..Default::default() };
        if RegisterClassW(&class) == 0 {
            return Err(Error::last_os_error());
        }
        let side = (SIZE * scale).round() as i32;
        let caption = if updating { w!("Updating Iridane") } else { w!("Iridane Setup") };
        let window = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, class.lpszClassName, caption, WS_POPUP, x, y, side, side, None, None, module, None)?;
        let mut panel = Panel::new(scale);
        let mut surface = Surface::new(panel.side)?;
        let work = Arc::new(Work::default());
        if updating {
            begin(&mode, &work);
        }

        let removing = matches!(mode, Mode::Remove(_));
        let start = Instant::now();
        let mut last = start;
        let mut finished: Option<Instant> = None;
        let mut look = Look { button: 1., label: "Cancel", ..Default::default() };
        let mut opened: Option<(Instant, Option<u32>)> = None;
        let (mut opacity, mut shown, mut leaving) = (0_f32, false, false);
        loop {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let now = Instant::now();
            let step = (now - last).as_secs_f32().min(0.05);
            last = now;
            let (over, cross, clicked, closed, wanted) =
                HAND.with_borrow_mut(|hand| (hand.over, hand.cross, std::mem::take(&mut hand.clicked), std::mem::take(&mut hand.closed), hand.scale));
            if wanted != scale {
                scale = wanted;
                panel = Panel::new(scale);
                surface = Surface::new(panel.side)?;
            }
            let ease = |rate: f32| 1. - (-step * rate).exp();
            if updating && (clicked || closed) {
                let _ = work.stage.compare_exchange(WORKING, CANCELED, Relaxed, Relaxed);
            }
            let real = work.stage.load(Relaxed);
            let goal = if real == READY || real == CANCELED { 0. } else { f32::from_bits(work.done.load(Relaxed)).max(look.percent) };
            let pull = (goal - look.percent) * ease(5.);
            look.percent += pull.min(step * 0.9);
            if (goal - look.percent).abs() < 0.002 {
                look.percent = goal;
            }
            work.shown.store(look.percent.to_bits(), Relaxed);
            let stage = if real == DONE && look.percent < 1. { WORKING } else { real };
            if stage == DONE {
                finished.get_or_insert(now);
            }
            let ended = match stage {
                DONE => true,
                FAILED => finished.get_or_insert(now).elapsed() > Duration::from_millis(2500),
                CANCELED => look.percent == 0.,
                _ => false,
            };
            if updating && ended {
                let (since, app) = opened.get_or_insert_with(|| (now, install::launch()));
                leaving |= since.elapsed() > Duration::from_secs(12) || app.is_none_or(open);
            }
            if clicked && !leaving && !updating {
                match stage {
                    READY | FAILED => {
                        look.percent = 0.;
                        begin(&mode, &work);
                    }
                    DONE => {
                        if !removing {
                            install::launch();
                        }
                        leaving = true;
                    }
                    _ => {}
                }
            }
            leaving |= closed && stage != WORKING && !updating;
            if finished.is_some_and(|t| t.elapsed() > Duration::from_millis(700)) && !leaving && removing {
                leaving = true;
            }
            (look.title, look.note) = match (stage, &mode) {
                (READY, _) => ("Iridane", Some(env!("CARGO_PKG_VERSION"))),
                (WORKING, Mode::Install) => ("Installing...", None),
                (CANCELED, _) => ("Canceling...", None),
                (FAILED, Mode::Update) => ("Update failed", Some("Your version was kept")),
                (_, Mode::Update) => ("Updating...", None),
                (WORKING, Mode::Remove(_)) => ("Removing...", None),
                (DONE, Mode::Remove(_)) => ("Removed", None),
                (DONE, _) => ("Installed", None),
                _ => ("Setup failed", Some("Nothing is lost")),
            };
            if stage != WORKING && !updating {
                look.label = match (stage, removing) {
                    (READY, false) => "Install",
                    (READY, true) => "Remove",
                    (DONE, false) => "Open",
                    (DONE, true) => "Close",
                    _ => "Try again",
                };
            }
            let closable = !updating && stage != WORKING && (stage != DONE || matches!(mode, Mode::Install));
            let offered = closable || updating && stage == WORKING;
            look.time = start.elapsed().as_secs_f32();
            look.hover += (f32::from(over) - look.hover) * ease(18.);
            look.button += (f32::from(offered) - look.button) * ease(12.);
            for (value, goal) in [(&mut look.cross, f32::from(cross)), (&mut look.close, f32::from(closable))] {
                *value += (goal - *value) * ease(16.);
                if (goal - *value).abs() < 0.01 {
                    *value = goal;
                }
            }
            opacity = (opacity + step / if leaving { -0.18 } else { 0.16 }).clamp(0., 1.);
            if leaving && opacity == 0. {
                break;
            }
            panel.draw(&look);
            surface.present(window, &panel.pixels, opacity * opacity * (3. - 2. * opacity));
            if !shown {
                shown = true;
                let _ = ShowWindow(window, SW_SHOW);
                let _ = SetForegroundWindow(window);
                let _ = AllowSetForegroundWindow(ASFW_ANY);
            }
            while now.elapsed() < Duration::from_millis(7) {
                let before = Instant::now();
                if DwmFlush().is_err() || before.elapsed() < Duration::from_micros(500) {
                    std::thread::sleep(Duration::from_millis(4));
                }
            }
        }
        let _ = DestroyWindow(window);
    }
    Ok(())
}

#[test]
fn the_window_opens_where_the_app_was() {
    assert_eq!(last_center(r#"{"x":-1785.0,"y": 128,"width":1600.0,"height":1000.0,"maximized":false}"#), Some((-985., 628.)));
    assert_eq!(last_center("{}"), None);
}
