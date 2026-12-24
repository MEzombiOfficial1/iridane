use crate::draw::{band, between, color};
use crate::glass::{button, segmented, slider, switch, Kind};
use crate::look::{card, row, small, title};
use crate::{icons, App};
use eframe::egui::*;
use lights::config::Rule;
use lights::effects::{Effect, HIGH, WIDE};
use lights::system;

impl App {
    fn begin(&mut self, ui: &mut Ui, name: &str, effect: Effect) {
        let on = self.uses(effect);
        ui.horizontal(|ui| {
            title(ui, name);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if on {
                    ui.label(RichText::new("On").size(13.).color(self.colors.live));
                } else if button(ui, "Use", Kind::Main).clicked() {
                    self.use_effect(effect);
                }
            });
        });
        ui.add_space(4.);
    }

    pub fn sync(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.label(RichText::new("Sync").size(24.));
        card(ui, c, |ui| {
            self.begin(ui, "Screen", Effect::Screen);
            if self.uses(Effect::Screen) {
                self.picture(ui);
            }
            if self.monitors > 1 {
                let count = self.monitors.min(5);
                let names: Vec<String> = (1..=count).map(|n| n.to_string()).collect();
                row(ui, "Monitor", |ui| {
                    if let Some(at) = segmented(ui, self.config.sync.monitor.min(count - 1), &names.iter().map(String::as_str).collect::<Vec<_>>(), "Monitor") {
                        self.config.sync.monitor = at;
                    }
                });
            }
            let sync = &mut self.config.sync;
            range(ui, "Saturation", &mut sync.saturation, 0.0..=2.5);
            range(ui, "Smoothness", &mut sync.screen_smooth, 0.0..=1.0);
        });
        card(ui, c, |ui| {
            self.begin(ui, "Music", Effect::Spectrum);
            if [Effect::Spectrum, Effect::Beat, Effect::Meter].iter().any(|e| self.uses(*e)) {
                self.bars(ui);
            }
            let sync = &mut self.config.sync;
            range(ui, "Sensitivity", &mut sync.gain, 0.2..=3.0);
            range(ui, "Smoothness ", &mut sync.music_smooth, 0.0..=1.0);
        });
        card(ui, c, |ui| {
            title(ui, "Games");
            ui.add_space(4.);
            let found = self.status.installed;
            let games = &mut self.config.games;
            for (name, on, known) in [("Counter-Strike 2", &mut games.counter_strike, found[0]), ("Dota 2", &mut games.dota, found[1]), ("League of Legends", &mut games.league, true)] {
                row(ui, name, |ui| {
                    if switch(ui, *on, name) {
                        *on = !*on;
                    }
                    if *on && !known {
                        ui.label(small("Not installed", c));
                    }
                });
            }
        });
        card(ui, c, |ui| self.rules(ui));
    }

    fn picture(&self, ui: &mut Ui) {
        let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.), Sense::hover());
        let r = Rect::from_center_size(space.center(), vec2(214., 120.));
        let mut mesh = Mesh::default();
        for y in 0..HIGH {
            for x in 0..WIDE {
                let [red, green, blue] = self.senses.screen[y * WIDE + x].map(|c| (c * 255.) as u8);
                let part = vec2(x as f32 / (WIDE - 1) as f32, y as f32 / (HIGH - 1) as f32);
                mesh.colored_vertex(r.min + part * r.size(), Color32::from_rgb(red, green, blue));
            }
        }
        for y in 0..HIGH as u32 - 1 {
            for x in 0..WIDE as u32 - 1 {
                let at = y * WIDE as u32 + x;
                mesh.add_triangle(at, at + 1, at + WIDE as u32);
                mesh.add_triangle(at + 1, at + WIDE as u32 + 1, at + WIDE as u32);
            }
        }
        ui.painter().add(Shape::mesh(mesh));
        ui.painter().rect_stroke(r.expand(5.), 9, Stroke::new(5_f32, self.colors.card()), StrokeKind::Inside);
        ui.painter().rect_stroke(r.expand(1.), 6, Stroke::new(2_f32, self.colors.edge), StrokeKind::Outside);
    }

    fn bars(&self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.), Sense::hover());
        let palette = Effect::Spectrum.palette();
        let count = self.senses.bands.len();
        let step = r.width() / count as f32;
        for (i, value) in self.senses.bands.iter().enumerate() {
            let high = 6. + (r.height() - 14.) * value;
            let bar = Rect::from_min_max(pos2(r.min.x + step * i as f32 + 2.5, r.max.y - 6. - high), pos2(r.min.x + step * (i + 1) as f32 - 2.5, r.max.y - 6.));
            let tint = color(between(&palette, i as f32 / (count - 1) as f32, false));
            band(ui.painter(), bar, 5., |_| tint.gamma_multiply(0.35 + 0.65 * value));
        }
    }

    fn rules(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.horizontal(|ui| {
            title(ui, "Profile per program");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Add", |ui| {
                    crate::motion::entrance(ui);
                    ui.set_min_width(200.);
                    let id = Id::new("programs");
                    let list = ui.data(|d| d.get_temp::<Vec<String>>(id)).unwrap_or_else(|| {
                        let mut list: Vec<String> = system::windows();
                        list.sort();
                        list.dedup();
                        list
                    });
                    ui.data_mut(|d| d.insert_temp(id, list.clone()));
                    let mut picked = None;
                    ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                        for program in list.iter().filter(|p| !self.config.rules.iter().any(|r| r.program == **p)) {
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
                    if let Some(program) = picked {
                        self.config.rules.push(Rule { program, profile: self.config.profile().name.clone() });
                        ui.data_mut(|d| d.remove::<Vec<String>>(id));
                        ui.close();
                    }
                });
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

fn range(ui: &mut Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f64>) {
    row(ui, name.trim_end(), |ui| {
        let mut now = *value as f64;
        if slider(ui, 170., &mut now, range, 0.01, name).changed() {
            *value = now as f32;
        }
    });
}
