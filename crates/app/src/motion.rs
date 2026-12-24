use eframe::egui::*;

pub fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()), lerp(a.a(), b.a()))
}

pub fn phase(ctx: &Context, id: impl std::hash::Hash, on: bool) -> f32 {
    let time = ctx.style().animation_time;
    if time <= 0. {
        return if on { 1. } else { 0. };
    }
    smooth(ctx.animate_bool_with_time(Id::new(id), on, time * 1.57))
}

pub trait Animated {
    fn animated(self, ui: &Ui) -> Self;
}

impl Animated for Response {
    fn animated(self, ui: &Ui) -> Self {
        if self.clicked() {
            crate::sound::click();
        }
        let time = ui.style().animation_time;
        if time > 0. {
            let t = smooth(ui.ctx().animate_bool_with_time(self.id.with("glow"), self.hovered(), time));
            let down = ui.ctx().animate_bool_with_time(self.id.with("tap"), self.is_pointer_button_down_on(), time * 0.6);
            if t > 0. || down > 0. {
                let inset = (1. - t) * self.rect.width() * 0.25 + down * 2.;
                let color = ui.visuals().text_color().gamma_multiply(t * 0.07 + down * 0.1);
                let area = self.rect.shrink2(vec2(inset, down));
                ui.painter().rect_filled(area, 7, color);
            }
        }
        self
    }
}

pub fn entrance(ui: &mut Ui) {
    if ui.style().animation_time <= 0. {
        return;
    }
    let id = ui.id().with("entrance");
    let now = ui.input(|i| i.time);
    let frame = ui.ctx().cumulative_frame_nr();
    let start = ui.data_mut(|d| {
        let (last, began) = d.get_temp::<(u64, f64)>(id).unwrap_or((frame, now));
        let began = if frame > last + 1 { now } else { began };
        d.insert_temp(id, (frame, began));
        began
    });
    let t = smooth(((now - start) as f32 / 0.14).min(1.));
    if t < 1. {
        ui.ctx().request_repaint();
        ui.multiply_opacity(0.35 + 0.65 * t);
        ui.add_space(5. * (1. - t));
    }
}
