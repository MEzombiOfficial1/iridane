use crate::state::Desk;
use lights::config::{Action, Config, Trigger};
use lights::system;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};

const AWAY: Duration = Duration::from_secs(60);

pub struct Butler {
    desk: Arc<Desk>,
    window: isize,
    keys: Vec<(u32, u32)>,
    minute: u32,
    idle: Duration,
    locked: bool,
    dark: bool,
    resting: bool,
    names: Option<HashSet<String>>,
    turned: Instant,
    active: usize,
}

fn next(config: &Config, chance: usize) -> Option<usize> {
    let list = &config.playlist;
    let pool: Vec<usize> = (0..config.profiles.len()).filter(|i| list.profiles.is_empty() || list.profiles.contains(&config.profiles[*i].name)).collect();
    let others: Vec<usize> = pool.iter().copied().filter(|i| *i != config.active).collect();
    if others.is_empty() {
        None
    } else if list.shuffle {
        Some(others[chance % others.len()])
    } else {
        pool.iter().copied().find(|i| *i > config.active).or(pool.first().copied())
    }
}

impl Butler {
    pub fn new(desk: Arc<Desk>, window: isize) -> Self {
        let active = desk.config().active;
        Self { desk, window, keys: vec![], minute: system::clock().0, idle: Duration::ZERO, locked: false, dark: false, resting: false, names: None, turned: Instant::now(), active }
    }

    fn fire(&self, config: &Config, wanted: impl Fn(&Trigger) -> bool) {
        for routine in config.routines.iter().filter(|r| r.on && wanted(&r.when)) {
            match &routine.then {
                Action::Open(path) if !path.is_empty() => {
                    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
                }
                action => self.desk.change(|c| c.perform(action)),
            }
        }
    }

    fn bind(&mut self, config: &Config) {
        let mut wanted: Vec<(u32, u32)> = vec![];
        for routine in config.routines.iter().filter(|r| r.on) {
            if let Trigger::Hotkey { mods, key } = routine.when {
                if key != 0 && !wanted.contains(&(mods, key)) {
                    wanted.push((mods, key));
                }
            }
        }
        if wanted == self.keys {
            return;
        }
        let window = HWND(self.window as *mut _);
        let mut refused = vec![];
        unsafe {
            (0..self.keys.len()).for_each(|id| drop(UnregisterHotKey(window, id as i32)));
            for (id, (mods, key)) in wanted.iter().enumerate() {
                if RegisterHotKey(window, id as i32, HOT_KEY_MODIFIERS(*mods) | MOD_NOREPEAT, *key).is_err() {
                    refused.push((*mods, *key));
                }
            }
        }
        self.desk.refuse(refused);
        self.keys = wanted;
    }

    pub fn hotkey(&self, id: usize) {
        if let Some((mods, key)) = self.keys.get(id).copied() {
            self.fire(&self.desk.config(), |t| *t == Trigger::Hotkey { mods, key });
        }
    }

    pub fn lock(&mut self, on: bool) {
        self.locked = on;
        self.fire(&self.desk.config(), |t| *t == if on { Trigger::Locked } else { Trigger::Unlocked });
        self.tick();
    }

    pub fn screen(&mut self, on: bool) {
        self.dark = !on;
        self.tick();
    }

    pub fn woke(&self) {
        self.fire(&self.desk.config(), |t| *t == Trigger::Woke);
    }

    pub fn tick(&mut self) {
        let config = self.desk.config();
        self.bind(&config);
        let minute = system::clock().0;
        if minute != self.minute {
            self.minute = minute;
            self.fire(&config, |t| *t == Trigger::Time(minute));
        }
        let (was, idle) = (std::mem::replace(&mut self.idle, system::idle()), system::idle());
        let after = |minutes: u32| Duration::from_secs(minutes as u64 * 60);
        self.fire(&config, |t| match t {
            Trigger::Idle(minutes) => was < after(*minutes) && idle >= after(*minutes),
            Trigger::Back => was >= AWAY && idle < was,
            _ => false,
        });
        self.programs(&config);
        let resting = config.rest.idle && idle >= after(config.rest.minutes) || config.rest.locked && self.locked || config.rest.display && self.dark;
        if resting != self.resting {
            self.resting = resting;
            self.desk.engine.rest(resting);
        }
        if config.active != self.active || !config.playlist.on {
            (self.active, self.turned) = (config.active, Instant::now());
        } else if self.turned.elapsed() >= after(config.playlist.minutes.max(1)) {
            self.turned = Instant::now();
            if let Some(at) = next(&config, self.turned.elapsed().subsec_nanos() as usize ^ minute as usize ^ system::idle().as_millis() as usize) {
                self.active = at;
                self.desk.change(|c| c.active = at.min(c.profiles.len() - 1));
            }
        }
    }

    fn programs(&mut self, config: &Config) {
        if !config.routines.iter().any(|r| r.on && matches!(r.when, Trigger::Opened(_) | Trigger::Closed(_))) {
            self.names = None;
            return;
        }
        let now: HashSet<String> = system::programs().into_iter().map(|(_, name)| name).collect();
        let Some(was) = self.names.replace(now) else { return };
        let now = self.names.as_ref().unwrap();
        self.fire(config, |t| match t {
            Trigger::Opened(name) => now.contains(name) && !was.contains(name),
            Trigger::Closed(name) => was.contains(name) && !now.contains(name),
            _ => false,
        });
    }
}

#[test]
fn a_playlist_goes_around() {
    use lights::config::{Playlist, Profile};
    let mut config = Config { profiles: ["A", "B", "C"].map(|n| Profile { name: n.into(), ..Default::default() }).to_vec(), ..Default::default() };
    assert_eq!(next(&config, 0), Some(1));
    config.active = 2;
    assert_eq!(next(&config, 0), Some(0));
    config.playlist = Playlist { shuffle: true, profiles: vec!["B".into(), "C".into()], ..Default::default() };
    assert!((0..5).all(|n| next(&config, n) == Some(1)));
    config.playlist.profiles = vec!["C".into()];
    assert_eq!(next(&config, 3), None);
}
