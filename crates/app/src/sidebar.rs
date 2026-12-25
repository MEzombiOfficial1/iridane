use crate::glass::{slider, switch};
use crate::look::small;
use crate::motion::{entrance, mix, phase, Animated};
use crate::{icons, App, Page};
use eframe::egui::*;
use lights::config::{Action, Config, Profile};

const PAGES: [(Page, &str, &str); 7] = [
    (Page::Lights, "Lightbulb", "Lights"),
    (Page::Layout, "LayoutGrid", "Layout"),
    (Page::Sync, "AudioLines", "Sync"),
    (Page::Automation, "Clock", "Automation"),
    (Page::Temps, "Thermometer", "Temps"),
    (Page::Devices, "Plug", "Devices"),
    (Page::Settings, "Settings2", "Settings"),
];

fn free(config: &Config, wanted: &str) -> String {
    let taken = |name: &str| config.profiles.iter().any(|p| p.name == name);
    if !taken(wanted) {
        return wanted.into();
    }
    (2..).map(|n| format!("{wanted} {n}")).find(|name| !taken(name)).unwrap()
}

impl App {
    fn entry(&self, ui: &mut Ui, key: impl std::hash::Hash, icon: &str, name: &str, on: bool) -> Response {
        let (rect, response) = ui.push_id(key, |ui| ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click())).inner;
        let c = self.colors;
        let t = phase(ui.ctx(), ("entry", response.id), on);
        if t > 0. {
            ui.painter().rect_filled(rect, 9, c.hover.gamma_multiply(t));
        }
        let response = response.animated(ui);
        let color = mix(c.dim, c.fg, t.max(f32::from(response.hovered())));
        icons::paint(ui.painter(), icon, rect.left_center() + vec2(18., 0.), 16., color);
        let room = rect.with_max_x(rect.right() - 32.).intersect(ui.clip_rect());
        ui.painter().with_clip_rect(room).text(rect.left_center() + vec2(36., 0.), Align2::LEFT_CENTER, name, FontId::proportional(14.), color);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        response
    }

    pub fn show_sidebar(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.spacing_mut().item_spacing.y = 2.;
        ui.add_space(4.);
        for (page, icon, name) in PAGES {
            if self.entry(ui, name, icon, name, self.page == page).clicked() {
                self.page = page;
                self.picker = None;
                self.capture = None;
            }
        }
        ui.add_space(14.);
        ui.horizontal(|ui| {
            ui.add_space(8.);
            ui.label(small("Profiles", c));
        });
        ui.add_space(2.);
        let room = ui.available_height() - 104.;
        ScrollArea::vertical().auto_shrink([false, false]).max_height(room).show(ui, |ui| self.profiles(ui));
        ui.horizontal(|ui| {
            ui.set_max_width(198.);
            ui.add_space(8.);
            ui.label(small("Lights", c));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if switch(ui, self.config.on, "Lights") {
                    self.config.on = !self.config.on;
                }
            });
        });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.add_space(8.);
            ui.label(small("Brightness", c));
        });
        ui.horizontal(|ui| {
            ui.add_space(8.);
            let mut value = self.config.brightness as f64;
            if slider(ui, 190., &mut value, 0.0..=1.0, 0.01, "Brightness").changed() {
                self.config.brightness = value as f32;
            }
        });
    }

    fn profiles(&mut self, ui: &mut Ui) {
        let c = self.colors;
        let (mut pick, mut act): (Option<usize>, Option<(usize, &str)>) = (None, None);
        for at in 0..self.config.profiles.len() {
            if let Some((_, name)) = self.naming.as_mut().filter(|n| n.0 == at) {
                let field = ui.add(TextEdit::singleline(name).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)));
                if !field.lost_focus() {
                    field.request_focus();
                    continue;
                }
                let name = std::mem::take(name).trim().to_string();
                self.naming = None;
                if !name.is_empty() && name != self.config.profiles[at].name && !ui.input(|i| i.key_pressed(Key::Escape)) {
                    let name = free(&self.config, &name);
                    let old = std::mem::replace(&mut self.config.profiles[at].name, name.clone());
                    self.config.rules.iter_mut().filter(|r| r.profile == old).for_each(|r| r.profile = name.clone());
                    self.config.playlist.profiles.iter_mut().filter(|p| **p == old).for_each(|p| p.clone_from(&name));
                    for routine in &mut self.config.routines {
                        if routine.then == Action::Profile(old.clone()) {
                            routine.then = Action::Profile(name.clone());
                        }
                    }
                }
                continue;
            }
            let name = self.config.profiles[at].name.clone();
            let response = self.entry(ui, ("profile", at), "Layers3", &name, at == self.config.active);
            if at == self.status.active && self.status.active != self.config.active {
                ui.painter().circle_filled(response.rect.right_center() - vec2(14., 0.), 3.5, c.live);
            }
            if response.clicked() {
                pick = Some(at);
            }
            if response.double_clicked() {
                self.naming = Some((at, name));
            }
            response.context_menu(|ui| {
                entrance(ui);
                for name in ["Rename", "Duplicate", "Export", "Delete"] {
                    let ready = name != "Delete" || self.config.profiles.len() > 1;
                    if ui.add_enabled(ready, Button::new(name)).animated(ui).clicked() {
                        act = Some((at, name));
                        ui.close();
                    }
                }
            });
        }
        let add = self.entry(ui, "add", "Plus", "New profile", false);
        if add.clicked() {
            let name = free(&self.config, "Profile");
            self.config.profiles.push(Profile { name: name.clone(), ..self.config.profile().clone() });
            self.config.active = self.config.profiles.len() - 1;
            self.naming = Some((self.config.active, name));
        }
        add.context_menu(|ui| {
            if ui.button("Import").animated(ui).clicked() {
                ui.close();
                self.import();
            }
        });
        if let Some(at) = pick {
            self.config.active = at;
            self.selected.clear();
        }
        match act {
            Some((at, "Rename")) => self.naming = Some((at, self.config.profiles[at].name.clone())),
            Some((at, "Duplicate")) => {
                let source = self.config.profiles[at].clone();
                let name = free(&self.config, &source.name);
                self.config.profiles.insert(at + 1, Profile { name, ..source });
                self.config.active = at + 1;
            }
            Some((at, "Export")) => self.export(at),
            Some((at, "Delete")) => {
                let gone = self.config.profiles.remove(at);
                self.config.rules.retain(|r| r.profile != gone.name);
                self.config.playlist.profiles.retain(|p| *p != gone.name);
                self.config.routines.retain(|r| r.then != Action::Profile(gone.name.clone()));
                if self.config.active >= at && self.config.active > 0 {
                    self.config.active -= 1;
                }
            }
            _ => {}
        }
    }

    fn export(&mut self, at: usize) {
        let profile = &self.config.profiles[at];
        let Some(file) = rfd::FileDialog::new().add_filter("Profile", &["json"]).set_file_name(format!("{}.json", profile.name)).save_file() else { return };
        match serde_json::to_vec_pretty(profile).map_err(std::io::Error::from).and_then(|data| std::fs::write(file, data)) {
            Ok(()) => self.notice("Exported", false),
            Err(e) => self.notice(e.to_string(), true),
        }
    }

    fn import(&mut self) {
        let Some(file) = rfd::FileDialog::new().add_filter("Profile", &["json"]).pick_file() else { return };
        match std::fs::read(file).map_err(|e| e.to_string()).and_then(|data| serde_json::from_slice::<Profile>(&data).map_err(|e| e.to_string())) {
            Ok(mut profile) => {
                profile.name = free(&self.config, if profile.name.is_empty() { "Profile" } else { &profile.name });
                self.config.profiles.push(profile);
                self.config.active = self.config.profiles.len() - 1;
            }
            Err(e) => self.notice(e, true),
        }
    }
}
