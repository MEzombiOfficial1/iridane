use super::{lerp, smoothstep, Color, Corner, Glass, Material, Spring, Tuning, POINTS};
use eframe::egui::*;
use std::f32::consts::TAU;

const CHASE: Tuning = Tuning::new(0.628, 0.5);
const SETTLE: Tuning = Tuning::new(0.36, 0.76);
const STRETCH: f32 = 0.159;

pub fn rubber(distance: f32, limit: f32) -> f32 {
    let a = distance.abs() * 0.55;
    distance.signum() * (1. - 1. / (a / limit + 1.)) * limit
}

pub struct Motion {
    pub dt: f32,
    pub time: f64,
    pub reduced: bool,
}

impl Motion {
    pub fn new(ui: &Ui) -> Self {
        let (dt, time) = ui.input(|i| (i.stable_dt.min(0.05), i.time));
        Self { dt, time, reduced: ui.style().animation_time <= 0. }
    }

    pub fn tuning(&self, t: Tuning) -> Tuning {
        if self.reduced { Tuning::new(t.response.min(0.25), 1.) } else { t }
    }
}

#[derive(Default)]
pub struct Drag {
    pub held: Option<f32>,
    pub drop: Option<f32>,
    pub moving: bool,
    pub released: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Thumb {
    pub pos: Spring,
    pub lift: Spring,
    chase: Spring,
    half: f32,
    grab: Option<(f32, f32, bool)>,
    last: f32,
    tap: Option<(f64, f32)>,
}

pub struct Frame {
    pub size: Vec2,
    pub lift: f32,
    pub bend: f32,
    pub rest: bool,
}

impl Thumb {
    pub fn load(ui: &Ui, id: Id) -> Self {
        ui.data(|d| d.get_temp(id.with("droplet"))).unwrap_or_default()
    }

    pub fn store(self, ui: &Ui, id: Id) {
        ui.data_mut(|d| d.insert_temp(id.with("droplet"), self));
    }

    pub fn drag(&mut self, ui: &Ui, r: &Response, left: f32, range: std::ops::RangeInclusive<f32>, limit: f32, rate: f32, motion: &Motion) -> Drag {
        let down = r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
        let pointer = ui.input(|i| i.pointer.latest_pos()).map(|p| p.x);
        if down && self.grab.is_none() {
            let start = ui.input(|i| i.pointer.press_origin()).map_or(left, |p| p.x);
            let dx = start - left - self.pos.value;
            let hit = dx.abs() <= self.half;
            self.grab = Some((if hit { dx } else { 0. }, start, false));
            self.last = start;
            self.tap = (!hit && !motion.reduced).then_some((motion.time, rate));
        }
        let Some((offset, start, mut moved)) = self.grab else { return Drag::default() };
        let x = pointer.unwrap_or(self.last);
        self.last = x;
        moved |= (x - start).abs() > 4.;
        if moved {
            self.tap = None;
        }
        self.grab = down.then_some((offset, start, moved));
        let raw = x - left - offset;
        let kept = raw.clamp(*range.start(), *range.end());
        Drag { held: down.then(|| kept + rubber(raw - kept, limit)), drop: (!down && moved).then_some(kept), moving: moved, released: !down }
    }

    fn elapsed(&mut self, motion: &Motion) -> f32 {
        let Some((start, rate)) = self.tap else { return motion.dt };
        let age = (motion.time - start) as f32;
        if age >= 0.48 || motion.reduced {
            self.tap = None;
            return motion.dt;
        }
        let dt = if age == 0. { motion.dt.min(1. / 60.) } else { motion.dt };
        dt * lerp(rate, 1., smoothstep(0.26, 0.48, age))
    }

    pub fn step(&mut self, ctx: &Context, motion: &Motion, target: f32, follow: Tuning, raised: bool, rest: Vec2, lifted: Vec2) -> Frame {
        let limit = 2.4 * (rest.y / 24.).clamp(1., 3.);
        let dt = self.elapsed(motion);
        let mut moving = self.pos.step_within(target, motion.tuning(follow), dt, POINTS);
        let up = raised || ((self.pos.value - target).abs() > rest.x * 0.18 && self.lift.value > 0.3);
        moving |= self.lift.step(up as u32 as f32, motion.tuning(if up { Tuning::new(0.27, 0.72) } else { SETTLE }), dt);
        let lift = self.lift.value.max(0.);
        let base = rest + (lifted - rest) * lift;
        let gain = 0.2 + 0.8 * lift.min(1.);
        let stretch = base.max_elem() * STRETCH / (limit * 1000.) * gain;
        moving |= self.chase.step_within(self.pos.velocity, CHASE, dt, POINTS / (stretch * TAU / CHASE.response).max(1e-6));
        if moving {
            ctx.request_repaint();
        }
        let s = if motion.reduced { 0. } else { STRETCH * (self.chase.velocity / 1000. / limit).tanh() };
        let w = 1. + s * gain;
        let size = vec2(base.x * w, base.y / w);
        self.half = size.x * 0.5;
        Frame { size, lift, bend: (self.pos.velocity / 1800.).clamp(-0.35, 0.35), rest: !moving && !raised }
    }
}

impl Frame {
    pub fn rect(&self, ui: &Ui, center: Pos2) -> Rect {
        let rect = Rect::from_center_size(center, self.size);
        if self.rest { snap(rect, ui.ctx().pixels_per_point()) } else { rect }
    }

    pub fn glass(&self, rect: Rect, knob: Color, k: f32, darkness: f32) -> Glass {
        let lens = Material::LENS.scaled(k);
        let rest = Material {
            refraction: 0.,
            outer_refraction: 0.,
            dispersion: 0.,
            blur: 9.,
            inner_glow: 0.,
            inner_shadow: 0.,
            dark_edge: 0.,
            rim: 1.,
            rim_base: 0.3,
            rim_width: 0.6 * k.max(1.).sqrt(),
            light_spill: 0.,
            shadow: 0.15,
            shadow_radius: 9. * k,
            shadow_y: 2.5 * k,
            shadow_tint: 0.,
            tint: Some(knob),
            tint_follow: 0.,
            ..lens
        };
        let t = self.lift.clamp(0., 1.);
        let mut m = rest.lerp(&lens, t);
        m.tint = Some(knob.fade((1. - t * 1.35).max(0.).powf(1.2)));
        m.tint_follow = 0.;
        m.blur = lerp(9., lens.blur, (t * 1.1).min(1.));
        let mut glass = Glass::new(rect, Corner::Capsule, m, darkness);
        glass.light_bend = self.bend;
        glass
    }
}

pub fn snap(rect: Rect, scale: f32) -> Rect {
    let round = |x: f32| (x * scale).round() / scale;
    Rect::from_min_max(pos2(round(rect.min.x), round(rect.min.y)), pos2(round(rect.max.x), round(rect.max.y)))
}
