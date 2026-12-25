use crate::draw::lamps;
use crate::glass::{button, slider, switch, Kind};
use crate::look::{row, small};
use crate::motion::{mix, phase};
use crate::App;
use eframe::egui::*;
use lights::config::Place;
use lights::plan::Target;
use std::f32::consts::TAU;

const TIGHT: f32 = 0.85;

fn corners(size: [f32; 2], place: Place) -> [Pos2; 4] {
    let half = vec2(size[0], size[1]) * 0.5 * place.scale;
    [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| pos2(place.x, place.y) + spun(vec2(x, y) * half, place.turn))
}

fn spun(v: Vec2, turn: f32) -> Vec2 {
    let (sin, cos) = (turn * TAU).sin_cos();
    vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

fn view(targets: &[Target], room: Vec2) -> (Pos2, f32) {
    let bounds = Rect::from_points(&targets.iter().flat_map(|t| corners(t.size, t.place)).collect::<Vec<_>>());
    if !bounds.is_finite() {
        return (Pos2::ZERO, 1.);
    }
    let fit = (room / bounds.size().max(Vec2::splat(1.))).min_elem();
    (bounds.center(), fit.clamp(0.15, 1.6))
}

impl App {
    pub fn layout(&mut self, ui: &mut Ui, area: Rect) {
        let c = self.colors;
        let top = Rect::from_min_size(area.min, vec2(area.width(), 40.));
        ui.scope_builder(UiBuilder::new().max_rect(top.shrink2(vec2(8., 0.))).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.label(RichText::new("Layout").size(24.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if switch(ui, self.config.layout.on, "Layout") {
                    self.config.layout.on = !self.config.layout.on;
                }
                if !self.config.layout.places.is_empty() && button(ui, "Reset", Kind::Plain).clicked() {
                    self.config.layout.places.clear();
                }
            });
        });
        let chosen = self.targets.iter().find(|t| self.selected.len() == 1 && self.selected.contains(&t.key)).map(|t| (t.key.clone(), t.name.clone(), t.place));
        let low = phase(ui.ctx(), "place bar", chosen.is_some());
        let stage = Rect::from_min_max(pos2(area.left(), top.bottom() + 6.), area.max - vec2(0., 62. * low));
        self.board(ui, stage);
        let Some((key, name, mut place)) = chosen.filter(|_| low > 0.9) else { return };
        let bar = Rect::from_min_max(pos2(area.left(), stage.bottom() + 8.), area.max);
        ui.painter().rect_filled(bar, 12, c.card());
        let before = place;
        ui.scope_builder(UiBuilder::new().max_rect(bar.shrink2(vec2(16., 12.))), |ui| {
            row(ui, &name, |ui| {
                for (label, value, range) in [("Size", &mut place.scale, 0.3..=3.0), ("Angle", &mut place.turn, 0.0..=1.0)] {
                    let mut now = *value as f64;
                    if slider(ui, 150., &mut now, range, 0.01, label).changed() {
                        *value = now as f32;
                    }
                    ui.label(small(label, c));
                    ui.add_space(12.);
                }
            });
        });
        if place != before {
            self.config.layout.places.insert(key, place);
        }
    }

    fn board(&mut self, ui: &mut Ui, area: Rect) {
        let c = self.colors;
        let ground = ui.interact(area, Id::new("layout"), Sense::click());
        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        painter.rect_filled(area, 14, mix(c.bg, Color32::BLACK, if self.light { 0.05 } else { 0.18 }));
        let held = Id::new("layout view");
        let moving = ui.ctx().dragged_id().is_some();
        let known = ui.data(|d| d.get_temp::<(Pos2, f32)>(held));
        let (middle, fit) = known.filter(|_| moving).unwrap_or_else(|| view(&self.targets, area.size() - vec2(70., 80.)));
        ui.data_mut(|d| d.insert_temp(held, (middle, fit)));
        let time = ui.style().animation_time * 1.6;
        let ease = |name: &str, value: f32| ui.ctx().animate_value_with_time(held.with(name), value, time);
        let (middle, fit) = (pos2(ease("x", middle.x), ease("y", middle.y)), ease("fit", fit));
        let screen = |at: Pos2| area.center() + (at - middle) * fit;
        let step = 40. * fit;
        let origin = screen(Pos2::ZERO);
        let grid = Stroke::new(1_f32, c.fg.gamma_multiply(0.035));
        let first = |low: f32, from: f32| low + (from - low).rem_euclid(step);
        let mut x = first(area.left(), origin.x);
        while x < area.right() {
            painter.vline(x, area.y_range(), grid);
            x += step;
        }
        let mut y = first(area.top(), origin.y);
        while y < area.bottom() {
            painter.hline(area.x_range(), y, grid);
            y += step;
        }
        let now = self.desk.engine.time();
        let level = phase(ui.ctx(), "lit", self.config.on) * self.config.brightness.powf(0.45);
        let mut colors = std::mem::take(&mut self.buffer);
        let (mut picked, mut put) = (None, None);
        for target in &self.targets {
            let place = target.place;
            let shape: Vec<Pos2> = corners(target.size, place).map(screen).to_vec();
            let response = ui.interact(Rect::from_points(&shape).intersect(area), Id::new(("place", &target.key)), Sense::click_and_drag());
            let on = phase(ui.ctx(), ("placed", &target.key), self.selected.contains(&target.key));
            let edge = mix(mix(c.edge, c.dim, f32::from(response.hovered()) * 0.6), c.accent, on);
            painter.add(Shape::convex_polygon(shape.clone(), Color32::from_rgb(20, 20, 23), Stroke::new(1. + 0.6 * on, edge)));
            target.paint(now, &self.senses, &mut colors);
            let level = level * phase(ui.ctx(), ("glow", &target.key), !self.config.off.contains(&target.key));
            let reach = vec2(target.size[0], target.size[1]) * place.scale * TIGHT;
            let lit: Vec<(Pos2, lights::Rgb)> = target
                .spots
                .iter()
                .zip(&colors)
                .map(|(s, color)| (screen(pos2(place.x, place.y) + spun(vec2(s.x - 0.5, s.y - 0.5) * reach, place.turn)), color.scale(level)))
                .collect();
            lamps(&painter, &lit, (3.4 * place.scale * fit).clamp(1.5, 6.));
            let bottom = shape.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            painter.text(pos2(screen(pos2(place.x, place.y)).x, bottom + 11.), Align2::CENTER_CENTER, &target.name, FontId::proportional(12.), mix(c.dim, c.fg, on));
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &target.name));
            if response.clicked() || response.drag_started() {
                picked = Some(target.key.clone());
            }
            if response.dragged() {
                let by = response.drag_delta() / fit;
                put = Some((target.key.clone(), Place { x: (place.x + by.x).clamp(-4000., 4000.), y: (place.y + by.y).clamp(-4000., 4000.), ..place }));
            }
        }
        self.buffer = colors;
        if let Some(key) = picked {
            self.selected = [key].into();
        } else if ground.clicked() {
            self.selected.clear();
        }
        if let Some((key, place)) = put {
            self.config.layout.places.insert(key, place);
        }
    }
}

#[test]
fn a_quarter_turn_swaps_the_sides() {
    let r = Rect::from_points(&corners([200., 50.], Place { x: 10., y: 20., scale: 1., turn: 0.25 }));
    assert!((r.width() - 50.).abs() < 0.01 && (r.height() - 200.).abs() < 0.01 && r.center().distance(pos2(10., 20.)) < 0.01);
}
