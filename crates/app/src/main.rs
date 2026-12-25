#![cfg_attr(not(test), windows_subsystem = "windows")]

mod automation;
mod beat;
mod bounds;
mod butler;
mod chrome;
mod devices;
mod drag;
mod draw;
mod glass;
mod icon_data;
mod icons;
mod instance;
mod lights_page;
mod layout;
mod look;
mod monitors;
mod motion;
mod pace;
mod picker;
mod settings;
mod sidebar;
mod sound;
mod state;
mod sync;
mod temps;
mod tray;
mod updates;

use eframe::egui::*;
use lights::config::{folder, Config, Look};
use lights::effects::{Family, Senses};
use lights::engine::Status;
use lights::plan::{plan, Device, Target};
use lights::Rgb;
use look::Colors;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use state::Desk;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Lights,
    Layout,
    Sync,
    Automation,
    Temps,
    Devices,
    Settings,
}

struct Toast {
    text: String,
    failed: bool,
    until: f64,
}

pub struct App {
    desk: Arc<Desk>,
    config: Config,
    settled: Config,
    status: Status,
    devices: Arc<Vec<Device>>,
    senses: Senses,
    targets: Vec<Target>,
    planned: Option<(Config, usize)>,
    selected: BTreeSet<String>,
    family: Family,
    saved: bool,
    search: String,
    brush: usize,
    capture: Option<usize>,
    picker: Option<picker::Picker>,
    naming: Option<(usize, String)>,
    address: String,
    monitors: monitors::Monitors,
    starts: bool,
    page: Page,
    sidebar: bool,
    colors: Colors,
    light: bool,
    toast: Option<Toast>,
    fresh: updates::Fresh,
    focused: bool,
    bounds: bounds::Bounds,
    pace: pace::Pace,
    window: isize,
    hide: bool,
    quiet: u8,
    closing: bool,
    spin: f32,
    buffer: Vec<Rgb>,
    temps: temps::Temps,
}

