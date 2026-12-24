use crate::config::Look;
use crate::device::{Rgb, Shape};
use crate::games::Match;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const BANDS: usize = 24;
pub const WIDE: usize = 32;
pub const HIGH: usize = 18;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Effect {
    Static,
    Gradient,
    Breathe,
    Cycle,
    #[default]
    Rainbow,
    Wave,
    Spin,
    Comet,
    Chase,
    Scanner,
    Ripple,
    Twinkle,
    Rain,
    Fire,
    Aurora,
    Plasma,
    Heartbeat,
    Storm,
    Screen,
    Spectrum,
    Beat,
    Meter,
    Load,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Calm,
    Motion,
    Live,
}

impl Effect {
    pub const ALL: [(Self, &'static str, Family); 24] = [
        (Self::Static, "Static", Family::Calm),
        (Self::Gradient, "Gradient", Family::Calm),
        (Self::Breathe, "Breathe", Family::Calm),
        (Self::Cycle, "Cycle", Family::Calm),
        (Self::Aurora, "Aurora", Family::Calm),
        (Self::Plasma, "Plasma", Family::Calm),
        (Self::Twinkle, "Twinkle", Family::Calm),
        (Self::Off, "Off", Family::Calm),
        (Self::Rainbow, "Rainbow", Family::Motion),
        (Self::Wave, "Wave", Family::Motion),
        (Self::Spin, "Spin", Family::Motion),
        (Self::Comet, "Comet", Family::Motion),
        (Self::Chase, "Chase", Family::Motion),
        (Self::Scanner, "Scanner", Family::Motion),
        (Self::Ripple, "Ripple", Family::Motion),
        (Self::Rain, "Rain", Family::Motion),
        (Self::Fire, "Fire", Family::Motion),
        (Self::Heartbeat, "Heartbeat", Family::Motion),
        (Self::Storm, "Storm", Family::Motion),
        (Self::Screen, "Screen", Family::Live),
        (Self::Spectrum, "Spectrum", Family::Live),
        (Self::Beat, "Beat", Family::Live),
        (Self::Meter, "Meter", Family::Live),
        (Self::Load, "CPU load", Family::Live),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|e| e.0 == self).map_or("", |e| e.1)
    }

    pub fn family(self) -> Family {
        Self::ALL.iter().find(|e| e.0 == self).map_or(Family::Calm, |e| e.2)
    }

    pub fn palette(self) -> Vec<Rgb> {
        let colors: &[u32] = match self {
            Self::Static => &[0x38bdf8],
            Self::Breathe => &[0x38bdf8, 0xa855f7],
            Self::Heartbeat => &[0xff1f3d],
            Self::Fire => &[0xff2a00, 0xff7a00, 0xffd23f],
            Self::Aurora => &[0x19f5a1, 0x1ac8ff, 0x8b3dff],
            Self::Storm => &[0x0b1f5c, 0xcfe4ff],
            Self::Rain => &[0x1fb6ff, 0x0a2a66],
            Self::Load => &[0x22d3ee, 0x34d399, 0xfbbf24, 0xff2d2d],
            Self::Spectrum | Self::Meter => &[0x22d3ee, 0x6366f1, 0xf43f5e],
            Self::Beat | Self::Comet | Self::Spin => &[0x22d3ee, 0xe879f9],
            _ => &[0x38bdf8, 0x8b5cf6, 0xf43f5e],
        };
        colors.iter().map(|c| Rgb::hex(*c)).collect()
    }

    pub fn colored(self) -> bool {
        !matches!(self, Self::Cycle | Self::Rainbow | Self::Screen | Self::Off)
    }

    pub fn moving(self) -> bool {
        !matches!(self, Self::Static | Self::Gradient | Self::Off)
    }

    pub fn timed(self) -> bool {
        self.moving() && self.family() != Family::Live
    }

