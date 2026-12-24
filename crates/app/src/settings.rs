use crate::glass::{button, segmented, slider, switch, Kind};
use crate::look::{card, row, small, title};
use crate::updates::Fresh;
use crate::App;
use eframe::egui::*;
use lights::system;
use lights::Rgb;

const RATES: [u32; 12] = [0, 30, 60, 75, 90, 120, 144, 165, 180, 240, 300, 360];
const THEMES: [&str; 3] = ["dark", "light", "system"];
const REFRESH: [u32; 4] = [30, 60, 90, 120];
const SOURCE: &str = "https://github.com/MEzombiOfficial1/iridane";

fn flag(ui: &mut Ui, name: &str, on: &mut bool) {
    row(ui, name, |ui| {
        if switch(ui, *on, name) {
            *on = !*on;
        }
    });
}

fn rate(fps: u32) -> String {
    if fps == 0 { "Unlocked".into() } else { fps.to_string() }
}

impl App {
    pub fn settings(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.label(RichText::new("Settings").size(24.));
        card(ui, c, |ui| {
            title(ui, "Look");
            let look = &mut self.config.interface;
            row(ui, "Theme", |ui| {
                let now = THEMES.iter().position(|t| *t == look.theme).unwrap_or(0);
                if let Some(at) = segmented(ui, now, &["Dark", "Light", "System"], "Theme") {
                    look.theme = THEMES[at].into();
                }
            });
            row(ui, "Accent color", |ui| {
                let now = look.accent.unwrap_or(Rgb(c.accent.r(), c.accent.g(), c.accent.b()));
                let mut parts = [now.0, now.1, now.2];
                if ui.color_edit_button_srgb(&mut parts).changed() {
                    look.accent = Some(Rgb(parts[0], parts[1], parts[2]));
                }
                if look.accent.is_some() && button(ui, "Automatic", Kind::Plain).clicked() {
                    look.accent = None;
                }
            });
            row(ui, "Interface size", |ui| {
                let id = Id::new("scale");
                let mut value = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(look.scale as f64);
                let field = slider(ui, 150., &mut value, 0.75..=1.5, 0.05, "Interface size");
                ui.label(small(format!("{value:.2}"), c));
                if field.dragged() {
                    ui.data_mut(|d| d.insert_temp(id, value));
                }
                if field.drag_stopped() || field.changed() && !field.dragged() {
                    ui.data_mut(|d| d.remove::<f64>(id));
                    look.scale = value as f32;
                }
            });
            row(ui, "FPS lock", |ui| {
                ComboBox::from_id_salt("fps").selected_text(rate(look.fps)).width(150.).show_ui(ui, |ui| {
                    for fps in RATES {
                        ui.selectable_value(&mut look.fps, fps, rate(fps));
                    }
                });
            });
            if look.fps > 0 {
                row(ui, "Your own number", |ui| {
                    let id = Id::new("fps number");
                    let mut value = ui.data(|d| d.get_temp::<u32>(id)).unwrap_or(look.fps);
                    let field = ui.add(DragValue::new(&mut value).range(10..=1000));
                    if field.dragged() || field.has_focus() {
                        ui.data_mut(|d| d.insert_temp(id, value));
                    }
                    if field.drag_stopped() || field.lost_focus() {
                        ui.data_mut(|d| d.remove::<u32>(id));
                        look.fps = value;
                    }
                });
            }
            flag(ui, "Save power when idle", &mut look.calm);
            flag(ui, "Reduced motion", &mut look.reduced);
            flag(ui, "Click sounds", &mut look.sound);
            if look.sound {
                row(ui, "Volume", |ui| {
                    let mut value = look.volume as f64;
                    if slider(ui, 150., &mut value, 0.0..=1.0, 0.05, "Volume").changed() {
                        look.volume = value as f32;
                    }
                });
            }
        });
        card(ui, c, |ui| {
            title(ui, "Lights");
            row(ui, "Refresh rate", |ui| {
                let now = REFRESH.iter().position(|r| *r >= self.config.rate).unwrap_or(3);
                if let Some(at) = segmented(ui, now, &["30", "60", "90", "120"], "Refresh rate") {
                    self.config.rate = REFRESH[at];
                }
            });
        });
        card(ui, c, |ui| {
            title(ui, "Windows");
            let was = self.starts;
            flag(ui, "Start with Windows", &mut self.starts);
            if self.starts != was {
                if let Err(e) = system::start_with_windows(self.starts) {
                    self.starts = was;
                    self.notice(e.message(), true);
                }
            }
            flag(ui, "Keep running in the tray", &mut self.config.interface.tray);
        });
        card(ui, c, |ui| {
            title(ui, "Updates");
            flag(ui, "Update automatically", &mut self.config.interface.updates);
            row(ui, &self.fresh.text(), |ui| {
                match self.fresh.clone() {
                    Fresh::Ready(_, file) => {
                        if button(ui, "Restart to update", Kind::Plain).clicked() {
                            self.install(&file);
                        }
                    }
                    Fresh::Checking | Fresh::Loading(..) => {}
                    _ => {
                        if button(ui, "Check now", Kind::Plain).clicked() {
                            self.desk.updates.ask();
                        }
                    }
                }
                if button(ui, "Release notes", Kind::Plain).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(format!("{SOURCE}/releases")));
                }
                if button(ui, "Source code", Kind::Plain).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(SOURCE));
                }
            });
        });
    }
}
