use super::thumb::{rubber, snap, Motion, Thumb};
use super::{lerp, paint, smoothstep, Color, Corner, Glass, Material, Op, Spring, Tuning};
use eframe::egui::*;

const GREEN: Color = Color { rgb: [0x34 as f32 / 255., 0xc7 as f32 / 255., 0x59 as f32 / 255.], a: 1. };

fn darkness(ui: &Ui) -> f32 {
    ui.visuals().dark_mode as u32 as f32
}

fn fill(d: f32) -> Color {
    Color::gray(0., 0.085).lerp(Color::gray(1., 0.13), d)
}

fn strong(d: f32) -> Color {
    Color::gray(0., 0.15).lerp(Color::gray(1., 0.22), d)
}

fn knob(d: f32) -> Color {
    Color::gray(lerp(1., 0.96, d), 1.)
}

fn draw(ui: &Ui, mut ops: Vec<Op>) {
    let opacity = ui.opacity() * if ui.is_enabled() { 1. } else { 0.5 };
    for op in &mut ops {
        match op {
            Op::Fill(_, _, color) => *color = color.fade(opacity),
            Op::Glass(glass) => glass.presence *= opacity,
        }
    }
    if ui.is_visible() && opacity > 0. {
        paint(ui.painter(), ops);
    }
}

pub fn switch(ui: &mut Ui, on: bool, name: &str) -> bool {
    let k = 0.86;
    let size = vec2(60., 27.) * k;
    let (rest, lifted) = (vec2(36., 23.) * k, vec2(52., 35.) * k);
    let (rect, r) = ui.allocate_exact_size(size + vec2(0., 4.), Sense::click_and_drag());
    let track = snap(Rect::from_center_size(rect.center(), size), ui.ctx().pixels_per_point());
    let motion = Motion::new(ui);
    let pad = 2. * k;
    let (x0, x1) = (pad + rest.x * 0.5, track.width() - pad - rest.x * 0.5);
    let mut thumb = Thumb::load(ui, r.id);
    let drag = thumb.drag(ui, &r, track.min.x, x0..=x1, 5. * k, 1., &motion);
    let now = if drag.released {
        drag.drop.map_or(!on, |x| x > (x0 + x1) * 0.5)
    } else if r.clicked() && !ui.input(|i| i.pointer.any_released()) {
        !on
    } else {
        on
    };
    if now != on && thumb.lift.value < 0.3 {
        thumb.lift.value = 0.31;
    }
    let follow = if drag.held.is_some() && drag.moving { Tuning::new(0.14, 0.9) } else { Tuning::new(0.32, 0.8) };
    let target = drag.held.unwrap_or(if now { x1 } else { x0 });
    let f = thumb.step(ui.ctx(), &motion, target, follow, drag.held.is_some(), rest, lifted);
    thumb.store(ui, r.id);
    let t = ((thumb.pos.value - x0) / (x1 - x0)).clamp(0., 1.);
    let d = darkness(ui);
    let lens = f.glass(f.rect(ui, pos2(track.min.x + thumb.pos.value, track.center().y)), knob(d), k, d);
    draw(ui, vec![Op::Fill(track, Corner::Capsule, strong(d)), Op::Fill(track, Corner::Capsule, GREEN.fade(t)), Op::Glass(lens)]);
    if r.has_focus() {
        ui.painter().rect_stroke(track.expand(3.), 16, Stroke::new(1.5_f32, ui.visuals().text_color().gamma_multiply(0.6)), StrokeKind::Outside);
    }
    r.on_hover_cursor(CursorIcon::PointingHand).widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, now, name));
    if now != on {
        crate::sound::click();
    }
    now != on
}