    pub fn sized(self) -> bool {
        matches!(self, Self::Gradient | Self::Rainbow | Self::Wave | Self::Spin | Self::Comet | Self::Chase | Self::Scanner | Self::Ripple | Self::Twinkle | Self::Rain | Self::Fire | Self::Aurora | Self::Plasma)
    }
}

#[derive(Clone, Debug)]
pub struct Senses {
    pub screen: Vec<[f32; 3]>,
    pub bands: [f32; BANDS],
    pub level: f32,
    pub bass: f32,
    pub load: f32,
    pub game: Option<Match>,
}

impl Default for Senses {
    fn default() -> Self {
        Self { screen: vec![[0.; 3]; WIDE * HIGH], bands: [0.; BANDS], level: 0., bass: 0., load: 0., game: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub along: f32,
    pub x: f32,
    pub y: f32,
    pub round: bool,
}

pub fn spots(shape: &Shape, count: usize) -> Vec<Spot> {
    let part = |i: usize| if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
    match shape {
        Shape::Line => (0..count).map(|i| Spot { along: part(i), x: part(i), y: 0.5, round: false }).collect(),
        Shape::Ring => (0..count)
            .map(|i| {
                let along = i as f32 / count as f32;
                let (sin, cos) = ((along - 0.25) * TAU).sin_cos();
                Spot { along, x: 0.5 + 0.5 * cos, y: 0.5 + 0.5 * sin, round: true }
            })
            .collect(),
        Shape::Map(at) => (0..count).map(|i| at.get(i).copied().unwrap_or([0.5; 2])).map(|[x, y]| Spot { along: x, x, y, round: false }).collect(),
    }
}

fn blend(colors: &[Rgb], at: f32, wrap: bool) -> Rgb {
    match colors {
        [] => Rgb::BLACK,
        [one] => *one,
        many => {
            let spans = if wrap { many.len() } else { many.len() - 1 };
            let place = if wrap { at.rem_euclid(1.) } else { at.clamp(0., 1.) } * spans as f32;
            let index = (place as usize).min(spans - 1);
            many[index].mix(many[(index + 1) % many.len()], place - index as f32)
        }
    }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - x.floor()), ease(y - y.floor()));
    let row = |dy: i32| hash(ix, iy + dy) + (hash(ix + 1, iy + dy) - hash(ix, iy + dy)) * fx;
    row(0) + (row(1) - row(0)) * fy
}

fn fall(distance: f32, reach: f32) -> f32 {
    (1. - distance / reach.max(0.001)).clamp(0., 1.)
}

pub struct Stage<'a> {
    pub time: f64,
    pub senses: &'a Senses,
    pub index: usize,
    pub total: usize,
    pub leds: usize,
}

fn screen(senses: &Senses, spot: Spot, index: usize) -> Rgb {
    let (x, y) = if spot.round || (spot.y - 0.5).abs() > 0.001 { (spot.x, spot.y) } else { (spot.along, if index % 2 == 0 { 0.8 } else { 0.2 }) };
    let (column, row) = ((x * (WIDE - 1) as f32).round() as usize, (y * (HIGH - 1) as f32).round() as usize);
    let mut sum = [0.; 3];
    let mut weight = 0.;
    for dy in 0..5 {
        for dx in 0..5 {
            let (at, down) = (column + dx, row + dy);
            if at >= 2 && down >= 2 && at - 2 < WIDE && down - 2 < HIGH {
                let cell = senses.screen[(down - 2) * WIDE + at - 2];
                (0..3).for_each(|c| sum[c] += cell[c]);
                weight += 1.;
            }
        }
    }
    let [r, g, b] = sum.map(|c| (c / weight * 255.).clamp(0., 255.) as u8);
    Rgb(r, g, b)
}

