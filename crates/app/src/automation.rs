use crate::glass::switch;
use crate::look::{card, row, title};
use crate::{icons, App};
use eframe::egui::*;
use lights::config::{Action, Routine, Rule, Trigger};
use lights::system;

const TRIGGERS: [&str; 9] = ["Hotkey", "Time", "Program opened", "Program closed", "Idle", "Back from idle", "PC locked", "PC unlocked", "PC woke up"];
const ACTIONS: [&str; 8] = ["Profile", "Next profile", "Previous profile", "Switch lights", "Lights on", "Lights off", "Brightness", "Open program"];

fn trigger(at: usize) -> Trigger {
    match at {
        0 => Trigger::Hotkey { mods: 0, key: 0 },
        1 => Trigger::Time(20 * 60),
        2 => Trigger::Opened(String::new()),
        3 => Trigger::Closed(String::new()),
        4 => Trigger::Idle(10),
        5 => Trigger::Back,
        6 => Trigger::Locked,
        7 => Trigger::Unlocked,
        _ => Trigger::Woke,
    }
}

fn trigger_index(trigger: &Trigger) -> usize {
    match trigger {
        Trigger::Hotkey { .. } => 0,
        Trigger::Time(_) => 1,
        Trigger::Opened(_) => 2,
        Trigger::Closed(_) => 3,
        Trigger::Idle(_) => 4,
        Trigger::Back => 5,
        Trigger::Locked => 6,
        Trigger::Unlocked => 7,
        Trigger::Woke => 8,
    }
}

fn action(at: usize, profile: &str) -> Action {
    match at {
        0 => Action::Profile(profile.into()),
        1 => Action::Next,
        2 => Action::Previous,
        3 => Action::Toggle,
        4 => Action::On,
        5 => Action::Off,
        6 => Action::Brightness(50),
        _ => Action::Open(String::new()),
    }
}

fn action_index(action: &Action) -> usize {
    match action {
        Action::Profile(_) => 0,
        Action::Next => 1,
        Action::Previous => 2,
        Action::Toggle => 3,
        Action::On => 4,
        Action::Off => 5,
        Action::Brightness(_) => 6,
        Action::Open(_) => 7,
    }
}

const EXTRA: [(Key, u32, &str); 11] = [
    (Key::Space, 0x20, "Space"),
    (Key::PageUp, 0x21, "Page Up"),
    (Key::PageDown, 0x22, "Page Down"),
    (Key::End, 0x23, "End"),
    (Key::Home, 0x24, "Home"),
    (Key::ArrowLeft, 0x25, "Left"),
    (Key::ArrowUp, 0x26, "Up"),
    (Key::ArrowRight, 0x27, "Right"),
    (Key::ArrowDown, 0x28, "Down"),
    (Key::Insert, 0x2d, "Insert"),
    (Key::Delete, 0x2e, "Delete"),
];

fn code(key: Key) -> Option<u32> {
    let name = key.name();
    match name.as_bytes() {
        [one] if one.is_ascii_alphanumeric() => Some(one.to_ascii_uppercase() as u32),
        [b'F', rest @ ..] if !rest.is_empty() => name[1..].parse::<u32>().ok().filter(|n| (1..=24).contains(n)).map(|n| 0x6f + n),
        _ => EXTRA.iter().find(|e| e.0 == key).map(|e| e.1),
    }
}