pub fn slider(ui: &mut Ui, width: f32, value: &mut f64, range: std::ops::RangeInclusive<f64>, step: f64, name: &str) -> Response {
    let k = 0.8;
    let (rest, lifted) = (vec2(37., 24.) * k, vec2(50.4, 34.6) * k);
    let (rect, mut r) = ui.allocate_exact_size(vec2(width, rest.y + 8. * k), Sense::drag());
    let motion = Motion::new(ui);
    let (lo, hi) = range.into_inner();
    let span = (hi - lo).max(1e-9);
    let (x0, x1) = (rest.x * 0.5, width - rest.x * 0.5);
    let mut thumb = Thumb::load(ui, r.id);
    let drag = thumb.drag(ui, &r, rect.min.x, x0..=x1, 10. * k, 1., &motion);
    let before = *value;
    let round = |v: f64| (((v - lo) / step).round() * step + lo).clamp(lo, hi);
    let mut over = 0.;
    if let Some(x) = drag.held.or(drag.drop) {
        over = x - x.clamp(x0, x1);
        *value = round(lo + span * ((x - x0) / (x1 - x0)).clamp(0., 1.) as f64);
    }
    if r.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        let by = ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
        if by != 0. {
            *value = round(*value + by * step);
        }
    }
    if *value != before {
        r.mark_changed();
    }
    let free = drag.held.map(|x| x.clamp(x0, x1));
    let target = free.unwrap_or(x0 + (x1 - x0) * ((*value - lo) / span).clamp(0., 1.) as f32) + over;
    let gap = (thumb.pos.value - target).abs() / lifted.x;
    let follow = if drag.held.is_some() { Tuning::new(0.085 + 0.16 * smoothstep(0.4, 1.6, gap), 0.92) } else { Tuning::new(0.3, 0.82) };
    let f = thumb.step(ui.ctx(), &motion, target, follow, drag.held.is_some(), rest, lifted);
    thumb.store(ui, r.id);
    let d = darkness(ui);
    let high = 7.2 * k;
    let track = Rect::from_center_size(rect.center(), vec2(width, high));
    let center = pos2(rect.min.x + thumb.pos.value, rect.center().y);
    let lens = f.glass(f.rect(ui, center), knob(d), k, d);
    let accent = Color::from(ui.visuals().hyperlink_color);
    draw(ui, vec![
        Op::Fill(track, Corner::Circular(high), strong(d)),
        Op::Fill(track.with_max_x(center.x.max(track.min.x + high)), Corner::Circular(high), accent),
        Op::Glass(lens),
    ]);
    let shown = *value;
    r.widget_info(|| WidgetInfo::slider(true, shown, name));
    r.on_hover_cursor(CursorIcon::Grab)
}

