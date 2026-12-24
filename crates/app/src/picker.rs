use crate::draw::{band, color};
use crate::motion::entrance;
use crate::App;
use eframe::egui::*;
use lights::Rgb;

pub struct Picker {
    pub at: usize,
    hsv: [f32; 3],
    text: String,
    from: Rect,
    fresh: bool,
}

fn write(c: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

fn read(text: &str) -> Option<Rgb> {
    let text = text.trim().trim_start_matches('#');
    (text.len() == 6).then(|| u32::from_str_radix(text, 16).ok().map(Rgb::hex))?
}

fn square(p: &Painter, r: Rect, hue: f32) {
    const N: u32 = 14;
    let mut mesh = Mesh::default();
    for y in 0..=N {
        for x in 0..=N {
            let (s, v) = (x as f32 / N as f32, 1. - y as f32 / N as f32);
            mesh.colored_vertex(r.min + vec2(s, 1. - v) * r.size(), color(Rgb::hsv(hue, s, v)));
        }
    }
    for y in 0..N {
        for x in 0..N {
            let at = y * (N + 1) + x;
            mesh.add_triangle(at, at + 1, at + N + 1);
            mesh.add_triangle(at + 1, at + N + 2, at + N + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

fn handle(p: &Painter, at: Pos2, tint: Color32) {
    p.circle_filled(at, 9.5, Color32::from_black_alpha(60));
    p.circle_filled(at, 8.5, Color32::WHITE);
    p.circle_filled(at, 6.5, tint);
}

impl Picker {
    pub fn new(at: usize, c: Rgb, from: Rect) -> Self {
        Self { at, hsv: c.to_hsv(), text: write(c), from, fresh: true }
    }

    fn show(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        let (r, field) = ui.allocate_exact_size(vec2(220., 150.), Sense::click_and_drag());
        square(ui.painter(), r, self.hsv[0]);
        ui.painter().rect_stroke(r, 0, Stroke::new(1_f32, ui.visuals().window_stroke.color), StrokeKind::Outside);
        if let Some(p) = field.interact_pointer_pos() {
            self.hsv[1] = ((p.x - r.min.x) / r.width()).clamp(0., 1.);
            self.hsv[2] = 1. - ((p.y - r.min.y) / r.height()).clamp(0., 1.);
            changed = true;
        }
        let [h, s, v] = self.hsv;
        handle(ui.painter(), r.min + vec2(s, 1. - v) * r.size(), color(Rgb::hsv(h, s, v)));
        ui.add_space(10.);
        let (r, bar) = ui.allocate_exact_size(vec2(220., 18.), Sense::click_and_drag());
        band(ui.painter(), r.shrink2(vec2(0., 2.)), 7., |t| color(Rgb::hue(t.min(0.9999))));
        if let Some(p) = bar.interact_pointer_pos() {
            self.hsv[0] = ((p.x - r.min.x) / r.width()).clamp(0., 0.9999);
            changed = true;
        }
        handle(ui.painter(), pos2(r.min.x + self.hsv[0] * r.width(), r.center().y), color(Rgb::hue(self.hsv[0])));
        ui.add_space(8.);
        if changed {
            self.text = write(self.color());
        }
        let line = ui.add(TextEdit::singleline(&mut self.text).desired_width(204.).horizontal_align(Align::Center).char_limit(7).margin(Margin::symmetric(8, 5)));
        if line.changed() {
            if let Some(c) = read(&self.text) {
                self.hsv = c.to_hsv();
                changed = true;
            }
        }
        changed
    }

    fn color(&self) -> Rgb {
        Rgb::hsv(self.hsv[0], self.hsv[1], self.hsv[2])
    }
}

impl App {
    pub fn show_picker(&mut self, ctx: &Context) {
        let Some(mut picker) = self.picker.take() else { return };
        let c = self.colors;
        let place = picker.from.center_top() - vec2(0., 12.);
        let mut changed = false;
        let shown = Area::new(Id::new("picker")).order(Order::Foreground).pivot(Align2::CENTER_BOTTOM).fixed_pos(place).constrain(true).show(ctx, |ui| {
            Frame::new().fill(c.bar).stroke(Stroke::new(1_f32, c.edge)).corner_radius(14).inner_margin(14).show(ui, |ui| {
                entrance(ui);
                changed = picker.show(ui);
            });
        });
        if changed {
            let (at, tint) = (picker.at, picker.color());
            self.edit(|l| {
                if let Some(slot) = l.colors.get_mut(at) {
                    *slot = tint;
                }
            });
        }
        let away = !picker.fresh && ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.response.rect.contains(p) && !picker.from.contains(p)));
        picker.fresh = false;
        if !away && !ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.picker = Some(picker);
        }
    }
}

#[test]
fn colors_are_read_as_written() {
    assert_eq!(read(&write(Rgb(12, 0, 255))), Some(Rgb(12, 0, 255)));
    assert_eq!(read("#ff8800"), Some(Rgb(255, 136, 0)));
    assert_eq!((read("ff88"), read("zzzzzz")), (None, None));
}
