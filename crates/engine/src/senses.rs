use crate::audio::{Hearing, Sound};
use crate::config::Sync;
use crate::effects::{Senses, HIGH, WIDE};
use crate::graphics::Graphics;
use crate::screen::{enrich, Screen};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const REST: Duration = Duration::from_millis(120);
const RETRY: Duration = Duration::from_millis(700);

#[derive(Default)]
struct Shared {
    look: AtomicBool,
    listen: AtomicBool,
    settings: Mutex<Sync>,
    screen: Mutex<Vec<[f32; 3]>>,
    hearing: Mutex<Hearing>,
    gauge: AtomicBool,
    graphics: Mutex<Option<(f32, f32)>>,
}

pub struct Sensors {
    shared: Arc<Shared>,
}

fn watch(shared: Arc<Shared>) {
    let mut open: Option<(usize, Screen)> = None;
    let mut cells = vec![[0.; 3]; WIDE * HIGH];
    loop {
        if !shared.look.load(Relaxed) {
            open = None;
            std::thread::sleep(REST);
            continue;
        }
        let settings = shared.settings.lock().unwrap().clone();
        if open.as_ref().is_none_or(|(monitor, _)| *monitor != settings.monitor) {
            drop(open.take());
            open = Screen::open(settings.monitor).ok().map(|s| (settings.monitor, s));
        }
        let Some((_, screen)) = &mut open else {
            std::thread::sleep(RETRY);
            continue;
        };
        match screen.read(Duration::from_millis(100), &mut cells) {
            Ok(true) => {
                *shared.screen.lock().unwrap() = cells.iter().map(|c| enrich(*c, settings.saturation)).collect();
                std::thread::sleep(Duration::from_millis(16));
            }
            Ok(false) => {}
            Err(_) => {
                open = None;
                std::thread::sleep(RETRY);
            }
        }
    }
}

fn hear(shared: Arc<Shared>) {
    let mut open: Option<(Sound, u32)> = None;
    loop {
        if !shared.listen.load(Relaxed) {
            open = None;
            std::thread::sleep(REST);
            continue;
        }
        let gain = shared.settings.lock().unwrap().gain;
        match &mut open {
            Some((sound, age)) => {
                let heard = sound.listen(gain);
                *age += 1;
                match heard {
                    Ok(heard) if *age < 6000 || heard.level > 0.01 => *shared.hearing.lock().unwrap() = heard,
                    _ => open = None,
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            None => {
                open = Sound::open().ok().map(|s| (s, 0));
                if open.is_none() {
                    std::thread::sleep(RETRY);
                }
            }
        }
    }
}

fn measure(shared: Arc<Shared>) {
    let mut open = None;
    loop {
        if shared.gauge.load(Relaxed) {
            if open.is_none() {
                open = Some(Graphics::open());
            }
            *shared.graphics.lock().unwrap() = open.as_ref().unwrap().as_ref().and_then(Graphics::read);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn pull(speed: f32, dt: f32) -> f32 {
    1. - (-speed * dt).exp()
}

impl Sensors {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        for task in [watch, hear, measure] {
            let shared = shared.clone();
            std::thread::spawn(move || task(shared));
        }
        Self { shared }
    }

    pub fn need(&self, look: bool, listen: bool, settings: &Sync) {
        self.shared.look.store(look, Relaxed);
        self.shared.listen.store(listen, Relaxed);
        let mut held = self.shared.settings.lock().unwrap();
        if *held != *settings {
            *held = settings.clone();
        }
    }

    pub fn gauge(&self, on: bool) {
        self.shared.gauge.store(on, Relaxed);
    }

    pub fn feel(&self, senses: &mut Senses, settings: &Sync, dt: f32) {
        if self.shared.look.load(Relaxed) {
            let k = pull(3. + (1. - settings.screen_smooth) * 37., dt);
            for (cell, wanted) in senses.screen.iter_mut().zip(self.shared.screen.lock().unwrap().iter()) {
                (0..3).for_each(|c| cell[c] += (wanted[c] - cell[c]) * k);
            }
        }
        let (usage, heat) = self.shared.graphics.lock().unwrap().unwrap_or_default();
        let ease = pull(3., dt);
        senses.graphics += (usage - senses.graphics) * ease;
        senses.heat += (heat - senses.heat) * ease;
        let heard = if self.shared.listen.load(Relaxed) { *self.shared.hearing.lock().unwrap() } else { Hearing::default() };
        let (rise, drop) = (pull(45., dt), pull(4. + (1. - settings.music_smooth) * 16., dt));
        let follow = |value: &mut f32, wanted: f32| *value += (wanted - *value) * if wanted > *value { rise } else { drop };
        senses.bands.iter_mut().zip(heard.bands).for_each(|(value, wanted)| follow(value, wanted));
        follow(&mut senses.level, heard.level);
        follow(&mut senses.bass, heard.bass);
    }
}