fn paint_one(look: &Look, stage: &Stage, spot: Spot, number: usize) -> Rgb {
    let colors = &look.colors[..];
    let first = colors.first().copied().unwrap_or(Rgb::WHITE);
    let second = colors.get(1).copied().unwrap_or(Rgb::BLACK);
    let speed = 0.08 + look.speed * look.speed * 1.6;
    let clock = stage.time * speed as f64;
    let turn = clock.fract() as f32;
    let shift = if look.linked { stage.index as f32 / stage.total.max(1) as f32 } else { 0. };
    let local = if look.reverse { 1. - spot.along } else { spot.along };
    let chain = if look.linked && !spot.round { (stage.index as f32 + local) / stage.total.max(1) as f32 } else { local + if spot.round { shift } else { 0. } };
    let size = look.size.clamp(0., 1.);
    let seed = stage.index as i32 * 977 + number as i32;
    let senses = stage.senses;
    match look.effect {
        Effect::Off => Rgb::BLACK,
        Effect::Static => first,
        Effect::Gradient => blend(colors, chain * (0.5 + size) + if spot.round { 0. } else { 0.25 - size * 0.5 }, spot.round),
        Effect::Breathe => {
            let wave = 0.5 - 0.5 * (((clock * 2.).fract() as f32 - shift * 0.25) * TAU).cos();
            let color = colors[((clock * 2.) as usize) % colors.len().max(1)];
            color.scale(0.04 + 0.96 * wave * wave)
        }
        Effect::Cycle => Rgb::hue(turn + shift * 0.3),
        Effect::Rainbow => Rgb::hue(chain * (1.6 - size * 1.3).max(if spot.round { 1. } else { 0.3 }) - turn * 2.),
        Effect::Wave => {
            let turns = if spot.round { 1. } else { 1.8 - size * 1.5 };
            blend(colors, chain * turns - turn * 2., true)
        }
        Effect::Spin => {
            let at = (local - turn * 3. + shift).rem_euclid(1.);
            let edge = 0.25 + size * 0.5;
            let blur = 0.08;
            first.mix(second, ((at - edge) / blur).clamp(0., 1.) * ((1. - at) / blur).clamp(0., 1.))
        }
        Effect::Comet => {
            let head = (clock * 2.4).fract() as f32;
            let behind = (head - chain).rem_euclid(1.);
            let light = fall(behind, 0.15 + size * 0.7);
            let lap = (clock * 2.4 - behind as f64).floor().max(0.) as usize;
            colors[lap % colors.len().max(1)].scale(light * light * light)
        }
        Effect::Chase => {
            let count = 3. + (1. - size) * 6.;
            let at = (chain * count - turn * 6.).rem_euclid(1.);
            let light = fall((at - 0.5).abs(), 0.42);
            second.scale(0.12).mix(first, light * light * (3. - 2. * light))
        }
        Effect::Scanner => {
            let sway = 0.5 - 0.5 * (turn * 2. * TAU).cos();
            let light = fall((local - sway).abs(), 0.12 + size * 0.35);
            blend(colors, sway, false).scale(light * light)
        }
        Effect::Ripple => {
            let far = if spot.round { shift + (local - 0.5).abs() } else { ((spot.x - 0.5).powi(2) + (spot.y - 0.5).powi(2)).sqrt() * 1.4 };
            let at = (far * (2.4 - size * 1.6) - turn * 4.).rem_euclid(1.);
            blend(colors, (clock * 0.7) as f32 + far, true).scale(0.05 + 0.95 * at.powi(3))
        }
        Effect::Twinkle => {
            let rate = 0.8 + hash(seed, 3) * 1.4;
            let phase = clock * 3. * rate as f64 + hash(seed, 7) as f64 * 40.;
            let cycle = phase.floor() as i32;
            let lit = hash(seed, cycle) < 0.25 + size * 0.6;
            let part = phase.fract() as f32;
            let light = if lit { (part * TAU * 0.5).sin().powi(2) } else { 0. };
            colors[(hash(cycle, seed) * colors.len() as f32) as usize % colors.len().max(1)].scale(light)
        }
        Effect::Rain => {
            let lane = (spot.x * 23.) as i32 * 31 + stage.index as i32;
            let height = if spot.round || spot.y == 0.5 { local } else { 1. - spot.y };
            let drop = (clock * (2. + hash(lane, 1) as f64 * 1.5) + hash(lane, 2) as f64).fract() as f32;
            let light = fall((height + drop - 1.).rem_euclid(1.), 0.12 + size * 0.4);
            second.scale(0.25).mix(first, light * light)
        }
        Effect::Fire => {
            let rise = clock * 5.;
            let height = if spot.round { 0.5 - 0.5 * (spot.y * 2. - 1.) } else if spot.y == 0.5 { 0.3 } else { 1. - spot.y };
            let rough = noise(local * (9. - size * 6.) + seed as f32 * 0.05, (rise % 4096.) as f32) * 0.65 + noise(local * 19. + 40., ((rise * 2.1) % 4096.) as f32) * 0.35;
            let heat = (rough * 1.35 - height * 0.45 + 0.05).clamp(0., 1.);
            blend(colors, heat * 1.1 - 0.1, false).scale((heat * 1.6).min(1.).powf(1.4))
        }
        Effect::Aurora => {
            let drift = (clock * 1.2 % 4096.) as f32;
            let wide = 1.2 + (1. - size) * 3.;
            let veil = noise(chain * wide * 2. + drift, drift * 0.7);
            let tone = noise(chain * wide + 50. - drift * 0.6, spot.y + drift * 0.5);
            blend(colors, tone * 1.3 - 0.15, false).scale(0.12 + 0.88 * (veil * 1.4 - 0.2).clamp(0., 1.))
        }
        Effect::Plasma => {
            let time = (clock * 2. % 4096.) as f32 * TAU * 0.5;
            let wide = 3. + (1. - size) * 7.;
            let (x, y) = (spot.x + shift, spot.y);
            let field = (x * wide + time).sin() + (y * wide * 0.8 - time * 0.7).sin() + ((x + y) * wide * 0.6 + time * 0.5).sin();
            blend(colors, field / 6. + 0.5, true)
        }
        Effect::Heartbeat => {
            let at = (clock * 2.2).fract() as f32;
            let thump = |from: f32, power: f32| if at > from { (-(at - from) * 11.).exp() * power } else { 0. };
            first.scale(0.06 + 0.94 * thump(0., 1.).max(thump(0.2, 0.75)))
        }
        Effect::Storm => {
            let beat = clock * 3.;
            let cell = beat.floor() as i32;
            let age = beat.fract() as f32;
            let strike = hash(cell, 11) < 0.35 && hash(cell, seed / 3) < 0.7;
            let flash = if strike { (-age * 9.).exp() * (0.6 + 0.4 * (age * 60.).sin().abs()) } else { 0. };
            first.scale(0.25 + 0.2 * noise(chain * 3., (beat % 4096.) as f32)).mix(second, flash)
        }
        Effect::Screen => screen(senses, spot, stage.index),
        Effect::Spectrum => {
            let place = chain.rem_euclid(1.);
            let mirrored = if spot.round { 1. - (local * 2. - 1.).abs() } else { place };
            let band = mirrored * (BANDS - 1) as f32;
            let low = band as usize;
            let value = senses.bands[low] + (senses.bands[(low + 1).min(BANDS - 1)] - senses.bands[low]) * band.fract();
            let tall = !spot.round && spot.y != 0.5;
            let light = if tall { ((value - (1. - spot.y)) * 6. + 0.5).clamp(0., 1.) } else { value };
            blend(colors, if tall { 1. - spot.y } else { mirrored }, false).scale(0.03 + 0.97 * light)
        }
        Effect::Beat => {
            let color = blend(colors, chain + clock as f32, true);
            color.scale(0.06 + 0.94 * senses.bass)
        }
        Effect::Meter => {
            let place = if spot.round { 1. - (local * 2. - 1.).abs() } else { chain };
            blend(colors, place, false).scale(0.03 + 0.97 * ((senses.level - place) * stage.leds as f32 * 0.5 + 0.5).clamp(0., 1.))
        }
        Effect::Load => blend(colors, senses.load, false),
    }
}

