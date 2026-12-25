use crate::drag;
use eframe::{AppCreator, EframeWinitApplication, NativeOptions, UserEvent};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_INTERNALPAINT};
use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

const LOST: Duration = Duration::from_millis(60);

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static RATE: AtomicU32 = AtomicU32::new(60);
static QUICK: AtomicU32 = AtomicU32::new(60);

pub fn watch(window: isize) {
    WINDOW.store(window, Relaxed);
}

pub fn set(rate: f64, quick: f64) {
    RATE.store(rate as u32, Relaxed);
    QUICK.store(quick as u32, Relaxed);
}

struct Gate {
    begun: Instant,
    stirred: bool,
    held: bool,
    asked: Option<Instant>,
}

impl Gate {
    fn due(&self, rate: u32, quick: u32) -> Instant {
        let rate = if self.stirred { rate.max(quick) } else { rate };
        self.begun + Duration::from_secs_f64(1. / rate.max(1) as f64)
    }

    fn pass(&mut self, now: Instant, due: Instant) -> bool {
        self.asked = None;
        self.held = now < due;
        if !self.held {
            let step = due - self.begun;
            self.begun = if now > due + step { now } else { due };
            self.stirred = false;
        }
        !self.held
    }
}

struct Beat<'a> {
    app: EframeWinitApplication<'a>,
    gate: Gate,
}

fn redraw() {
    let _ = unsafe { RedrawWindow(HWND(WINDOW.load(Relaxed) as *mut _), None, None, RDW_INTERNALPAINT) };
}

fn visible() -> bool {
    let window = WINDOW.load(Relaxed);
    window == 0 || unsafe { IsWindowVisible(HWND(window as *mut _)) }.as_bool()
}

impl Beat<'_> {
    fn due(&self) -> Instant {
        self.gate.due(RATE.load(Relaxed), QUICK.load(Relaxed))
    }

    fn settle(&mut self, events: &ActiveEventLoop) {
        if !visible() {
            (self.gate.held, self.gate.asked) = (false, None);
            if events.control_flow() == ControlFlow::Poll {
                events.set_control_flow(ControlFlow::Wait);
            }
            return;
        }
        if events.control_flow() == ControlFlow::Poll {
            self.gate.asked.get_or_insert_with(Instant::now);
        }
        let own = if self.gate.held { Some(self.due()) } else { self.gate.asked.map(|at| at + LOST) };
        match (own, events.control_flow()) {
            (Some(own), ControlFlow::WaitUntil(at)) => events.set_control_flow(ControlFlow::WaitUntil(own.min(at))),
            (Some(own), _) => events.set_control_flow(ControlFlow::WaitUntil(own)),
            _ => {}
        }
    }
}

impl ApplicationHandler<UserEvent> for Beat<'_> {
    fn new_events(&mut self, events: &ActiveEventLoop, cause: StartCause) {
        let now = Instant::now();
        if self.gate.held && now >= self.due() {
            self.gate.held = false;
            self.gate.asked = Some(now);
            redraw();
        } else if self.gate.asked.is_some_and(|at| now >= at + LOST) {
            self.gate.asked = Some(now);
            redraw();
        }
        self.app.new_events(events, cause);
        self.settle(events);
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        self.app.resumed(events);
        self.settle(events);
    }

    fn suspended(&mut self, events: &ActiveEventLoop) {
        self.app.suspended(events);
    }

    fn exiting(&mut self, events: &ActiveEventLoop) {
        self.app.exiting(events);
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: UserEvent) {
        self.app.user_event(events, event);
        self.settle(events);
    }

    fn device_event(&mut self, events: &ActiveEventLoop, device: DeviceId, event: DeviceEvent) {
        self.app.device_event(events, device, event);
        self.settle(events);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        if event == WindowEvent::RedrawRequested {
            let (now, due) = (Instant::now(), self.due());
            if self.gate.pass(now, due) || drag::held() {
                self.gate.held = false;
                self.app.window_event(events, window, event);
            }
        } else {
            self.gate.stirred = true;
            self.app.window_event(events, window, event);
        }
        self.settle(events);
    }
}

pub fn run(name: &str, options: NativeOptions, create: AppCreator<'_>) -> eframe::Result {
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    let app = eframe::create_native(name, options, create, &events);
    let gate = Gate { begun: Instant::now(), stirred: false, held: false, asked: None };
    events.run_app(&mut Beat { app, gate })?;
    Ok(())
}

#[test]
fn a_lock_keeps_its_average() {
    let start = Instant::now();
    let mut gate = Gate { begun: start, stirred: false, held: false, asked: None };
    let (mut now, mut drawn) = (start, 0);
    while now < start + Duration::from_secs(1) {
        let due = gate.due(144, 300);
        drawn += gate.pass(now, due) as u32;
        now += Duration::from_micros(300);
    }
    assert!((143..=144).contains(&drawn), "{drawn}");
}

#[test]
fn input_wakes_a_slow_pace() {
    let start = Instant::now();
    let mut gate = Gate { begun: start, stirred: false, held: false, asked: None };
    let soon = start + Duration::from_millis(5);
    let due = gate.due(30, 300);
    assert!(!gate.pass(soon, due) && gate.held);
    gate.stirred = true;
    let due = gate.due(30, 300);
    assert!(gate.pass(soon, due) && !gate.held);
}