pub fn segmented(ui: &mut Ui, now: usize, labels: &[&str], name: &str) -> Option<usize> {
    let k = 0.86;
    let high = 34. * k;
    let font = FontId::proportional(13.);
    let n = labels.len();
    let texts: Vec<_> = labels.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), Color32::PLACEHOLDER)).collect();
    let cell = texts.iter().map(|t| t.size().x).fold(0., f32::max) + 28. * k;
    let (rect, r) = ui.allocate_exact_size(vec2(cell * n as f32, high), Sense::click_and_drag());
    let motion = Motion::new(ui);
    let middle = |i: usize| cell * (i as f32 + 0.5);
    let mut thumb = Thumb::load(ui, r.id);
    let drag = thumb.drag(ui, &r, rect.min.x, middle(0)..=middle(n - 1), 8. * k, 0.36 / 0.45, &motion);
    let nearest = |x: f32| ((x / cell).max(0.) as usize).min(n - 1);
    let mut picked = now.min(n - 1);
    if drag.released {
        let pointer = ui.input(|i| i.pointer.latest_pos()).map_or(thumb.pos.value, |p| p.x - rect.min.x);
        picked = nearest(drag.drop.unwrap_or(pointer));
    } else if r.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        if ui.input(|i| i.key_pressed(Key::ArrowRight)) {
            picked = (picked + 1).min(n - 1);
        }
        if ui.input(|i| i.key_pressed(Key::ArrowLeft)) {
            picked = picked.saturating_sub(1);
        }
    }
    if picked != now && thumb.lift.value < 0.3 {
        thumb.lift.value = 0.31;
    }
    let scale = ui.ctx().pixels_per_point();
    let inset = (0.5 * k * scale).round().max(1.) / scale;
    let (rest, lifted) = (vec2(cell, high - 2. * inset), vec2(cell * 1.07 + 4. * k, high * 1.34));
    let follow = if drag.held.is_some() && drag.moving { Tuning::new(0.13, 0.9) } else { Tuning::new(0.36, 0.8) };
    let f = thumb.step(ui.ctx(), &motion, drag.held.unwrap_or(middle(picked)), follow, drag.held.is_some(), rest, lifted);
    thumb.store(ui, r.id);
    let d = darkness(ui);
    let at = f.rect(ui, pos2(rect.min.x + thumb.pos.value, rect.center().y));
    let lift = f.lift.clamp(0., 1.);
    let face = Color::gray(lerp(1., 0.42, d), 1.);
    let mut lens = f.glass(at, face, k, d);
    let m = &mut lens.material;
    m.tint = None;
    m.blur = 0.;
    m.refraction *= 0.72;
    m.depth *= 0.55;
    m.dispersion *= 0.06;
    m.dark_edge *= 0.1;
    m.inner_glow *= 1.9;
    m.shadow *= 0.48;
    m.shadow_radius *= 1. + 0.7 * lift;
    m.shadow_y *= 1. + 0.9 * lift;
    m.shadow_tint *= 0.3;
    m.saturation = 1.;
    m.light_range.0 = 0.;
    m.dark_range.0 = 0.;
    draw(ui, vec![Op::Fill(rect, Corner::Capsule, fill(d))]);
    let color = ui.visuals().text_color();
    let label = |painter: &Painter, i: usize, color: Color32| {
        let text = &texts[i];
        let center = pos2(rect.min.x + middle(i), rect.center().y);
        painter.galley_with_override_text_color(center - text.size() * 0.5, text.clone(), color);
    };
    let clip = ui.clip_rect();
    let quiet = [ui.painter().with_clip_rect(clip.with_max_x(at.min.x)), ui.painter().with_clip_rect(clip.with_min_x(at.max.x))];
    for i in 0..n {
        for painter in &quiet {
            label(painter, i, ui.visuals().weak_text_color());
        }
    }
    draw(ui, vec![Op::Fill(at, Corner::Capsule, face.fade(lerp(1., 0.68, lift)))]);
    let inside = ui.painter().with_clip_rect(clip.intersect(at));
    for i in 0..n {
        label(&inside, i, color);
    }
    draw(ui, vec![Op::Glass(lens)]);
    r.on_hover_cursor(CursorIcon::PointingHand).widget_info(|| WidgetInfo::labeled(WidgetType::RadioGroup, true, format!("{name}: {}", labels[picked])));
    (picked != now).then(|| {
        crate::sound::click();
        picked
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Main,
}

#[derive(Clone, Copy, Default)]
struct Press {
    press: Spring,
    pull: [Spring; 2],
    hover: Spring,
    glow: Spring,
    at: Vec2,
}

pub fn button(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    let text = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.), Color32::PLACEHOLDER);
    let (rest, r) = ui.allocate_exact_size(vec2((text.size().x + 30.).max(76.), 32.), Sense::click());
    let motion = Motion::new(ui);
    let held = r.is_pointer_button_down_on();
    let id = r.id.with("gel");
    let mut s: Press = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let mut pull = Vec2::ZERO;
    if held {
        if let (Some(p), Some(origin)) = (pointer, ui.input(|i| i.pointer.press_origin())) {
            let limit = (rest.height() * 0.42).clamp(8., 18.);
            pull = vec2(rubber(p.x - origin.x, limit), rubber(p.y - origin.y, limit));
            let at = p - rest.center();
            s.at = if s.glow.value < 0.05 { at } else { s.at + (at.clamp(-rest.size() * 0.5, rest.size() * 0.5) - s.at) * 0.25 };
        }
    }
    let goal = if !held { 0. } else if r.hovered() { 1. } else { 0.55 };
    let mut moving = s.press.step(goal, motion.tuning(if held { Tuning::new(0.24, 0.78) } else { Tuning::new(0.4, 0.8) }), motion.dt);
    for (spring, to) in s.pull.iter_mut().zip([pull.x, pull.y]) {
        moving |= spring.step(to, motion.tuning(Tuning::new(if held { 0.16 } else { 0.42 }, 0.62)), motion.dt);
    }
    let shaped = moving || held;
    moving |= s.glow.step(held as u32 as f32, Tuning::new(if held { 0.16 } else { 0.55 }, 1.), motion.dt);
    moving |= s.hover.step(r.hovered() as u32 as f32, Tuning::new(0.22, 1.), motion.dt);
    if moving {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, s));

    let strength = if motion.reduced { 0. } else { 1. };
    let grow = (rest.height() * 0.16).min(7.) * s.press.value * strength;
    let p = vec2(s.pull[0].value, s.pull[1].value) * strength;
    let stretch = vec2(p.x.abs() * 0.55 - p.y.abs() * 0.22, p.y.abs() * 0.55 - p.x.abs() * 0.22);
    let rect = if shaped { Rect::from_center_size(rest.center() + p * 0.5, rest.size() + Vec2::splat(grow) + stretch) } else { rest };
    let d = darkness(ui);
    let v = ui.visuals();
    let (tint, ink) = match kind {
        Kind::Plain => (None, v.text_color()),
        Kind::Main => (Some(v.text_color()), v.panel_fill),
    };
    let press = s.press.value.max(0.);
    let mut m = Material { blur: 24., ..Material::REGULAR };
    if let Some(c) = tint {
        m.tint = Some(Color { a: 0.86, ..c.into() });
        m.inner_glow = 0.15;
        m.rim = 0.8;
        m.shadow_tint = 0.7;
    }
    m.refraction *= 1. + 0.25 * press;
    m.shadow *= 1. + 0.35 * press;
    let mut glass = Glass::new(rect, Corner::Capsule, m, d);
    glass.brightness = 0.02 * press + 0.03 * s.hover.value;
    glass.light_bend = p.x * 0.018;
    glass.glow = (s.glow.value > 0.003).then(|| (rect.center() + s.at * (rect.width() / rest.width()), s.glow.value.clamp(0., 1.)));
    draw(ui, vec![Op::Glass(glass)]);
    ui.painter().galley_with_override_text_color(rect.center() - text.size() * 0.5, text, ink);
    if r.has_focus() {
        ui.painter().rect_stroke(rect.expand(3.), 19, Stroke::new(1.5_f32, ui.visuals().text_color().gamma_multiply(0.6)), StrokeKind::Outside);
    }
    if r.clicked() {
        crate::sound::click();
    }
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    struct State {
        on: bool,
        flips: u32,
        value: f64,
        pick: usize,
        clicks: u32,
        places: [Rect; 4],
    }

    fn play(steps: &[(f32, f32, Option<bool>)], from: impl Fn(&[Rect; 4]) -> Pos2) -> (State, usize) {
        let ctx = Context::default();
        let mut s = State { on: false, flips: 0, value: 5., pick: 0, clicks: 0, places: [Rect::ZERO; 4] };
        let (mut time, mut quiet) = (0., 0);
        let origin = |s: &State| from(&s.places);
        for i in 0..steps.len() + 200 {
            let mut events = vec![];
            if let Some((dx, dy, press)) = i.checked_sub(3).and_then(|i| steps.get(i)) {
                let pos = origin(&s) + vec2(*dx, *dy);
                events.push(Event::PointerMoved(pos));
                if let Some(pressed) = press {
                    events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: *pressed, modifiers: Modifiers::NONE });
                }
            }
            time += 1. / 60.;
            let input = RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.))), events, ..Default::default() };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let mut place = |i: usize, ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| s.places[i] = ui.scope(add).response.rect;
                    place(0, ui, &mut |ui| {
                        if switch(ui, s.on, "switch") {
                            s.on = !s.on;
                            s.flips += 1;
                        }
                    });
                    place(1, ui, &mut |ui| {
                        slider(ui, 200., &mut s.value, 0.0..=10., 1., "slider");
                    });
                    place(2, ui, &mut |ui| {
                        if let Some(at) = segmented(ui, s.pick, &["One", "Two", "Three"], "pick") {
                            s.pick = at;
                        }
                    });
                    place(3, ui, &mut |ui| s.clicks += button(ui, "Press", Kind::Main).clicked() as u32);
                });
            });
            quiet = if output.viewport_output[&ViewportId::ROOT].repaint_delay.is_zero() { 0 } else { quiet + 1 };
        }
        (s, quiet)
    }

    #[test]
    fn a_click_flips_the_switch_once_and_goes_quiet() {
        let (s, quiet) = play(&[(0., 0., Some(true)), (0., 0., None), (0., 0., Some(false))], |p| p[0].center());
        assert!(s.on && s.flips == 1);
        assert!(quiet > 60, "{quiet}");
    }

    #[test]
    fn dragging_the_switch_follows_the_side_it_is_dropped_on() {
        let start = |p: &[Rect; 4]| p[0].left_center() + vec2(16., 0.);
        let (s, ..) = play(&[(0., 0., Some(true)), (10., 0., None), (24., 0., None), (24., 0., Some(false))], start);
        assert!(s.on && s.flips == 1);
        let (s, ..) = play(&[(0., 0., Some(true)), (20., 0., None), (2., 0., None), (2., 0., Some(false))], start);
        assert!(!s.on && s.flips == 0);
    }

    #[test]
    fn the_slider_steps_and_stays_in_range() {
        let (s, quiet) = play(&[(0., 0., Some(true)), (52., 0., None), (52., 0., Some(false))], |p| p[1].center());
        assert_eq!(s.value, 8.);
        assert!(quiet > 60);
        let (s, ..) = play(&[(0., 0., Some(true)), (900., 0., None), (900., 0., Some(false))], |p| p[1].center());
        assert_eq!(s.value, 10.);
    }

    #[test]
    fn segments_and_buttons_react_once() {
        let (s, ..) = play(&[(0., 0., Some(true)), (0., 0., Some(false))], |p| p[2].right_center() - vec2(20., 0.));
        assert_eq!(s.pick, 2);
        let (s, ..) = play(&[(0., 0., Some(true)), (0., 0., Some(false))], |p| p[3].center());
        assert_eq!(s.clicks, 1);
    }
}
