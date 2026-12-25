use crate::device::{Order, Rgb};
use crate::effects::Effect;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub effect: Effect,
    pub colors: Vec<Rgb>,
    pub speed: f32,
    pub size: f32,
    pub brightness: f32,
    pub reverse: bool,
    pub linked: bool,
    #[serde(skip_serializing_if = "zero")]
    pub angle: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pixels: Vec<Rgb>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

fn zero(value: &f32) -> bool {
    *value == 0.
}

impl Default for Look {
    fn default() -> Self {
        Self { effect: Effect::Rainbow, colors: Effect::Rainbow.palette(), speed: 0.4, size: 0.5, brightness: 1., reverse: false, linked: true, angle: 0., pixels: vec![], file: String::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartKind {
    Fan,
    Cooler,
    Strip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub kind: PartKind,
    pub leds: usize,
    #[serde(default)]
    pub turn: usize,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub order: Option<Order>,
}

impl Part {
    pub fn new(kind: PartKind, leds: usize) -> Self {
        Self { kind, leds, turn: 0, flip: false, order: None }
    }

    pub fn wire(&self, led: usize, count: usize) -> usize {
        let at = if self.kind == PartKind::Strip { led } else { (led + self.turn) % count };
        if self.flip { count - 1 - at } else { at }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Header {
    pub parts: Vec<Part>,
    pub order: Order,
    pub shift: u8,
}

impl Default for Header {
    fn default() -> Self {
        Self { parts: vec![Part::new(PartKind::Strip, 40)], order: Order::Rgb, shift: 0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub base: Look,
    pub own: BTreeMap<String, Look>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sync {
    pub monitor: usize,
    pub saturation: f32,
    pub screen_smooth: f32,
    pub gain: f32,
    pub music_smooth: f32,
}

impl Default for Sync {
    fn default() -> Self {
        Self { monitor: 0, saturation: 1.3, screen_smooth: 0.5, gain: 1., music_smooth: 0.5 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub counter_strike: bool,
    pub dota: bool,
    pub league: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub program: String,
    pub profile: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub level: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self { red: 1., green: 1., blue: 1., level: 1. }
    }
}

impl Tune {
    pub fn apply(&self, c: Rgb) -> Rgb {
        let part = |v: u8, by: f32| (v as f32 * by * self.level).round().clamp(0., 255.) as u8;
        Rgb(part(c.0, self.red), part(c.1, self.green), part(c.2, self.blue))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub turn: f32,
}

impl Default for Place {
    fn default() -> Self {
        Self { x: 0., y: 0., scale: 1., turn: 0. }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub on: bool,
    pub places: BTreeMap<String, Place>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub on: bool,
    pub shuffle: bool,
    pub minutes: u32,
    pub profiles: Vec<String>,
}

impl Default for Playlist {
    fn default() -> Self {
        Self { on: false, shuffle: false, minutes: 10, profiles: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rest {
    pub idle: bool,
    pub minutes: u32,
    pub locked: bool,
    pub display: bool,
    pub shutdown: bool,
}

impl Default for Rest {
    fn default() -> Self {
        Self { idle: false, minutes: 10, locked: false, display: true, shutdown: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Trigger {
    Hotkey { mods: u32, key: u32 },
    Time(u32),
    Opened(String),
    Closed(String),
    Idle(u32),
    Back,
    Locked,
    Unlocked,
    Woke,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Profile(String),
    Next,
    Previous,
    Toggle,
    On,
    Off,
    Brightness(u32),
    Open(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Routine {
    pub on: bool,
    pub when: Trigger,
    pub then: Action,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bridge {
    pub on: bool,
    pub address: String,
}

impl Default for Bridge {
    fn default() -> Self {
        Self { on: false, address: "127.0.0.1:6742".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub theme: String,
    pub accent: Option<Rgb>,
    pub scale: f32,
    pub fps: u32,
    pub reduced: bool,
    pub sound: bool,
    pub volume: f32,
    pub tray: bool,
    pub updates: bool,
    pub calm: bool,
    pub placed: bool,
}

impl Default for Interface {
    fn default() -> Self {
        Self { theme: "dark".into(), accent: None, scale: 1., fps: 0, reduced: false, sound: false, volume: 0.5, tray: true, updates: true, calm: true, placed: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub on: bool,
    pub brightness: f32,
    pub rate: u32,
    pub active: usize,
    pub profiles: Vec<Profile>,
    pub headers: BTreeMap<String, Header>,
    pub hidden: BTreeSet<String>,
    pub off: BTreeSet<String>,
    pub sync: Sync,
    pub games: Games,
    pub rules: Vec<Rule>,
    pub openrgb: Bridge,
    pub wled: Vec<String>,
    pub interface: Interface,
    pub presets: Vec<Preset>,
    pub names: BTreeMap<String, String>,
    pub tunes: BTreeMap<String, Tune>,
    pub layout: Layout,
    pub playlist: Playlist,
    pub rest: Rest,
    pub routines: Vec<Routine>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            on: true,
            brightness: 1.,
            rate: 60,
            active: 0,
            profiles: vec![Profile { name: "Main".into(), ..Default::default() }],
            headers: BTreeMap::new(),
            hidden: BTreeSet::new(),
            off: BTreeSet::new(),
            sync: Sync::default(),
            games: Games::default(),
            rules: vec![],
            openrgb: Bridge::default(),
            wled: vec![],
            interface: Interface::default(),
            presets: vec![],
            names: BTreeMap::new(),
            tunes: BTreeMap::new(),
            layout: Layout::default(),
            playlist: Playlist::default(),
            rest: Rest::default(),
            routines: vec![],
        }
    }
}

pub fn folder() -> PathBuf {
    match std::env::var_os("IRIDANE_DATA") {
        Some(path) => path.into(),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("iridane"),
    }
}

impl Config {
    fn repaired(mut self) -> Self {
        if self.profiles.is_empty() {
            self.profiles = Self::default().profiles;
        }
        self.active = self.active.min(self.profiles.len() - 1);
        self.rate = self.rate.clamp(10, 120);
        self.brightness = self.brightness.clamp(0., 1.);
        self.interface.scale = self.interface.scale.clamp(0.75, 1.5);
        for profile in &mut self.profiles {
            for look in profile.own.values_mut().chain([&mut profile.base]) {
                if look.colors.is_empty() {
                    look.colors = look.effect.palette();
                }
            }
        }
        self
    }

    pub fn load(folder: &Path) -> Self {
        let file = folder.join("settings.json");
        let Ok(data) = std::fs::read(&file) else { return Self::default() };
        match serde_json::from_slice::<Self>(&data) {
            Ok(config) => config.repaired(),
            Err(_) => {
                let _ = std::fs::rename(&file, folder.join("settings.broken.json"));
                Self::default()
            }
        }
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let fresh = folder.join("settings.new");
        let mut file = std::fs::File::create(&fresh)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(fresh, folder.join("settings.json"))
    }

    pub fn step(&mut self, by: isize) {
        self.active = (self.active as isize + by).rem_euclid(self.profiles.len() as isize) as usize;
    }

    pub fn perform(&mut self, action: &Action) {
        match action {
            Action::Profile(name) => self.active = self.profiles.iter().position(|p| p.name.eq_ignore_ascii_case(name)).unwrap_or(self.active),
            Action::Next => self.step(1),
            Action::Previous => self.step(-1),
            Action::Toggle => self.on = !self.on,
            Action::On => self.on = true,
            Action::Off => self.on = false,
            Action::Brightness(percent) => self.brightness = (*percent).min(100) as f32 / 100.,
            Action::Open(_) => {}
        }
    }

    pub fn profile(&self) -> &Profile {
        &self.profiles[self.active]
    }

    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.active]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("iridane-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn settings_come_back_as_saved() {
        let folder = place("saved");
        let mut config = Config::default();
        config.profile_mut().own.insert("a|0|1".into(), Look { effect: Effect::Comet, ..Default::default() });
        config.headers.insert("a|0".into(), Header { parts: vec![Part { turn: 2, flip: true, ..Part::new(PartKind::Fan, 8) }; 3], order: Order::Grb, shift: 2 });
        config.save(&folder).unwrap();
        assert_eq!(Config::load(&folder), config);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn wiring_covers_every_led_once() {
        for kind in [PartKind::Fan, PartKind::Strip] {
            for (turn, flip) in [(0, false), (3, false), (0, true), (5, true), (11, true)] {
                let part = Part { turn, flip, ..Part::new(kind, 8) };
                let mut seen: Vec<usize> = (0..8).map(|i| part.wire(i, 8)).collect();
                seen.sort();
                assert_eq!(seen, (0..8).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn actions_change_what_they_name() {
        let mut config = Config { profiles: ["A", "B", "C"].map(|n| Profile { name: n.into(), ..Default::default() }).to_vec(), ..Default::default() };
        config.perform(&Action::Previous);
        assert_eq!(config.active, 2);
        config.perform(&Action::Profile("b".into()));
        config.perform(&Action::Profile("missing".into()));
        assert_eq!(config.active, 1);
        config.perform(&Action::Brightness(250));
        config.perform(&Action::Toggle);
        assert_eq!((config.brightness, config.on), (1., false));
    }

    #[test]
    fn settings_from_the_first_release_still_load() {
        let folder = place("old");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("settings.json"), r#"{"profiles":[{"name":"Main","base":{"effect":"Wave","colors":[[1,2,3]],"speed":0.4,"size":0.5,"brightness":1.0,"reverse":false,"linked":true},"own":{}}],"headers":{"a|0":{"parts":[{"kind":"Fan","leds":8}],"order":"Grb"}}}"#).unwrap();
        let config = Config::load(&folder);
        assert_eq!((config.profile().base.effect, config.headers["a|0"].parts[0]), (Effect::Wave, Part::new(PartKind::Fan, 8)));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn broken_settings_are_set_aside() {
        let folder = place("broken");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("settings.json"), "{ nope").unwrap();
        assert_eq!(Config::load(&folder), Config::default());
        assert!(folder.join("settings.broken.json").exists());
        std::fs::write(folder.join("settings.json"), r#"{"profiles":[],"active":7,"rate":9000}"#).unwrap();
        let config = Config::load(&folder);
        assert_eq!((config.profiles.len(), config.active, config.rate), (1, 0, 120));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