impl App {
    fn new(cc: &eframe::CreationContext, guard: &instance::Guard, quiet: bool) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        look::fonts(ctx);
        let window = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
            _ => 0,
        };
        drag::smooth(window);
        beat::watch(window);
        guard.listen(window);
        let mut config = Config::load(&folder());
        if !config.interface.placed && lights::system::installed() {
            config.interface.placed = lights::system::starts() || lights::system::start_with_windows(true).is_ok();
            let _ = config.save(&folder());
        }
        let waker = ctx.clone();
        let desk = Arc::new(Desk::new(config.clone(), move || waker.request_repaint()));
        tray::start(desk.clone(), window);
        if quiet {
            cloak(window, true);
        }
        let mut app = Self {
            status: desk.engine.status(),
            devices: desk.engine.devices(),
            senses: Senses::default(),
            targets: vec![],
            planned: None,
            selected: BTreeSet::new(),
            family: Family::Motion,
            saved: false,
            search: String::new(),
            brush: 0,
            capture: None,
            picker: None,
            naming: None,
            address: String::new(),
            monitors: Default::default(),
            starts: lights::system::starts(),
            page: Page::Lights,
            sidebar: true,
            colors: Colors::new(config.interface.theme == "light"),
            light: false,
            toast: None,
            fresh: Default::default(),
            focused: true,
            bounds: Default::default(),
            pace: Default::default(),
            window,
            hide: false,
            quiet: if quiet { 2 } else { 0 },
            closing: false,
            spin: 0.,
            buffer: vec![],
            temps: temps::Temps::start(ctx.clone()),
            settled: config.clone(),
            config,
            desk,
        };
        app.family = app.config.profile().base.effect.family();
        let (desk, waker) = (app.desk.clone(), ctx.clone());
        std::thread::spawn(move || desk.updates.run(|| desk.config().interface.updates, || waker.request_repaint()));
        app
    }

    pub fn notice(&mut self, text: impl Into<String>, failed: bool) {
        self.toast = Some(Toast { text: text.into(), failed, until: 0. });
    }

    fn install(&mut self, file: &std::path::Path) {
        self.bounds.save();
        match updates::launch(file, false) {
            Ok(()) => self.desk.quit(false),
            Err(e) => self.notice(e.to_string(), true),
        }
    }

    fn shown(&self) -> Look {
        let profile = self.config.profile();
        self.selected.iter().next().and_then(|key| profile.own.get(key)).unwrap_or(&profile.base).clone()
    }

    fn edit(&mut self, change: impl Fn(&mut Look)) {
        let profile = self.config.profile_mut();
        if self.selected.is_empty() {
            change(&mut profile.base);
            profile.own.values_mut().for_each(change);
            return;
        }
        for key in &self.selected {
            change(profile.own.entry(key.clone()).or_insert_with(|| profile.base.clone()));
        }
    }

    fn arrange(&mut self) {
        let active = self.status.active.min(self.config.profiles.len() - 1);
        let mark = self.devices.as_ptr() as usize ^ active ^ self.devices.len() << 48;
        if self.planned.as_ref().is_none_or(|(config, at)| *at != mark || *config != self.config) {
            self.targets = plan(&self.config, &self.config.profiles[active], &self.devices);
            self.planned = Some((self.config.clone(), mark));
            self.selected.retain(|key| self.targets.iter().any(|t| t.key == *key));
        }
    }

    fn poll(&mut self) {
        if let Some(config) = self.desk.news() {
            self.settled = config.clone();
            self.config = config;
        }
        self.fresh = self.desk.updates.state();
        self.status = self.desk.engine.status();
        self.devices = self.desk.engine.devices();
        self.senses = self.desk.engine.senses();
        self.arrange();
        self.desk.gauge(self.page == Page::Sync);
        self.temps.watch(self.page == Page::Temps && !self.pace.unseen(self.focused, self.window));
    }

    fn show_toast(&mut self, ctx: &Context) {
        let Some(toast) = &mut self.toast else { return };
        let now = ctx.input(|i| i.time);
        if toast.until == 0. {
            toast.until = now + if toast.failed { 8. } else { 4. };
        }
        let left = toast.until - now;
        let c = self.colors;
        let shown = Area::new(Id::new("toast")).order(Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(0., -46.)).show(ctx, |ui| {
            Frame::new().fill(c.hover).stroke(Stroke::new(1_f32, c.edge)).corner_radius(12).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.set_max_width(560.);
                ui.label(RichText::new(&toast.text).color(if toast.failed { c.red } else { c.fg }));
            });
        });
        if left <= 0. || shown.response.interact(Sense::click()).clicked() {
            self.toast = None;
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
    }

    fn frame(&mut self, ctx: &Context) {
        self.poll();
        self.bounds.follow(ctx);
        let interface = self.config.interface.clone();
        sound::level(if interface.sound { interface.volume as f64 } else { 0. });
        self.light = match interface.theme.as_str() {
            "light" => true,
            "dark" => false,
            _ => ctx.system_theme() == Some(Theme::Light),
        };
        self.colors = Colors::animated(ctx, self.light);
        if let Some(accent) = interface.accent {
            self.colors.accent = draw::color(accent);
        }
        look::apply(ctx, self.colors, self.light, interface.reduced);
        if (ctx.zoom_factor() - interface.scale).abs() > 0.001 {
            ctx.set_zoom_factor(interface.scale);
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let radius = if maximized { 0 } else { 13 };
        CentralPanel::default().frame(Frame::new().fill(self.colors.bar).corner_radius(radius).inner_margin(4)).show(ctx, |ui| self.chrome(ui, maximized));
        self.show_picker(ctx);
        self.show_toast(ctx);
        if !maximized {
            chrome::resize(ctx);
        }
        glass::menus(ctx, self.colors.bar, self.light);
        if self.config != self.settled {
            self.settled = self.config.clone();
            self.desk.put(&self.config);
            ctx.request_repaint();
        }
        if let Some(wait) = self.desk.settle(false) {
            ctx.request_repaint_after(wait);
        }
        let alive = match self.page {
            Page::Lights | Page::Layout => true,
            Page::Sync => self.status.game.is_some() || self.targets.iter().any(|t| t.look.effect.family() == Family::Live),
            _ => false,
        };
        let small = ctx.input(|i| i.viewport().minimized == Some(true));
        let unseen = small || !cfg!(feature = "trace") && self.pace.unseen(self.focused, self.window);
        if unseen {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if alive && !interface.reduced {
            ctx.request_repaint();
        } else if alive || self.page == Page::Sync {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

impl eframe::App for App {
    #[cfg(feature = "trace")]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        rehearse(ctx, input);
    }

    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.closing {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.config.interface.tray {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide = true;
            } else {
                self.closing = true;
                return;
            }
        }
        if self.quiet > 0 {
            self.quiet -= 1;
            self.hide = self.quiet == 0;
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.hide) {
            self.bounds.save();
            self.desk.settle(true);
            unsafe {
                let _ = ShowWindow(HWND(self.window as *mut _), SW_HIDE);
            }
            cloak(self.window, false);
        }
        let focused = pace::front(self.window);
        if focused && !self.focused && self.config.interface.updates {
            self.desk.updates.nudge();
        }
        self.focused = focused;
        let lock = self.config.interface.fps as f64;
        let quiet = !focused && !cfg!(feature = "trace");
        self.pace.follow(ctx, if quiet { if lock > 0. { lock.min(30.) } else { 30. } } else { lock }, self.config.interface.calm, self.window);
        #[cfg(feature = "trace")]
        let begun = std::time::Instant::now();
        self.frame(ctx);
        #[cfg(feature = "trace")]
        measure(ctx, begun.elapsed().as_secs_f64());
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.bounds.save();
        self.desk.leave();
        self.desk.apply();
    }
}

fn cloak(window: isize, on: bool) {
    let on = BOOL::from(on);
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(window as *mut _), DWMWA_CLOAK, &raw const on as *const _, size_of::<BOOL>() as u32);
    }
}

