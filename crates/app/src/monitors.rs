use crate::draw::{band, between, color};
use crate::glass::slider;
use crate::look::row;
use crate::motion::{mix, phase};
use crate::App;
use eframe::egui::*;
use lights::effects::{mosaic, HIGH, WIDE};
use lights::screen::{monitors, Monitor};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const STALE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Monitors {
    list: Arc<Mutex<Vec<Monitor>>>,
    asked: Option<Instant>,
}

impl Monitors {
    fn list(&mut self, ctx: &Context) -> Vec<Monitor> {
        if self.asked.is_none_or(|t| t.elapsed() > STALE) {
            self.asked = Some(Instant::now());
            let (list, ctx) = (self.list.clone(), ctx.clone());
            std::thread::spawn(move || {
                let found = monitors();
                let mut held = list.lock().unwrap();
                if *held != found {
                    *held = found;
                    ctx.request_repaint();
                }
            });
        }
        self.list.lock().unwrap().clone()
    }
}

fn arrange(list: &[Monitor], room: Vec2) -> Vec<Rect> {
    let rects: Vec<Rect> = list.iter().map(|m| Rect::from_min_size(pos2(m.place[0], m.place[1]), vec2(m.place[2], m.place[3]))).collect();
    let whole = rects.iter().fold(Rect::NOTHING, |all, r| all.union(*r));
    let scale = (room.x / whole.width().max(1.)).min(room.y / whole.height().max(1.));
    let start = (room - whole.size() * scale) * 0.5;
    rects.iter().map(|r| Rect::from_min_size(((r.min - whole.min) * scale + start).to_pos2(), r.size() * scale).shrink(3.)).collect()
}

impl App {
    pub fn monitors(&mut self, ui: &mut Ui, high: f32, live: bool) {
        let c = self.colors;
        let list = self.monitors.list(ui.ctx());
        let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        if list.is_empty() {
            return;
        }
        let now = self.config.sync.monitor.min(list.len() - 1);
        for (at, (monitor, rect)) in list.iter().zip(arrange(&list, space.size())).enumerate() {
            let rect = rect.translate(space.min.to_vec2());
            let response = ui.interact(rect, Id::new(("monitor", high as u32, at)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = phase(ui.ctx(), ("monitor", high as u32, at), at == now);
            let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), ui.style().animation_time);
            ui.painter().rect_filled(rect, 8, mix(c.bg, c.hover, 0.5 + 0.5 * hover));
            let shown = live && at == now;
            if shown {
                self.glimpse(ui.painter(), rect.shrink(2.));
            }
            let clip = ui.painter().with_clip_rect(rect.shrink(4.));
            let ink = if shown { Color32::WHITE } else { mix(c.dim, c.fg, on.max(hover)) };
            for (text, lift, size) in [((at + 1).to_string(), -7., 19.), (monitor.name.clone(), 13., 11.)] {
                let place = rect.center() + vec2(0., lift);
                if shown {
                    clip.text(place + vec2(0., 1.), Align2::CENTER_CENTER, &text, FontId::proportional(size), Color32::from_black_alpha(170));
                }
                clip.text(place, Align2::CENTER_CENTER, text, FontId::proportional(size), ink);
            }
            ui.painter().rect_stroke(rect, 8, Stroke::new(1. + on, mix(c.edge, c.accent, on)), StrokeKind::Inside);
            response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, at == now, format!("Monitor {}", at + 1)));
            if response.clicked() {
                crate::sound::click();
                self.config.sync.monitor = at;
            }
        }
    }

    fn glimpse(&self, painter: &Painter, r: Rect) {
        let mut mesh = Mesh::default();
        for y in 0..HIGH {
            for x in 0..WIDE {
                let [red, green, blue] = self.senses.screen[y * WIDE + x].map(|c| (c.powf(0.62) * 255.) as u8);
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
        painter.add(Shape::mesh(mesh));
    }

    pub fn tones(&self, ui: &mut Ui) {
        let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
        let bar = Rect::from_center_size(space.center(), vec2(space.width().min(260.), 12.));
        let shown: Vec<_> = (0..48).map(|i| mosaic(&self.senses.tones, (i as f32 + 0.5) / 48.)).collect();
        band(ui.painter(), bar, 6., |t| color(between(&shown, t, false)));
        ui.painter().rect_stroke(bar, 6, Stroke::new(1_f32, self.colors.edge), StrokeKind::Outside);
    }
}

pub fn range(ui: &mut Ui, wide: f32, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f64>) {
    row(ui, name.trim_end(), |ui| {
        let mut now = *value as f64;
        if slider(ui, wide, &mut now, range, 0.01, name).changed() {
            *value = now as f32;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitors_keep_their_places() {
        let monitor = |place| Monitor { name: String::new(), place };
        let rects = arrange(&[monitor([0., 0., 1920., 1080.]), monitor([-1920., 252., 1920., 1080.])], vec2(280., 110.));
        assert!(rects[1].right() < rects[0].left() && rects[1].top() > rects[0].top());
        assert!(rects.iter().all(|r| r.min.x >= 0. && r.max.x <= 280. && r.min.y >= 0. && r.max.y <= 110.));
    }
}
