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
}

impl Default for Look {
    fn default() -> Self {
        Self { effect: Effect::Rainbow, colors: Effect::Rainbow.palette(), speed: 0.4, size: 0.5, brightness: 1., reverse: false, linked: true }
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Header {
    pub parts: Vec<Part>,
    pub order: Order,
}

impl Default for Header {
    fn default() -> Self {
        Self { parts: vec![Part { kind: PartKind::Strip, leds: 40 }], order: Order::Rgb }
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
}

impl Default for Interface {
    fn default() -> Self {
        Self { theme: "dark".into(), accent: None, scale: 1., fps: 0, reduced: false, sound: false, volume: 0.5, tray: true, updates: true }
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
    pub sync: Sync,
    pub games: Games,
    pub rules: Vec<Rule>,
    pub openrgb: Bridge,
    pub wled: Vec<String>,
    pub interface: Interface,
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
            sync: Sync::default(),
            games: Games::default(),
            rules: vec![],
            openrgb: Bridge::default(),
            wled: vec![],
            interface: Interface::default(),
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
        config.headers.insert("a|0".into(), Header { parts: vec![Part { kind: PartKind::Fan, leds: 8 }; 3], order: Order::Grb });
        config.save(&folder).unwrap();
        assert_eq!(Config::load(&folder), config);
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
