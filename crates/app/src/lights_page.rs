use crate::draw::{band, between, color, extent, icon, light, nearest};
use crate::glass::{button, segmented, slider, switch, Kind};
use crate::look::{row, small};
use crate::motion::{mix, phase, Animated};
use crate::picker::Picker;
use crate::{icons, App};
use eframe::egui::*;
use lights::config::{Look, Preset};
use lights::device::Shape;
use lights::effects::{paint, spots, Effect, Family, Senses, Stage};
use lights::plan::Target;
use lights::Rgb;

const FAMILIES: [Family; 3] = [Family::Calm, Family::Motion, Family::Live];
const LABEL: f32 = 24.;
const GAP: f32 = 18.;

const PALETTES: [&[u32]; 12] = [
    &[0x22d3ee, 0x6366f1, 0xec4899],
    &[0xff3d00, 0xff9100, 0xffd54f],
    &[0x00e5a0, 0x00b8ff, 0x7c4dff],
    &[0xff0055, 0x7a00ff],
    &[0x00ffc8, 0x0066ff],
    &[0xff2d95, 0x00e5ff, 0xffe600],
    &[0x76ff03, 0x00c853, 0x006d3b],
    &[0xff1744, 0xff8a80],
    &[0x3d5afe, 0xb3e5fc, 0xffffff],
    &[0xffc107, 0xff5722, 0x9c27b0],
    &[0xffffff],
    &[0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff],
];

fn flow(sizes: &[Vec2], width: f32) -> (Vec<Pos2>, f32) {
    let (mut places, mut y, mut from) = (vec![Pos2::ZERO; sizes.len()], 0., 0);
    while from < sizes.len() {
        let (mut to, mut wide) = (from, 0.);
        while to < sizes.len() && (to == from || wide + GAP + sizes[to].x <= width) {
            wide += sizes[to].x + if to > from { GAP } else { 0. };
            to += 1;
        }
        let high = sizes[from..to].iter().map(|s| s.y).fold(0., f32::max);
        let mut x = (width - wide) * 0.5;
        for i in from..to {
            places[i] = pos2(x, y + (high - sizes[i].y) * 0.5);
            x += sizes[i].x + GAP;
        }
        y += high + GAP;
        from = to;
    }
    (places, (y - GAP).max(0.))
}

fn fit(targets: &[Target], room: Vec2) -> (f32, Vec<Pos2>, f32) {
    let mut scale = 1.5;
    loop {
        let sizes: Vec<Vec2> = targets.iter().map(|t| extent(t) * scale + vec2(0., LABEL)).collect();
        let (places, high) = flow(&sizes, room.x);
        if high <= room.y || scale <= 0.62 {
            return (scale, places, high);
        }
        scale -= 0.04;
    }
}

impl App {
    pub fn lights(&mut self, ui: &mut Ui, area: Rect) {
        let top = (area.height() * 0.5).clamp(230., 560.);
        let stage = Rect::from_min_size(area.min, vec2(area.width(), top));
        self.stage(ui, stage);
        let below = Rect::from_min_max(pos2(area.left(), stage.bottom() + 8.), area.max);
        let side = 312.;
        let controls = below.with_min_x(below.right() - side);
        let effects = below.with_max_x(controls.left() - 8.);
        for (rect, right) in [(effects, false), (controls, true)] {
            ui.painter().rect_filled(rect, 12, self.colors.card());
            ui.scope_builder(UiBuilder::new().max_rect(rect.shrink2(vec2(16., 12.))).id_salt(right), |ui| if right { self.controls(ui) } else { self.effects(ui) });
        }
    }

