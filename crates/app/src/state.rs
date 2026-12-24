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
    tray: AtomicIsize,
}

impl Desk {
    pub fn new(config: Config, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self { engine: Engine::start(config.clone(), wake), config: Mutex::new(config), outside: AtomicBool::new(false), unsaved: Mutex::new(None), tray: AtomicIsize::new(0) }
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

    pub fn quit(&self) -> ! {
        self.leave();
        std::process::exit(0)
    }
}