#[cfg(feature = "trace")]
fn measure(ctx: &Context, work: f64) {
    thread_local!(static TIMES: std::cell::RefCell<(f64, u32, f64)> = Default::default());
    TIMES.with_borrow_mut(|(begun, frames, spent)| {
        let now = ctx.input(|i| i.time);
        *frames += 1;
        *spent += work;
        if now - *begun >= 1. {
            eprintln!("{:.0} fps, {:.2} ms", *frames as f64 / (now - *begun), *spent / *frames as f64 * 1000.);
            (*begun, *frames, *spent) = (now, 0, 0.);
        }
    });
}

#[cfg(feature = "trace")]
fn rehearse(ctx: &Context, input: &mut RawInput) {
    thread_local!(static DONE: std::cell::Cell<(usize, Pos2)> = Default::default());
    let Ok(plan) = std::env::var("IRIDANE_ACTS") else { return };
    let now = input.time.unwrap_or(0.) as f32;
    input.events.retain(|e| !matches!(e, Event::PointerGone | Event::PointerMoved(_)));
    let (mut done, mut at) = DONE.get();
    for step in plan.split(';').skip(done) {
        let part: Vec<&str> = step.split(' ').collect();
        let number = |n: usize| part.get(n).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.);
        ctx.request_repaint();
        if now < number(0) {
            break;
        }
        done += 1;
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        input.events.push(match part[1] {
            "wheel" => Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0., number(2)), modifiers: Modifiers::NONE },
            "down" => button(true),
            "up" => button(false),
            _ => {
                at = pos2(number(2), number(3));
                Event::PointerMoved(at)
            }
        });
        if part[1] != "wheel" {
            break;
        }
    }
    DONE.set((done, at));
}

fn main() -> eframe::Result {
    let Some(guard) = instance::claim(&folder()) else { return Ok(()) };
    let quiet = std::env::args().any(|a| a == "--quiet");
    let mut viewport = bounds::restore(ViewportBuilder::default());
    if cfg!(feature = "trace") && std::env::var_os("IRIDANE_SHOWN").is_none() {
        viewport = viewport.with_position([-6000., 100.]).with_active(false);
    }
    let icon = IconData { width: 64, height: 64, rgba: include_bytes!("../assets/icon.rgba").to_vec() };
    let options = eframe::NativeOptions {
        viewport: viewport.with_icon(icon).with_min_inner_size([860., 600.]).with_decorations(false).with_transparent(true).with_has_shadow(false).with_visible(!quiet),
        vsync: false,
        ..Default::default()
    };
    beat::run("Iridane", options, Box::new(move |cc| Ok(Box::new(App::new(cc, &guard, quiet)))))
}