    fn stage(&mut self, ui: &mut Ui, area: Rect) {
        let c = self.colors;
        let ground = ui.interact(area, Id::new("stage"), Sense::click());
        ui.painter().rect_filled(area, 14, mix(c.bg, Color32::BLACK, if self.light { 0.05 } else { 0.18 }));
        if self.targets.is_empty() {
            let mid = area.center();
            icons::paint(ui.painter(), "Plug", mid - vec2(0., 34.), 30., c.dim);
            let place = Rect::from_center_size(mid + vec2(0., 20.), vec2(130., 34.));
            ui.scope_builder(UiBuilder::new().max_rect(place).layout(Layout::centered_and_justified(Direction::TopDown)), |ui| {
                if self.status.scanning {
                    ui.label(RichText::new("Searching").color(c.dim));
                } else if button(ui, "Search again", Kind::Plain).clicked() {
                    self.desk.engine.rescan();
                }
            });
            return;
        }
        let inner = area.shrink2(vec2(20., 16.));
        let (scale, places, high) = fit(&self.targets, inner.size());
        let time = self.desk.engine.time();
        let level = phase(ui.ctx(), "lit", self.config.on) * self.config.brightness.powf(0.45);
        if self.config.on && !self.config.interface.reduced {
            self.spin = (self.spin + ui.input(|i| i.stable_dt.min(0.05)) * 2.2) % std::f32::consts::TAU;
        }
        let flashing = self.desk.engine.flashing();
        let targets = std::mem::take(&mut self.targets);
        let mut colors = std::mem::take(&mut self.buffer);
        let mut picked = None;
        let mut stroke = None;
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(area);
            ScrollArea::vertical().auto_shrink([false, false]).id_salt("stage").show(ui, |ui| {
                let (space, _) = ui.allocate_exact_size(vec2(inner.width(), high.max(inner.height())), Sense::hover());
                let lift = (space.height() - high) * 0.5;
                for (target, place) in targets.iter().zip(&places) {
                    let size = extent(target) * scale;
                    let rect = Rect::from_min_size(space.min + place.to_vec2() + vec2(0., lift), size);
                    let whole = rect.with_max_y(rect.bottom() + LABEL);
                    let brush = target.look.effect == Effect::Paint && (self.selected.is_empty() || self.selected.contains(&target.key));
                    let response = ui.interact(whole, Id::new(("light", &target.key)), if brush { Sense::click_and_drag() } else { Sense::click() });
                    let chosen = phase(ui.ctx(), ("chosen", &target.key), self.selected.contains(&target.key));
                    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), ui.style().animation_time);
                    if chosen > 0. || hover > 0. {
                        let frame = whole.expand2(vec2(7., 6.));
                        ui.painter().rect_filled(frame, 14, c.fg.gamma_multiply(0.035 * hover + 0.05 * chosen));
                        ui.painter().rect_stroke(frame, 14, Stroke::new(1.5_f32, c.accent.gamma_multiply(chosen)), StrokeKind::Inside);
                    }
                    target.paint(time, &self.senses, &mut colors);
                    if let Some((_, color)) = flashing.as_ref().filter(|(key, _)| *key == target.key) {
                        colors.fill(*color);
                    }
                    let level = level * phase(ui.ctx(), ("glow", &target.key), !self.config.off.contains(&target.key));
                    colors.iter_mut().for_each(|c| *c = c.scale(level));
                    light(ui.painter(), rect, target, &colors, self.spin);
                    let text = pos2(rect.center().x, rect.bottom() + LABEL * 0.62);
                    ui.painter().text(text, Align2::CENTER_CENTER, &target.name, FontId::proportional(12.5), mix(c.dim, c.fg, chosen.max(hover)));
                    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &target.name));
                    let touched = response.interact_pointer_pos().filter(|at| brush && rect.contains(*at));
                    if let Some(at) = touched.filter(|_| response.is_pointer_button_down_on()) {
                        stroke = Some((target.key.clone(), nearest(target, rect, at), target.spots.len()));
                    }
                    if response.clicked() && touched.is_none() {
                        crate::sound::click();
                        picked = Some(target.key.clone());
                    }
                }
            });
        });
        self.targets = targets;
        self.buffer = colors;
        if let Some((key, led, count)) = stroke {
            let brush = self.brush;
            let profile = self.config.profile_mut();
            let look = profile.own.entry(key).or_insert_with(|| profile.base.clone());
            let ground = look.colors.first().copied().unwrap_or(Rgb::WHITE);
            look.pixels.resize(count.max(look.pixels.len()), ground);
            look.pixels[led] = look.colors.get(brush).or(look.colors.first()).copied().unwrap_or(Rgb::WHITE);
        }
        if let Some(key) = picked {
            let several = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            let had = self.selected.contains(&key);
            if !several && !(had && self.selected.len() == 1) {
                self.selected.clear();
                self.selected.insert(key);
            } else if had {
                self.selected.remove(&key);
            } else {
                self.selected.insert(key);
            }
            self.picker = None;
        } else if ground.clicked() {
            self.selected.clear();
            self.picker = None;
        }
    }

    fn tile(&self, ui: &mut Ui, key: impl std::hash::Hash, name: &str, look: &Look, on: bool, wide: f32) -> Response {
        let c = self.colors;
        let (rect, response) = ui.push_id(key, |ui| ui.allocate_exact_size(vec2(wide, 66.), Sense::click())).inner;
        let lit = phase(ui.ctx(), response.id.with("on"), on);
        let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), ui.style().animation_time);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        ui.painter().rect_filled(rect, 11, mix(mix(c.bg, c.hover, 0.25), c.hover, hover.max(lit)));
        if lit > 0. {
            ui.painter().rect_stroke(rect, 11, Stroke::new(1.5_f32, c.accent.gamma_multiply(lit)), StrokeKind::Inside);
        }
        let mut sample = Look { linked: false, brightness: 1., ..look.clone() };
        let mut colors = [Rgb::BLACK; 18];
        match sample.effect {
            Effect::Paint if sample.pixels.is_empty() => sample.pixels = (0..18).map(|i| Rgb::hue((i / 3) as f32 / 6.)).collect(),
            Effect::Picture if sample.file.is_empty() => (sample.effect, sample.colors) = (Effect::Plasma, Effect::Aurora.palette()),
            _ => {}
        }
        let time = self.desk.engine.time();
        let example = (sample.effect.family() == Family::Live && !on).then(|| Senses::example(time));
        paint(&sample, &Stage { time, senses: example.as_ref().unwrap_or(&self.senses), index: 0, total: 1, leds: colors.len() }, &spots(&Shape::Line, colors.len()), &mut colors);
        let bar = Rect::from_min_size(rect.min + vec2(10., 11.), vec2(wide - 20., 20.));
        band(ui.painter(), bar, 7., |t| mix(Color32::from_rgb(24, 24, 27), color(between(&colors, t, false)), 0.94));
        let clip = ui.painter().with_clip_rect(rect.shrink(6.).intersect(ui.clip_rect()));
        clip.text(pos2(rect.center().x, rect.bottom() - 17.), Align2::CENTER_CENTER, name, FontId::proportional(13.), mix(c.dim, c.fg, lit.max(hover)));
        response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, name));
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        if response.clicked() {
            crate::sound::click();
        }
        response
    }

    fn effects(&mut self, ui: &mut Ui) {
        let c = self.colors;
        let look = self.shown();
        ui.horizontal(|ui| {
            let now = if self.saved { 3 } else { FAMILIES.iter().position(|f| *f == self.family).unwrap_or(0) };
            if let Some(at) = segmented(ui, now, &["Calm", "Motion", "Live", "Saved"], "Effects") {
                self.saved = at == 3;
                self.family = FAMILIES.get(at).copied().unwrap_or(self.family);
                self.search.clear();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icons::button(ui, "Plus", "Save this look", 15., c.fg).clicked() {
                    let stem = look.effect.name();
                    let taken = |name: &str| self.config.presets.iter().any(|p| p.name == name);
                    let name = std::iter::once(stem.to_string()).chain((2..).map(|n| format!("{stem} {n}"))).find(|n| !taken(n)).unwrap();
                    self.config.presets.push(Preset { name, look: look.clone() });
                    (self.saved, self.search) = (true, String::new());
                }
                if ui.available_width() > 90. {
                    let hint = RichText::new("Search").color(c.dim);
                    ui.add(TextEdit::singleline(&mut self.search).hint_text(hint).desired_width(ui.available_width().min(140.) - 16.).margin(Margin::symmetric(8, 5)));
                }
            });
        });
        ui.add_space(8.);
        let wanted = self.search.trim().to_lowercase();
        let (mut chosen, mut preset, mut gone) = (None, None, None);
        ScrollArea::vertical().auto_shrink([false, false]).id_salt((self.family as u8, self.saved)).show(ui, |ui| {
            let columns = (ui.available_width() / 132.).floor().max(2.) as usize;
            let wide = (ui.available_width() - 8. * (columns - 1) as f32) / columns as f32;
            ui.spacing_mut().item_spacing = Vec2::splat(8.);
            if self.saved && wanted.is_empty() {
                let presets = self.config.presets.clone();
                for (line, list) in presets.chunks(columns).enumerate() {
                    ui.horizontal(|ui| {
                        for (column, saved) in list.iter().enumerate() {
                            let at = line * columns + column;
                            let response = self.tile(ui, ("preset", at), &saved.name, &saved.look, look == saved.look, wide);
                            if response.clicked() {
                                preset = Some(saved.look.clone());
                            }
                            response.context_menu(|ui| {
                                crate::motion::entrance(ui);
                                ui.add(TextEdit::singleline(&mut self.config.presets[at].name).desired_width(140.).margin(Margin::symmetric(8, 5)));
                                if ui.button("Delete").animated(ui).clicked() {
                                    gone = Some(at);
                                    ui.close();
                                }
                            });
                        }
                    });
                }
                return;
            }
            let list: Vec<_> = Effect::ALL.iter().filter(|e| if wanted.is_empty() { e.2 == self.family } else { e.1.to_lowercase().contains(&wanted) }).collect();
            for line in list.chunks(columns) {
                ui.horizontal(|ui| {
                    for (effect, name, _) in line {
                        let on = look.effect == *effect;
                        let sample = Look { effect: *effect, colors: if on && !look.colors.is_empty() { look.colors.clone() } else { effect.palette() }, size: 0.5, ..look.clone() };
                        if self.tile(ui, name, name, &sample, on, wide).clicked() {
                            chosen = Some(*effect);
                        }
                    }
                });
            }
        });
        chosen = chosen.filter(|effect| (*effect, look.effect) != (Effect::Paint, Effect::Paint));
        let still = if chosen == Some(Effect::Paint) { self.still() } else { vec![] };
        if let Some(at) = gone {
            self.config.presets.remove(at);
        }
        if (chosen.is_some() || preset.is_some()) && self.selected.is_empty() {
            self.config.profile_mut().own.clear();
        }
        if let Some(saved) = preset {
            self.picker = None;
            self.edit(|look| look.clone_from(&saved));
        }
        if let Some(effect) = chosen {
            self.picker = None;
            self.edit(|look| {
                if effect.themed() || !look.effect.colored() || look.colors == look.effect.palette() || look.colors.is_empty() {
                    look.colors = effect.palette();
                }
                look.effect = effect;
            });
            for (key, pixels) in still {
                let profile = self.config.profile_mut();
                let look = profile.own.entry(key).or_insert_with(|| profile.base.clone());
                (look.pixels, look.brightness) = (pixels, 1.);
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        let c = self.colors;
        let look = self.shown();
        let name = match self.selected.len() {
            0 => "All lights".to_string(),
            1 => self.targets.iter().find(|t| self.selected.contains(&t.key)).map(|t| t.name.clone()).unwrap_or_default(),
            count => format!("{count} lights"),
        };
        ui.horizontal(|ui| {
            let symbol = self.targets.iter().find(|t| self.selected.contains(&t.key)).map_or("Lightbulb", |t| icon(t.role));
            let (r, _) = ui.allocate_exact_size(vec2(22., 29.), Sense::hover());
            icons::paint(ui.painter(), symbol, r.center(), 17., c.fg);
            let single = self.targets.iter().find(|t| self.selected.len() == 1 && self.selected.contains(&t.key)).map(|t| match t.part.is_none() && self.devices[t.device].zones.len() == 1 {
                true => self.devices[t.device].id.clone(),
                false => t.key.clone(),
            });
            if let Some(key) = single {
                self.rename(ui, &key, &name, 17.);
            } else {
                ui.label(RichText::new(name).size(17.));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let on = if self.selected.is_empty() { self.config.on } else { self.selected.iter().any(|k| !self.config.off.contains(k)) };
                if switch(ui, on, "Lights") {
                    if self.selected.is_empty() {
                        self.config.on = !on;
                    } else if on {
                        self.config.off.extend(self.selected.iter().cloned());
                    } else {
                        self.config.off.retain(|k| !self.selected.contains(k));
                    }
                }
                let own = self.selected.iter().any(|k| self.config.profile().own.contains_key(k));
                if own && icons::button(ui, "RefreshCw", "Follow the others", 14., c.dim).clicked() {
                    for key in self.selected.clone() {
                        self.config.profile_mut().own.remove(&key);
                    }
                }
            });
        });
        ScrollArea::vertical().auto_shrink([false, false]).id_salt("controls").show(ui, |ui| {
            if look.effect.sees() {
                self.monitors(ui, 96., self.targets.iter().any(|t| t.look.effect.sees()));
                self.tones(ui);
                ui.add_space(4.);
                let sync = &mut self.config.sync;
                crate::monitors::range(ui, 150., "Saturation", &mut sync.saturation, 0.0..=2.5);
                crate::monitors::range(ui, 150., "Smoothness", &mut sync.screen_smooth, 0.0..=1.0);
            }
            if look.effect.colored() {
                self.swatches(ui, &look);
                self.palettes(ui);
            }
            let range = |ui: &mut Ui, app: &mut Self, name: &str, value: f32, set: fn(&mut Look, f32)| {
                row(ui, name, |ui| {
                    ui.add_space(4.);
                    let mut now = value as f64;
                    if slider(ui, 150., &mut now, 0.0..=1.0, 0.01, name).changed() {
                        app.edit(|look| set(look, now as f32));
                    }
                });
            };
            if look.effect == Effect::Paint {
                row(ui, "Paint", |ui| {
                    let count = self.targets.iter().map(|t| t.spots.len()).max().unwrap_or(0);
                    let tint = look.colors.get(self.brush).or(look.colors.first()).copied().unwrap_or(Rgb::WHITE);
                    for (name, tint) in [("Clear", Rgb::BLACK), ("Fill", tint)] {
                        if button(ui, name, Kind::Plain).clicked() {
                            self.edit(|l| l.pixels = vec![tint; count]);
                        }
                    }
                });
            }
            if look.effect == Effect::Picture {
                row(ui, "Picture", |ui| {
                    if button(ui, "Choose", Kind::Plain).clicked() {
                        if let Some(file) = rfd::FileDialog::new().add_filter("Picture", &["gif", "png", "jpg", "jpeg", "webp", "bmp"]).pick_file() {
                            let file = file.to_string_lossy().into_owned();
                            self.edit(|l| l.file.clone_from(&file));
                        }
                    }
                    if let Some(name) = std::path::Path::new(&look.file).file_name() {
                        ui.add(Label::new(small(name.to_string_lossy(), c)).truncate());
                    }
                });
            }
            if look.effect.hears() {
                let sync = &mut self.config.sync;
                crate::monitors::range(ui, 150., "Sensitivity", &mut sync.gain, 0.2..=3.0);
                crate::monitors::range(ui, 150., "Smoothness", &mut sync.music_smooth, 0.0..=1.0);
            }
            if look.effect.timed() {
                range(ui, self, "Speed", look.speed, |l, v| l.speed = v);
            }
            if look.effect.sized() {
                range(ui, self, "Size", look.size, |l, v| l.size = v);
            }
            if look.effect.aimed() && look.linked && self.config.layout.on {
                range(ui, self, "Angle", look.angle, |l, v| l.angle = v);
            }
            if look.effect != Effect::Off {
                range(ui, self, "Brightness", look.brightness, |l, v| l.brightness = v);
            }
            if look.effect.sized() || matches!(look.effect, Effect::Spectrum | Effect::Picture | Effect::Police) {
                row(ui, "Reverse", |ui| {
                    if switch(ui, look.reverse, "Reverse") {
                        self.edit(|l| l.reverse = !look.reverse);
                    }
                });
                row(ui, "Flow across devices", |ui| {
                    if switch(ui, look.linked, "Flow across devices") {
                        self.edit(|l| l.linked = !look.linked);
                    }
                });
            }
        });
    }

    fn swatches(&mut self, ui: &mut Ui, look: &Look) {
        let c = self.colors;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(7.);
            for (at, tint) in look.colors.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
                let open = self.picker.as_ref().is_some_and(|p| p.at == at);
                let t = phase(ui.ctx(), ("swatch", at), open || response.hovered());
                let mid = rect.center();
                crate::draw::glow(ui.painter(), mid, 21., color(*tint).linear_multiply(0.22 + 0.2 * t));
                ui.painter().circle_filled(mid, 12. + 1.5 * t, color(*tint));
                ui.painter().circle_stroke(mid, 12. + 1.5 * t, Stroke::new(1_f32, Color32::from_white_alpha(50)));
                if open {
                    ui.painter().circle_stroke(mid, 15.5, Stroke::new(1.5_f32, c.accent));
                }
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Color {}", at + 1)));
                if response.clicked() {
                    crate::sound::click();
                    self.brush = at;
                    self.picker = if open { None } else { Some(Picker::new(at, *tint, rect)) };
                }
                if response.secondary_clicked() && look.colors.len() > 1 {
                    self.edit(|l| {
                        if l.colors.len() > 1 && at < l.colors.len() {
                            l.colors.remove(at);
                        }
                    });
                    self.picker = None;
                }
            }
            if look.colors.len() < 8 && icons::button(ui, "Plus", "Add a color", 15., c.dim).clicked() {
                let last = look.colors.last().copied().unwrap_or(Rgb::WHITE);
                let [h, s, v] = last.to_hsv();
                let next = Rgb::hsv(h + 0.17, s.max(0.6), v.max(0.6));
                self.edit(|l| l.colors.push(next));
            }
        });
        ui.add_space(6.);
    }

    fn palettes(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.);
            for (at, palette) in PALETTES.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(40., 18.), Sense::click());
                let colors: Vec<Rgb> = palette.iter().map(|c| Rgb::hex(*c)).collect();
                let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), ui.style().animation_time);
                band(ui.painter(), rect.shrink(2. - 2. * hover), 8., |t| color(between(&colors, t, false)));
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Palette {}", at + 1)));
                if response.animated(ui).clicked() {
                    chosen = Some(colors);
                }
            }
        });
        ui.add_space(8.);
        if let Some(colors) = chosen {
            self.picker = None;
            self.edit(|l| l.colors.clone_from(&colors));
        }
    }

    fn still(&self) -> Vec<(String, Vec<Rgb>)> {
        let time = self.desk.engine.time();
        let chosen = self.targets.iter().filter(|t| self.selected.is_empty() || self.selected.contains(&t.key));
        let mut colors = vec![];
        let shots = chosen.map(|t| {
            t.paint(time, &self.senses, &mut colors);
            let dark = colors.iter().all(|c| c.0.max(c.1).max(c.2) < 40);
            let first = t.look.colors.first().copied().unwrap_or(Rgb::WHITE);
            (t.key.clone(), if dark { vec![first; colors.len()] } else { colors.clone() })
        });
        shots.collect()
    }

    pub fn use_effect(&mut self, effect: Effect) {
        self.selected.clear();
        self.config.profile_mut().own.clear();
        self.edit(|l| (l.effect, l.colors) = (effect, effect.palette()));
        (self.family, self.saved) = (effect.family(), false);
    }

    pub fn rename(&mut self, ui: &mut Ui, key: &str, name: &str, size: f32) {
        let id = Id::new(("rename", key));
        let Some(mut text) = ui.data(|d| d.get_temp::<String>(id)) else {
            if ui.add(Label::new(RichText::new(name).size(size)).truncate().sense(Sense::click())).double_clicked() {
                ui.data_mut(|d| d.insert_temp(id, name.to_string()));
            }
            return;
        };
        let field = ui.add(TextEdit::singleline(&mut text).desired_width(150.).margin(Margin::symmetric(8, 5)));
        if !field.lost_focus() {
            field.request_focus();
            ui.data_mut(|d| d.insert_temp(id, text));
            return;
        }
        ui.data_mut(|d| d.remove::<String>(id));
        let text = text.trim();
        if ui.input(|i| i.key_pressed(Key::Escape)) || text == name {
            return;
        }
        if text.is_empty() {
            self.config.names.remove(key);
        } else {
            self.config.names.insert(key.into(), text.into());
        }
    }
}

impl App {
    pub fn uses(&self, effect: Effect) -> bool {
        self.targets.iter().any(|t| t.look.effect == effect)
    }

    pub fn note(&self, ui: &mut Ui, text: &str) {
        ui.label(small(text, self.colors));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_wrap_and_stay_inside() {
        let sizes = vec![vec2(100., 80.); 7];
        let (places, high) = flow(&sizes, 360.);
        assert_eq!(high, 80. * 3. + GAP * 2.);
        assert!(places.iter().all(|p| p.x >= 0. && p.x + 100. <= 360.));
        assert_eq!(flow(&[], 100.), (vec![], 0.));
        assert_eq!(flow(&[vec2(500., 10.)], 100.).1, 10.);
    }
}
