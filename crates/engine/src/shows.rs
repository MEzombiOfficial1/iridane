use crate::device::Rgb;
use crate::effects::{blend, fall, hash, mosaic, noise, sample, solid, Effect, Senses, Spot, BANDS};
use std::f32::consts::TAU;

pub struct View<'a> {
    pub colors: &'a [Rgb],
    pub senses: &'a Senses,
    pub spot: Spot,
    pub clock: f64,
    pub time: f64,
    pub chain: f32,
    pub local: f32,
    pub shift: f32,
    pub size: f32,
    pub index: usize,
    pub number: usize,
    pub seed: i32,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn wave(turn: f32) -> f32 {
    0.5 + 0.5 * (turn * TAU).sin()
}

fn apart(a: f32, b: f32) -> f32 {
    ((a - b + 0.5).rem_euclid(1.) - 0.5).abs()
}

impl View<'_> {
    fn color(&self, at: usize) -> Rgb {
        self.colors.get(at % self.colors.len().max(1)).copied().unwrap_or(Rgb::WHITE)
    }

    fn drift(&self, rate: f64) -> f32 {
        (self.clock * rate % 4096.) as f32
    }

    fn turn(&self, rate: f64) -> f32 {
        (self.clock * rate).fract() as f32
    }

    fn cycle(&self, rate: f64, offset: f32) -> (i32, f32) {
        let at = self.clock * rate + offset as f64;
        (at.floor() as i32, at.fract() as f32)
    }

    fn x(&self) -> f32 {
        if self.spot.round { self.spot.x + self.index as f32 * 0.8 } else { self.chain * 2. }
    }

    fn up(&self) -> f32 {
        if self.spot.round || self.spot.y != 0.5 { 1. - self.spot.y } else { self.local }
    }

    fn middle(&self) -> f32 {
        if self.spot.round { apart(self.local, 0.) * 2. } else { (self.local - 0.5).abs() * 2. }
    }

    fn gap(&self, at: f32) -> f32 {
        if self.spot.round { apart(self.local, at) } else { (self.local - at).abs() }
    }

    fn cloud(&self, wide: f32, rate: f64) -> f32 {
        let time = self.drift(rate);
        noise(self.x() * wide + time, self.spot.y * wide - time * 0.6) * 0.65 + noise(self.x() * wide * 2.1 - time * 0.7 + 60., self.spot.y * wide * 2.1 + time) * 0.35
    }

    fn glint(&self, rate: f64, share: f32) -> f32 {
        let (cycle, part) = self.cycle(rate * (0.7 + hash(self.seed, 3) as f64 * 0.7), hash(self.seed, 7) * 40.);
        if hash(self.seed, cycle) < share { (part * TAU * 0.5).sin().powi(2) } else { 0. }
    }

    fn drops(&self, rate: f64, reach: f32) -> f32 {
        let lane = (self.spot.x * 23.) as i32 * 31 + self.index as i32;
        let at = (self.clock * rate * (1. + hash(lane, 1) as f64 * 0.6) + hash(lane, 2) as f64).fract() as f32;
        let behind = (self.up() + at - 1.).rem_euclid(1.);
        fall(behind, reach).max(fall(1. - behind, 0.12))
    }

    pub fn draw(&self, effect: Effect) -> Rgb {
        let (first, second) = (self.color(0), self.colors.get(1).copied().unwrap_or(Rgb::BLACK));
        let last = self.colors.last().copied().unwrap_or(Rgb::WHITE);
        let (size, local, chain) = (self.size, self.local, self.chain);
        let wide = 0.8 + (1. - size) * 2.4;
        match effect {
            Effect::Sunset => blend(self.colors, self.up() * 0.75 + 0.22 * wave(self.turn(0.5)) + (self.cloud(wide, 0.6) - 0.5) * 0.35, false),
            Effect::Nebula => {
                let gas = blend(self.colors, (self.cloud(wide, 0.5) - 0.5) * 1.9 + 0.5, false).scale(0.25 + 0.75 * smooth(self.cloud(wide * 1.4, 0.9) * 1.4 - 0.2));
                gas.mix(Rgb::WHITE, self.glint(2.2, 0.08) * 0.85)
            }
            Effect::Galaxy => {
                let arms = wave(chain * 2. - self.turn(1.) + 0.15 * wave(self.turn(0.5)));
                blend(self.colors, chain - self.turn(0.5), true).scale(0.12 + 0.88 * arms * arms).mix(Rgb::WHITE, self.glint(2.8, 0.06 + size * 0.12))
            }
            Effect::Fireflies => second.scale(0.35).mix(first, self.glint(1.4, 0.12 + size * 0.3)),
            Effect::Snowfall => second.scale(0.4).mix(first, self.drops(0.7, 0.12 + size * 0.3).powi(2)),
            Effect::Moonlight => second.mix(first, smooth(1. - apart(chain, self.turn(0.4)) * (4.5 - size * 2.5))),
            Effect::Silk => {
                let time = self.drift(0.6);
                blend(self.colors, 0.5 + 0.5 * (self.x() * wide * 2.4 + time * 2. + (self.spot.y * 3. - time * 1.3).sin() * 1.4).sin(), false)
            }
            Effect::Bloom => {
                let open = wave(self.turn(0.8) - self.shift * 0.3) * 1.25;
                let color = blend(self.colors, self.middle() * 0.8 + self.turn(0.25), true);
                color.scale(0.08 + 0.92 * smooth((open - self.middle()) / (0.25 + size * 0.5) + 0.5))
            }
            Effect::Pastel => Rgb::hsv(self.turn(0.4) + chain * (0.15 + (1. - size) * 0.6), 0.48, 1.),
            Effect::Zen => {
                let (cycle, part) = self.cycle(0.5, 0.);
                let air = if part < 0.35 { part / 0.35 } else if part < 0.5 { 1. } else { 1. - (part - 0.5) / 0.5 };
                self.color(cycle.max(0) as usize).scale(0.05 + 0.95 * smooth(air))
            }
            Effect::Tide => {
                let level = 0.1 + 0.8 * wave(self.turn(0.7) - self.shift * 0.4) + 0.05 * (self.x() * 9. + self.drift(5.)).sin();
                last.scale(0.1).mix(blend(self.colors, self.up(), false), smooth((level - self.up()) * 5. + 0.5))
            }
            Effect::Embers => {
                let glow = noise(self.seed as f32 * 1.7, self.drift(1.6)) * 0.6 + self.cloud(wide, 0.8) * 0.4;
                blend(self.colors, glow * 1.5 - 0.25, false).scale((glow * 1.5).min(1.).powi(2))
            }
            Effect::Forest => blend(self.colors, (self.cloud(wide * 1.6, 0.4) - 0.5) * 2. + 0.5, false).scale(0.35 + 0.65 * self.cloud(wide * 2.4, 0.9)),
            Effect::Sakura => {
                let petal = self.drops(0.5, 0.25 + size * 0.3);
                blend(self.colors, self.cloud(wide, 0.4), false).scale(0.3).mix(first, petal * petal)
            }
            Effect::Opal => Rgb::hsv(self.cloud(wide, 0.35) * 1.6 + self.turn(0.15), 0.32 + 0.38 * self.cloud(wide * 1.7, 0.7), 1.),
            Effect::Drift => blend(self.colors, self.turn(0.35) + self.index as f32 * 0.382, true),
            Effect::Duet => first.mix(second, smooth(0.5 + (chain * TAU - self.turn(0.6) * TAU).sin() * (0.7 + (1. - size) * 2.))),
            Effect::Frost => blend(self.colors, self.cloud(wide, 0.35) * 0.65, false).scale(0.75).mix(Rgb::WHITE, self.glint(4., 0.1 + size * 0.2).powi(3)),
            Effect::Starlight => second.scale(0.35).mix(first, self.glint(1.8, 0.2 + size * 0.4).powi(2)),
            Effect::Clouds => first.mix(second, smooth((self.cloud(wide * 1.2, 0.7) - 0.42) * 3.5)),
            Effect::Velvet => first.scale(0.22 + 0.78 * smooth(self.cloud(wide * 1.3, 0.7) * 1.5 - 0.25)),
            Effect::Halo => first.scale(0.45).mix(second, smooth(1. - apart(local, self.turn(0.7)) / (0.18 + size * 0.3))),
            Effect::Honey => {
                let time = self.drift(0.5);
                let flow = noise(self.x() * wide * 1.4, self.up() * wide * 1.2 + time) * 0.7 + noise(self.x() * 3. + 20., self.up() * 3. + time * 1.8) * 0.3;
                blend(self.colors, (flow - 0.5) * 1.8 + 0.5, false)
            }
            Effect::Mirage => {
                let (a, b) = (wave(chain * wide - self.turn(0.6)), wave(chain * wide * 1.6 + self.turn(0.4)));
                blend(self.colors, (a + b) * 0.5, false).scale(0.35 + 0.65 * (1. - (a - b).abs()))
            }
            Effect::Prism => Rgb::hsv(chain * (0.4 + (1. - size) * 0.8), 0.35 + 0.65 * wave(self.turn(0.6) + chain), 1.),
            Effect::Lantern => {
                let sway = noise(self.drift(2.4), self.index as f32 * 19.) * 0.7 + noise(self.drift(6.), self.index as f32 * 11. + 7.) * 0.3;
                second.mix(first, sway).scale(0.45 + 0.55 * sway * (0.7 + 0.3 * self.up()))
            }
            Effect::Orbit => {
                let count = self.colors.len().clamp(2, 4);
                let near = (0..count).map(|i| (self.gap((self.turn(2.) + i as f32 / count as f32).fract()), i)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                self.color(near.1).scale(0.04 + 0.96 * smooth(1. - near.0 / (0.1 + size * 0.14)))
            }
            Effect::Collide => {
                let (cycle, part) = self.cycle(1.6, 0.);
                let far = self.middle();
                if part < 0.55 {
                    let tail = far - (1. - part / 0.55);
                    let side = if local < 0.5 { first } else { second };
                    return side.scale(if tail >= 0. { fall(tail, 0.25 + size * 0.5).powi(2) } else { fall(-tail, 0.08) });
                }
                let blast = (part - 0.55) / 0.45;
                blend(self.colors, hash(cycle, 5) * 0.4 + far * 0.6, true).mix(Rgb::WHITE, (1. - blast * 4.).max(0.)).scale(fall((far - blast).max(0.), 0.2) * (1. - blast).powi(2))
            }
            Effect::Meteor => {
                let head = self.turn(1.5) * 1.6 - 0.2;
                let behind = head - chain;
                let (cycle, _) = self.cycle(24., 0.);
                let crumbs = 0.35 + 0.65 * hash(self.seed, cycle / 3);
                if behind < 0. { first.scale(fall(-behind, 0.05)) } else { Rgb::WHITE.mix(first, behind * 14.).mix(second, behind * 1.4).scale(fall(behind, 0.25 + size * 0.7).powi(2) * if behind < 0.06 { 1. } else { crumbs }) }
            }
            Effect::Bounce => {
                let (cycle, part) = self.cycle(2.2, self.index as f32 * 0.17);
                let high = 4. * part * (1. - part);
                let place = if self.spot.round { self.middle() } else { self.up() };
                self.color(cycle.max(0) as usize).scale(0.04 + 0.96 * smooth(1. - (place - high * 0.92).abs() / (0.16 + size * 0.25)))
            }
            Effect::Stack => {
                const STEPS: f32 = 8.;
                let part = self.turn(0.45);
                let (done, fly) = ((part * STEPS).floor(), (part * STEPS).fract());
                let full = 1. - done / STEPS;
                let color = blend(self.colors, local, false);
                let landed = smooth((local - full) * STEPS * 2. + 0.5);
                let head = fly * full;
                let flying = fall((local - head).abs(), 0.09);
                let fade = if part > 0.94 { (1. - part) / 0.06 } else { 1. };
                color.scale(landed.max(flying) * fade)
            }
            Effect::Wipe => {
                let (cycle, part) = self.cycle(1.1, 0.);
                let cycle = cycle.rem_euclid(840) as usize;
                self.color(cycle).mix(self.color(cycle + 1), smooth((part * 1.3 - 0.15 - chain.rem_euclid(1.)) / (0.05 + size * 0.2) + 0.5))
            }
            Effect::Radar => {
                let behind = (self.turn(1.4) - local).rem_euclid(1.);
                let blip = fall(apart(local, hash(self.cycle(1.4, -local).0, self.index as i32)), 0.07) * (1. - behind);
                first.scale(0.05 + 0.95 * fall(behind, 0.3 + size * 0.6).powi(2)).mix(second, blip)
            }
            Effect::Vortex => blend(self.colors, chain * (1. + (1. - size)) - self.turn(2.) + 0.22 * ((chain * 2. + self.turn(1.)) * TAU).sin(), true),
            Effect::Glitch => {
                let block = (local * (4. + (1. - size) * 8.)) as i32 + self.index as i32 * 40;
                let (cycle, part) = self.cycle(7., 0.);
                match hash(block, cycle) {
                    odds if odds < 0.14 => second,
                    odds if odds < 0.24 => last,
                    odds if odds < 0.32 => Rgb::BLACK,
                    odds if odds > 0.97 && part < 0.4 => Rgb::WHITE,
                    _ => first.scale(0.55),
                }
            }
            Effect::Neon => {
                let (cycle, part) = self.cycle(5., hash(self.index as i32, 4) * 9.);
                let unsteady = hash(cycle / 9, self.index as i32) < 0.4;
                let light = if unsteady && hash(cycle, 21) < 0.45 { 0.25 + 0.5 * part } else { 1. };
                blend(self.colors, chain * 0.8 + self.turn(0.2), true).scale(light)
            }
            Effect::Matrix => {
                let tail = self.drops(2.2, 0.35 + size * 0.5);
                second.scale(0.12).mix(first, tail * tail).mix(Rgb::hex(0xd8ffe4), ((tail - 0.86) * 7.).max(0.))
            }
            Effect::Warp => {
                let far = self.middle();
                let lane = hash(self.seed, 13);
                let streak = (far.sqrt() * 0.8 + lane - self.turn(3.)).rem_euclid(1.);
                blend(self.colors, lane, true).mix(Rgb::WHITE, streak.powi(12)).scale(0.04 + 0.96 * streak.powf(6. - size * 4.) * (0.35 + 0.65 * far))
            }
            Effect::Fireworks => {
                let (cycle, part) = self.cycle(1.8, hash(self.index as i32, 8));
                let far = self.gap(0.15 + 0.7 * hash(cycle, self.index as i32));
                let edge = (part * 1.6).min(1.).sqrt() * (0.3 + size * 0.4);
                let spark = 0.5 + 0.5 * hash(self.seed, self.cycle(26., 0.).0);
                blend(self.colors, hash(cycle, 17 + self.index as i32), true).mix(Rgb::WHITE, 1. - part * 7.).scale(smooth((edge - far) * 9. + 0.5) * (1. - part).powi(2) * if part > 0.35 { spark } else { 1. })
            }
            Effect::Bubbles => {
                let light = (0..4).map(|i| {
                    let (cycle, part) = self.cycle(0.6 + i as f64 * 0.17, hash(i, self.index as i32));
                    let sway = 0.5 + 0.4 * (hash(cycle, i) * 2. - 1.) + 0.06 * (part * 18.).sin();
                    let side = if self.spot.round || self.spot.y != 0.5 { (self.spot.x - sway).abs() } else { 0. };
                    fall((side * side + (self.up() - part * 1.3 + 0.15).powi(2)).sqrt(), 0.16 + size * 0.22)
                });
                second.scale(0.3).mix(first, smooth(light.fold(0., f32::max) * 1.4))
            }
            Effect::Candy => {
                let count = if self.spot.round { 2. + ((1. - size) * 2.).round() } else { 2. + (1. - size) * 8. };
                let at = (chain * count - self.turn(2.)).rem_euclid(1.);
                first.mix(second, smooth((0.25 - (at - 0.5).abs()) * 9. + 0.5))
            }
            Effect::Disco => {
                let (cycle, part) = self.cycle(4., hash(self.seed, 2));
                let pick = |cycle: i32| self.color((hash(self.seed, cycle) * 97.) as usize);
                pick(cycle).mix(pick(cycle + 1), smooth(part * 4. - 3.))
            }
            Effect::Tornado => {
                let speed = self.turn(3.) + 0.12 * (self.turn(0.5) * TAU).sin();
                let at = (chain - speed + self.up() * 0.6).rem_euclid(1.);
                blend(self.colors, self.up(), false).scale(0.06 + 0.94 * smooth(at * 1.6 - 0.6 + size * 0.5) * smooth((1. - at) * 8.))
            }
            Effect::Sonar => {
                let far = if self.spot.round { self.shift + local * 0.3 } else { chain };
                let ring = (self.turn(1.2) * 1.5 - far) / (0.15 + size * 0.5);
                first.scale(0.06).mix(first.mix(second, far), if ring < 0. { fall(-ring, 0.2) } else { fall(ring, 1.).powi(2) })
            }
            Effect::Helix => {
                let strand = ((chain * (1. + ((1. - size) * 2.).round()) - self.turn(1.5)) * TAU).sin();
                first.mix(second, smooth(strand * 2. + 0.5)).scale(0.06 + 0.94 * strand.abs().powf(1.5))
            }
            Effect::Laser => {
                let (cycle, part) = self.cycle(2.6, 0.);
                let way = if cycle % 2 == 0 { chain } else { 1. - chain };
                let behind = part * 3. - way;
                self.color(cycle.rem_euclid(840) as usize).mix(Rgb::WHITE, 1. - (behind * 5.).abs()).scale(if behind < 0. { 0. } else { fall(behind, 0.7 + size * 1.6).powi(3) })
            }
            Effect::Snake => {
                let body = 0.2 + size * 0.45;
                let head = self.turn(1.3) + 0.03 * (self.turn(9.) * TAU).sin();
                let behind = (head - chain).rem_euclid(1.);
                let scales = 0.65 + 0.35 * wave(behind * 14.);
                blend(self.colors, behind / body, false).scale(smooth((body - behind) * 14. + 0.5) * scales)
            }
            Effect::Marquee => {
                let at = (self.clock * 5. + self.number as f64).rem_euclid(3.) as f32;
                blend(self.colors, chain + self.turn(0.3), true).scale(0.04 + 0.96 * smooth(1.4 - (at - 1.5).abs() * 1.6))
            }
            Effect::Checker => {
                let (cycle, part) = self.cycle(1.8, 0.);
                let block = (local * (2. + (1. - size) * 6.).round()).min(99.) as i32 + (self.spot.y * 3.) as i32 * i32::from(!self.spot.round) + self.index as i32;
                let side = |cycle: i32| if (block + cycle) % 2 == 0 { first } else { second };
                side(cycle).mix(side(cycle + 1), smooth(part * 4. - 3.))
            }
            Effect::Kaleido => {
                let fold = ((chain * (2. + ((1. - size) * 2.).round())).rem_euclid(1.) * 2. - 1.).abs();
                blend(self.colors, fold * 0.7 + self.turn(1.2) + 0.15 * wave(self.turn(0.7) + fold), true)
            }
            Effect::Shockwave => {
                let (cycle, part) = self.cycle(1.7, 0.);
                let behind = part * 1.8 - self.middle() - self.shift * 0.5;
                let color = self.color(cycle.rem_euclid(840) as usize);
                color.scale(0.05).mix(color.mix(Rgb::WHITE, 0.6 - behind * 4.), if behind < 0. { 0. } else { (-behind * (7. - size * 5.)).exp() })
            }
            Effect::Pendulum => {
                let swing = 0.5 * (self.turn(1.4) * TAU).sin();
                let reach = 0.12 + size * 0.25;
                let (left, right) = (smooth(1. - (local - 0.5 - swing).abs() / reach), smooth(1. - (local - 0.5 + swing).abs() / reach));
                first.scale(left).add(second.scale(right))
            }
            Effect::Loading => {
                let long = 0.12 + (0.45 + size * 0.3) * wave(self.turn(1.5) - 0.25);
                let at = (local - self.turn(1.5) * 2.).rem_euclid(1.);
                blend(self.colors, self.turn(0.4), true).scale(0.04 + 0.96 * smooth((long - at) * 10. + 0.5) * smooth(at * 14.))
            }
            Effect::Traffic => {
                let lane = |from: f32, count: i32| (0..count).map(|i| (from + i as f32 / count as f32 + hash(i, count) * 0.2).rem_euclid(1.)).map(|at| fall((at - chain).rem_euclid(1.), 0.06 + size * 0.16)).fold(0., f32::max);
                first.scale(lane(self.turn(0.9), 2)).add(second.scale(lane(1. - self.turn(0.6), 1)))
            }
            Effect::Splash => {
                let (cycle, part) = self.cycle(1.5, hash(self.index as i32, 6));
                let color = |cycle: i32| self.color((cycle + self.index as i32).rem_euclid(840) as usize);
                let far = self.gap(hash(cycle, self.index as i32 + 3));
                color(cycle).mix(color(cycle + 1), smooth((part * 1.5 - far - 0.1) / (0.06 + size * 0.2) + 0.2))
            }
            Effect::Ribbon => {
                let at = chain * (0.7 + (1. - size) * 1.5) - self.turn(1.4);
                blend(self.colors, at * 0.5, true).scale(0.05 + 0.95 * wave(at * 2.).powi(2))
            }
            Effect::Edges => {
                let spot = if self.spot.round || self.spot.y != 0.5 {
                    let (x, y) = (self.spot.x - 0.5, self.spot.y - 0.5);
                    let reach = x.abs().max(y.abs()).max(0.001);
                    Spot { x: 0.5 + x / reach * 0.5, y: 0.5 + y / reach * 0.5, round: true, ..self.spot }
                } else {
                    let way = local * 3.;
                    let (x, y) = if way < 1. { (0., 1. - way) } else if way < 2. { (way - 1., 0.) } else { (1., way - 2.) };
                    Spot { x, y, round: true, ..self.spot }
                };
                sample(&self.senses.screen, spot, self.index)
            }
            Effect::Mood => solid(self.senses.mood).mix(sample(&self.senses.screen, self.spot, self.index), 0.2),
            Effect::Flow => mosaic(&self.senses.tones, chain - (self.time * 0.12).fract() as f32),
            Effect::Dance => {
                let place = if self.spot.round { 1. - (local * 2. - 1.).abs() } else { chain.rem_euclid(1.) };
                let value = self.senses.bands[(place * (BANDS - 1) as f32) as usize];
                blend(self.colors, chain + (self.time * 0.15).fract() as f32 + self.senses.bass * 0.25, true).scale(0.05 + 0.95 * value.max(self.senses.bass * 0.6))
            }
            Effect::Thump => {
                let reach = self.senses.bass * 1.15;
                let far = self.middle();
                first.mix(last, far).mix(Rgb::WHITE, (self.senses.bass - 0.85).max(0.) * 3.).scale(0.03 + 0.97 * smooth((reach - far) * 4. + 0.3 * self.senses.level))
            }
            _ => Rgb::BLACK,
        }
    }
}
