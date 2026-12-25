use crate::updates::{launch, Fresh, Updates};
use lights::config::{folder, Config};
use lights::Engine;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SETTLE: Duration = Duration::from_millis(500);

pub struct Desk {
    pub engine: Engine,
    config: Mutex<Config>,
    outside: AtomicBool,
    unsaved: Mutex<Option<Instant>>,
    pub updates: Updates,
    tray: AtomicIsize,
    gauging: AtomicBool,
    refused: Mutex<Vec<(u32, u32)>>,
}

impl Desk {
    pub fn new(config: Config, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self { engine: Engine::start(config.clone(), wake), config: Mutex::new(config), outside: AtomicBool::new(false), unsaved: Mutex::new(None), updates: Updates::default(), tray: AtomicIsize::new(0), gauging: AtomicBool::new(false), refused: Mutex::default() }
    }

    pub fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }

    pub fn change(&self, edit: impl FnOnce(&mut Config)) {
        let mut config = self.config.lock().unwrap();
        edit(&mut config);
        self.engine.set(&config);
        let _ = config.save(&folder());
        self.outside.store(true, Relaxed);
    }

    pub fn news(&self) -> Option<Config> {
        self.outside.swap(false, Relaxed).then(|| self.config())
    }

    pub fn put(&self, config: &Config) {
        self.config.lock().unwrap().clone_from(config);
        self.engine.set(config);
        *self.unsaved.lock().unwrap() = Some(Instant::now());
    }

    pub fn settle(&self, now: bool) -> Option<Duration> {
        let mut unsaved = self.unsaved.lock().unwrap();
        let age = unsaved.as_ref()?.elapsed();
        if now || age >= SETTLE {
            *unsaved = None;
            let _ = self.config().save(&folder());
            return None;
        }
        Some(SETTLE - age)
    }

    pub fn gauge(&self, on: bool) {
        if self.gauging.swap(on, Relaxed) != on {
            self.engine.gauge(on);
        }
    }

    pub fn dark(&self, on: bool) {
        if !on || self.config().rest.shutdown {
            self.engine.dark(on);
        }
    }

    pub fn refuse(&self, keys: Vec<(u32, u32)>) {
        *self.refused.lock().unwrap() = keys;
    }

    pub fn refused(&self) -> Vec<(u32, u32)> {
        self.refused.lock().unwrap().clone()
    }

    pub fn set_tray(&self, window: isize) {
        self.tray.store(window, Relaxed);
    }

    pub fn leave(&self) {
        self.settle(true);
        self.engine.stop();
        let tray = self.tray.swap(0, Relaxed);
        if tray != 0 {
            crate::tray::remove(tray);
        }
    }

    pub fn apply(&self) {
        if let (true, Fresh::Ready(_, file)) = (self.config().interface.updates, self.updates.state()) {
            let _ = launch(&file, true);
        }
    }

    pub fn quit(&self, apply: bool) -> ! {
        self.leave();
        if apply {
            self.apply();
        }
        std::process::exit(0)
    }
}
