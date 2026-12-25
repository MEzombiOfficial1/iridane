use crate::draw::{band, between, color};
use crate::glass::{button, switch, Kind};
use crate::look::{card, row, small, title};
use crate::monitors::range;
use crate::App;
use eframe::egui::*;
use lights::effects::Effect;

impl App {
    fn begin(&mut self, ui: &mut Ui, name: &str, effect: Effect) {
        let on = self.targets.iter().any(|t| t.look.effect == effect || effect.sees() && t.look.effect.sees() || effect.hears() && t.look.effect.hears());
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
            let live = self.targets.iter().any(|t| t.look.effect.sees());
            self.monitors(ui, 150., live);
            if live {
                self.tones(ui);
            }
            let sync = &mut self.config.sync;
            range(ui, 170., "Saturation", &mut sync.saturation, 0.0..=2.5);
            range(ui, 170., "Smoothness", &mut sync.screen_smooth, 0.0..=1.0);
        });
        card(ui, c, |ui| {
            self.begin(ui, "Music", Effect::Spectrum);
            if self.targets.iter().any(|t| t.look.effect.hears()) {
                self.bars(ui);
            }
            let sync = &mut self.config.sync;
            range(ui, 170., "Sensitivity", &mut sync.gain, 0.2..=3.0);
            range(ui, 170., "Smoothness ", &mut sync.music_smooth, 0.0..=1.0);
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
        card(ui, c, |ui| {
            title(ui, "System");
            ui.add_space(4.);
            let senses = &self.senses;
            let cards = [
                ("CPU load", senses.load, format!("{:.0}%", senses.load * 100.), Effect::Load),
                ("Memory", senses.memory, format!("{:.0}%", senses.memory * 100.), Effect::Memory),
                ("GPU load", senses.graphics, format!("{:.0}%", senses.graphics * 100.), Effect::Graphics),
                ("GPU heat", (senses.heat - 35.) / 50., format!("{:.0} °C", senses.heat), Effect::Heat),
            ];
            let known = senses.heat > 1.;
            for (name, level, text, effect) in cards.into_iter().filter(|e| known || !matches!(e.3, Effect::Graphics | Effect::Heat)) {
                row(ui, name, |ui| {
                    if self.uses(effect) {
                        ui.label(RichText::new("On").size(13.).color(c.live));
                    } else if button(ui, "Use", Kind::Plain).clicked() {
                        self.use_effect(effect);
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(150., 8.), Sense::hover());
                    ui.painter().rect_filled(r, 4, c.hover);
                    let tint = color(between(&Effect::Load.palette(), level, false));
                    ui.painter().rect_filled(r.with_max_x(r.min.x + r.width() * level.clamp(0.04, 1.)), 4, tint);
                    ui.label(small(text, c));
                });
            }
        });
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
}