fn game(state: &Match, spot: Spot, time: f64) -> Rgb {
    let full = Rgb::hex(0x22e07a);
    let low = Rgb::hex(0xff1a2e);
    let tone = low.mix(full, state.health * 1.3 - 0.2);
    let mut color = tone.scale(if spot.along <= state.health { 1. } else { 0.06 });
    if state.health < 0.25 && state.alive {
        color = color.scale(0.45 + 0.55 * (time * 7.).sin().abs() as f32);
    }
    if !state.alive {
        color = Rgb::hex(0x5a0010).scale(0.3 + 0.3 * (time * 1.5).sin().abs() as f32);
    }
    if let Some(left) = state.bomb {
        let rate = 1. + (1. - left) * 7.;
        color = color.scale(0.25).mix(Rgb::hex(0xff3b00), if (time * rate as f64).fract() < 0.35 { 1. } else { 0. });
    }
    color.mix(Rgb::hex(0xff7a00), state.burning * (0.6 + 0.4 * (time * 13.).sin() as f32)).mix(Rgb::hex(0xffc93c), state.triumph).mix(Rgb::WHITE, state.flash)
}

pub fn paint(look: &Look, stage: &Stage, spots: &[Spot], out: &mut [Rgb]) {
    for (number, (spot, color)) in spots.iter().zip(out).enumerate() {
        *color = match &stage.senses.game {
            Some(state) => game(state, *spot, stage.time),
            None => paint_one(look, stage, *spot, number),
        }
        .scale(look.brightness);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes() -> [Vec<Spot>; 4] {
        [spots(&Shape::Line, 40), spots(&Shape::Ring, 8), spots(&Shape::grid(22, 6), 132), spots(&Shape::Line, 1)]
    }

    #[test]
    fn every_effect_draws_on_every_shape() {
        let senses = Senses { bands: [0.7; BANDS], level: 0.8, bass: 0.9, load: 0.5, screen: vec![[0.5, 0.2, 0.9]; WIDE * HIGH], ..Default::default() };
        for (effect, name, _) in Effect::ALL {
            for colors in [effect.palette(), vec![Rgb::hex(0xff0000)]] {
                for size in [0., 0.5, 1.] {
                    let look = Look { effect, colors: colors.clone(), size, ..Default::default() };
                    let mut brightest = 0;
                    for spots in shapes() {
                        let mut out = vec![Rgb::BLACK; spots.len()];
                        for step in 0..120 {
                            let stage = Stage { time: 1e6 + step as f64 * 0.21, senses: &senses, index: step % 3, total: 3, leds: out.len() };
                            paint(&look, &stage, &spots, &mut out);
                            brightest = out.iter().map(|c| c.0.max(c.1).max(c.2)).fold(brightest, u8::max);
                        }
                    }
                    assert_eq!(brightest > 60, effect != Effect::Off, "{name} {brightest}");
                }
            }
        }
    }

    #[test]
    fn moving_effects_have_no_jumps() {
        let senses = Senses::default();
        for effect in [Effect::Rainbow, Effect::Wave, Effect::Breathe, Effect::Cycle, Effect::Aurora, Effect::Plasma, Effect::Fire, Effect::Scanner] {
            let look = Look { effect, colors: effect.palette(), ..Default::default() };
            let spots = spots(&Shape::Ring, 16);
            let mut last: Option<Vec<Rgb>> = None;
            for step in 0..2400 {
                let mut out = vec![Rgb::BLACK; 16];
                paint(&look, &Stage { time: 5000. + step as f64 / 120., senses: &senses, index: 0, total: 1, leds: 16 }, &spots, &mut out);
                if let Some(last) = &last {
                    let jump = out.iter().zip(last).map(|(a, b)| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)).max(a.2.abs_diff(b.2))).max().unwrap();
                    assert!(jump < 48, "{effect:?} {jump} at {step}");
                }
                last = Some(out);
            }
        }
    }
}
