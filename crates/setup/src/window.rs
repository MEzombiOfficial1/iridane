use crate::install;
use crate::panel::{on_button, on_card, on_cross, Look, Panel, SIZE};
use std::cell::RefCell;
use std::io::{Error, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE as Extent, WPARAM};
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

#[derive(Default)]
struct Work {
    done: AtomicU32,
    stage: AtomicU8,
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

fn begin(mode: &Mode, work: &Arc<Work>) {
    work.done.store(0, Relaxed);
    work.stage.store(WORKING, Relaxed);
    let state = work.clone();
    let task: Box<dyn FnOnce(&dyn Fn(f32)) -> Result<()> + Send> = match mode {
        Mode::Remove(folder) => {
            let folder = folder.clone();
            Box::new(move |progress| install::uninstall(&folder, progress))
        }
        Mode::Update => Box::new(|progress| install::install(true, progress)),
        Mode::Install => Box::new(|progress| install::install(false, progress)),
    };
    std::thread::spawn(move || {
        let result = task(&|part| state.done.store(part.to_bits(), Relaxed));
        state.stage.store(if result.is_ok() { DONE } else { FAILED }, Relaxed);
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
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let (area, mut scale) = screen(cursor);
        HAND.with_borrow_mut(|hand| hand.scale = scale);
        let module = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(module, windows::core::PCWSTR(1 as _)).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: module, lpszClassName: w!("IridaneSetup"), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, ..Default::default() };
        if RegisterClassW(&class) == 0 {
            return Err(Error::last_os_error());
        }
        let side = (SIZE * scale).round() as i32;
        let (x, y) = ((area.left + area.right - side) / 2, (area.top + area.bottom - side) / 2);
        let window = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, class.lpszClassName, w!("Iridane Setup"), WS_POPUP, x, y, side, side, None, None, module, None)?;
        let mut panel = Panel::new(scale);
        let mut surface = Surface::new(panel.side)?;
        let work = Arc::new(Work::default());
        if matches!(mode, Mode::Update) {
            begin(&mode, &work);
        }

        let removing = matches!(mode, Mode::Remove(_));
        let start = Instant::now();
        let mut last = start;
        let mut finished: Option<Instant> = None;
        let mut look = Look { button: f32::from(!matches!(mode, Mode::Update)), ..Default::default() };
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
            let real = work.stage.load(Relaxed);
            let goal = if real == READY { 0. } else { f32::from_bits(work.done.load(Relaxed)).max(look.percent) };
            let pull = (goal - look.percent) * ease(5.);
            look.percent += pull.min(step * 0.9);
            if (goal - look.percent).abs() < 0.002 {
                look.percent = goal;
            }
            let stage = if real == DONE && look.percent < 1. { WORKING } else { real };
            if stage == DONE {
                finished.get_or_insert(now);
            }
            if clicked && !leaving {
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
            leaving |= closed && stage != WORKING;
            if finished.is_some_and(|t| t.elapsed() > Duration::from_millis(700)) && !leaving && !matches!(mode, Mode::Install) {
                if !removing {
                    install::launch();
                }
                leaving = true;
            }
            (look.title, look.note) = match (stage, &mode) {
                (READY, _) => ("Iridane", Some(env!("CARGO_PKG_VERSION"))),
                (WORKING, Mode::Install) => ("Installing...", None),
                (WORKING, Mode::Update) => ("Updating...", None),
                (WORKING, Mode::Remove(_)) => ("Removing...", None),
                (DONE, Mode::Remove(_)) => ("Removed", None),
                (DONE, _) => ("Installed", None),
                _ => ("Setup failed", Some("Nothing is lost")),
            };
            if stage != WORKING {
                look.label = match (stage, removing) {
                    (READY, false) => "Install",
                    (READY, true) => "Remove",
                    (DONE, false) => "Open",
                    (DONE, true) => "Close",
                    _ => "Try again",
                };
            }
            let offered = stage != WORKING && (stage != DONE || matches!(mode, Mode::Install));
            look.time = start.elapsed().as_secs_f32();
            look.hover += (f32::from(over) - look.hover) * ease(18.);
            look.button += (f32::from(offered) - look.button) * ease(12.);
            for (value, goal) in [(&mut look.cross, f32::from(cross)), (&mut look.close, f32::from(offered))] {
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
