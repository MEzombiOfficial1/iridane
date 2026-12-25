use crate::audio::{Hearing, Sound};
use crate::config::Sync;
use crate::effects::Senses;
use crate::eye::{Eye, Sight};
use crate::graphics::Graphics;
use crate::screen::Screen;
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
    sight: Mutex<Sight>,
    hearing: Mutex<Hearing>,
    gauge: AtomicBool,
    graphics: Mutex<Option<(f32, f32)>>,
}

pub struct Sensors {
    shared: Arc<Shared>,
}

fn watch(shared: Arc<Shared>) {
    let mut open: Option<(usize, Screen, Eye)> = None;
    loop {
        if !shared.look.load(Relaxed) {
            open = None;
            std::thread::sleep(REST);
            continue;
        }
        let settings = shared.settings.lock().unwrap().clone();
        if open.as_ref().is_none_or(|(monitor, ..)| *monitor != settings.monitor) {
            drop(open.take());
            open = Screen::open(settings.monitor).ok().map(|s| (settings.monitor, s, Eye::default()));
        }
        let Some((_, screen, eye)) = &mut open else {
            std::thread::sleep(RETRY);
            continue;
        };
        match screen.read(Duration::from_millis(100)) {
            Ok(true) => {
                let sight = eye.see(&screen.pixels, screen.size.0, screen.size.1, settings.saturation);
                *shared.sight.lock().unwrap() = sight;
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
            let base = 2.5 + (1. - settings.screen_smooth) * 20.;
            let ease = |now: &mut [f32; 3], wanted: &[f32; 3], speed: f32| {
                let gap = (0..3).map(|c| (wanted[c] - now[c]).abs()).fold(0., f32::max);
                let k = pull(speed * (0.4 + gap * 3.), dt);
                (0..3).for_each(|c| now[c] += (wanted[c] - now[c]) * k);
            };
            let sight = self.shared.sight.lock().unwrap();
            senses.screen.iter_mut().zip(&sight.cells).for_each(|(now, wanted)| ease(now, wanted, base));
            for (now, wanted) in senses.tones.iter_mut().zip(&sight.tones) {
                if wanted.share > 0. {
                    if now.share < 0.004 {
                        now.color = wanted.color;
                    }
                    ease(&mut now.color, &wanted.color, base * 0.7);
                }
                now.share += (wanted.share - now.share) * pull(base * 0.5, dt);
            }
            ease(&mut senses.mood, &sight.mood, base * 0.7);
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