fn keys(mods: u32, key: u32) -> String {
    let mut text = String::new();
    for (bit, name) in [(2, "Ctrl + "), (1, "Alt + "), (4, "Shift + ")] {
        if mods & bit != 0 {
            text += name;
        }
    }
    text + &match key {
        0x30..=0x39 | 0x41..=0x5a => (key as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", key - 0x6f),
        _ => EXTRA.iter().find(|e| e.1 == key).map_or(String::new(), |e| e.2.into()),
    }
}

fn choice(ui: &mut Ui, salt: &str, now: usize, names: &[&str]) -> Option<usize> {
    let mut at = now;
    ComboBox::from_id_salt(salt).selected_text(names[now]).width(150.).show_ui(ui, |ui| {
        for (i, name) in names.iter().enumerate() {
            ui.selectable_value(&mut at, i, *name);
        }
    });
    (at != now).then_some(at)
}

fn profile_box(ui: &mut Ui, salt: &str, name: &mut String, names: &[String]) {
    ComboBox::from_id_salt(salt).selected_text(name.as_str()).width(150.).show_ui(ui, |ui| {
        for each in names {
            ui.selectable_value(name, each.clone(), each);
        }
    });
}

impl App {
    pub fn automation(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.label(RichText::new("Automation").size(24.));
        card(ui, c, |ui| self.routines(ui));
        card(ui, c, |ui| self.playlist(ui));
        card(ui, c, |ui| {
            title(ui, "Lights off");
            let rest = &mut self.config.rest;
            row(ui, "When idle", |ui| {
                if switch(ui, rest.idle, "When idle") {
                    rest.idle = !rest.idle;
                }
                if rest.idle {
                    ui.add(DragValue::new(&mut rest.minutes).range(1..=240).speed(0.1).suffix(" min"));
                }
            });
            for (name, on) in [("When the PC is locked", &mut rest.locked), ("When the screen turns off", &mut rest.display), ("When the PC turns off", &mut rest.shutdown)] {
                row(ui, name, |ui| {
                    if switch(ui, *on, name) {
                        *on = !*on;
                    }
                });
            }
        });
        card(ui, c, |ui| self.rules(ui));
    }

    fn names(&self) -> Vec<String> {
        self.config.profiles.iter().map(|p| p.name.clone()).collect()
    }

    fn playlist(&mut self, ui: &mut Ui) {
        let c = self.colors;
        let names = self.names();
        let list = &mut self.config.playlist;
        ui.horizontal(|ui| {
            title(ui, "Playlist");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if switch(ui, list.on, "Playlist") {
                    list.on = !list.on;
                }
            });
        });
        if !list.on {
            return;
        }
        ui.add_space(4.);
        row(ui, "Change every", |ui| {
            ui.add(DragValue::new(&mut list.minutes).range(1..=1440).speed(0.1).suffix(" min"));
        });
        row(ui, "Shuffle", |ui| {
            if switch(ui, list.shuffle, "Shuffle") {
                list.shuffle = !list.shuffle;
            }
        });
        ui.horizontal_wrapped(|ui| {
            for name in &names {
                let on = list.profiles.contains(name);
                let text = RichText::new(name).color(if on { c.fg } else { c.dim });
                if ui.add(Button::new(text).fill(if on { c.hover } else { Color32::TRANSPARENT }).stroke(Stroke::new(1_f32, if on { c.accent } else { c.edge }))).clicked() {
                    crate::sound::click();
                    if on {
                        list.profiles.retain(|p| p != name);
                    } else {
                        list.profiles.push(name.clone());
                    }
                }
            }
        });
    }

    fn programs(&self, ui: &mut Ui, label: &str) -> Option<String> {
        let mut picked = None;
        ui.menu_button(label, |ui| {
            crate::motion::entrance(ui);
            ui.set_min_width(200.);
            let id = Id::new("programs");
            let (since, list) = ui.data(|d| d.get_temp::<(f64, Vec<String>)>(id)).unwrap_or_default();
            let now = ui.input(|i| i.time);
            let list = if list.is_empty() || now - since > 5. {
                let mut list = system::windows();
                list.sort();
                list.dedup();
                ui.data_mut(|d| d.insert_temp(id, (now, list.clone())));
                list
            } else {
                list
            };
            ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                for program in &list {
                    if ui.button(program).clicked() {
                        picked = Some(program.clone());
                    }
                }
            });
            ui.separator();
            if ui.button("Browse").clicked() {
                picked = rfd::FileDialog::new().add_filter("Program", &["exe"]).pick_file().and_then(|f| f.file_name().map(|n| n.to_string_lossy().to_lowercase()));
                ui.close();
            }
            if picked.is_some() {
                ui.close();
            }
        });
        picked
    }

    fn routines(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.horizontal(|ui| {
            title(ui, "Routines");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icons::button(ui, "Plus", "Add", 15., c.fg).clicked() {
                    self.config.routines.push(Routine { on: true, when: trigger(0), then: Action::Next });
                    self.capture = Some(self.config.routines.len() - 1);
                }
            });
        });
        let names = self.names();
        let refused = self.desk.refused();
        let mut list = std::mem::take(&mut self.config.routines);
        let mut gone = None;
        for (at, routine) in list.iter_mut().enumerate() {
            ui.add_space(4.);
            ui.push_id(("routine", at), |ui| {
                Frame::new().fill(c.bg).corner_radius(10).inner_margin(12).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(kind) = choice(ui, "when", trigger_index(&routine.when), &TRIGGERS) {
                            routine.when = trigger(kind);
                            self.capture = (kind == 0).then_some(at);
                        }
                        self.trigger_field(ui, at, &mut routine.when, &refused);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::button(ui, "X", "Remove", 14., c.dim).clicked() {
                                gone = Some(at);
                            }
                            if switch(ui, routine.on, "Routine") {
                                routine.on = !routine.on;
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        if let Some(kind) = choice(ui, "then", action_index(&routine.then), &ACTIONS) {
                            routine.then = action(kind, &names[0]);
                        }
                        match &mut routine.then {
                            Action::Profile(name) => profile_box(ui, "profile", name, &names),
                            Action::Brightness(level) => {
                                ui.add(DragValue::new(level).range(0..=100).speed(0.3).suffix("%"));
                            }
                            Action::Open(path) => {
                                let shown = std::path::Path::new(path).file_name().map_or("Choose".into(), |n| n.to_string_lossy());
                                if ui.button(shown).clicked() {
                                    if let Some(file) = rfd::FileDialog::new().pick_file() {
                                        *path = file.to_string_lossy().into_owned();
                                    }
                                }
                            }
                            _ => {}
                        }
                    });
                });
            });
        }
        if let Some(at) = gone {
            list.remove(at);
            self.capture = None;
        }
        self.config.routines = list;
    }

    fn trigger_field(&mut self, ui: &mut Ui, at: usize, when: &mut Trigger, refused: &[(u32, u32)]) {
        let c = self.colors;
        match when {
            Trigger::Hotkey { mods, key } => {
                let waiting = self.capture == Some(at);
                let text = if waiting { "Press keys".into() } else if *key == 0 { "None".into() } else { keys(*mods, *key) };
                let tint = if waiting { c.accent } else if refused.contains(&(*mods, *key)) { c.red } else { c.fg };
                if ui.button(RichText::new(text).color(tint)).clicked() {
                    self.capture = if waiting { None } else { Some(at) };
                }
                if !waiting {
                    return;
                }
                let pressed = ui.input(|i| {
                    i.events.iter().find_map(|e| match e {
                        Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                        _ => None,
                    })
                });
                let Some((pressed, held)) = pressed else { return };
                if pressed == Key::Escape {
                    self.capture = None;
                } else if let Some(found) = code(pressed) {
                    let bits = u32::from(held.alt) | u32::from(held.ctrl) << 1 | u32::from(held.shift) << 2;
                    if bits & 3 != 0 || (0x70..=0x87).contains(&found) {
                        (*mods, *key) = (bits, found);
                        self.capture = None;
                    }
                }
            }
            Trigger::Time(minutes) => {
                let (mut hour, mut minute) = (*minutes / 60, *minutes % 60);
                ui.spacing_mut().item_spacing.x = 4.;
                let two = |n: f64, _: std::ops::RangeInclusive<usize>| format!("{n:02.0}");
                ui.add(DragValue::new(&mut hour).range(0..=23).speed(0.08).custom_formatter(two));
                ui.label(":");
                ui.add(DragValue::new(&mut minute).range(0..=59).speed(0.15).custom_formatter(two));
                *minutes = hour * 60 + minute;
            }
            Trigger::Opened(name) | Trigger::Closed(name) => {
                let label = if name.is_empty() { "Choose" } else { name.as_str() }.to_string();
                if let Some(program) = self.programs(ui, &label) {
                    *name = program;
                }
            }
            Trigger::Idle(minutes) => {
                ui.add(DragValue::new(minutes).range(1..=240).speed(0.1).suffix(" min"));
            }
            _ => {}
        }
    }

    fn rules(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.horizontal(|ui| {
            title(ui, "Profile per program");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(program) = self.programs(ui, "Add") {
                    if !self.config.rules.iter().any(|r| r.program == program) {
                        self.config.rules.push(Rule { program, profile: self.config.profile().name.clone() });
                    }
                }
            });
        });
        let names: Vec<String> = self.config.profiles.iter().map(|p| p.name.clone()).collect();
        let mut gone = None;
        for (at, rule) in self.config.rules.iter_mut().enumerate() {
            ui.push_id(at, |ui| {
                row(ui, &rule.program, |ui| {
                    if icons::button(ui, "X", "Remove", 14., c.dim).clicked() {
                        gone = Some(at);
                    }
                    ComboBox::from_id_salt("profile").selected_text(&rule.profile).width(150.).show_ui(ui, |ui| {
                        for name in &names {
                            ui.selectable_value(&mut rule.profile, name.clone(), name);
                        }
                    });
                });
            });
        }
        if let Some(at) = gone {
            self.config.rules.remove(at);
        }
    }
}

#[test]
fn hotkeys_are_named_and_coded() {
    assert_eq!((code(Key::A), code(Key::Num7), code(Key::F1), code(Key::F12), code(Key::Home), code(Key::Comma)), (Some(0x41), Some(0x37), Some(0x70), Some(0x7b), Some(0x24), None));
    assert_eq!(keys(3, 0x4c), "Ctrl + Alt + L");
    assert_eq!(keys(4, 0x7b), "Shift + F12");
}

#[test]
fn lists_match_their_kinds() {
    assert!((0..TRIGGERS.len()).all(|i| trigger_index(&trigger(i)) == i));
    assert!((0..ACTIONS.len()).all(|i| action_index(&action(i, "A")) == i));
}
