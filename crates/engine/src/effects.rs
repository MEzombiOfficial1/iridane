use crate::config::Look;
use crate::device::{Rgb, Shape};
use crate::eye::{Tone, TONES};
use crate::games::Match;
use crate::picture;
use crate::shows::View;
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
    Ocean,
    Lava,
    Police,
    Candle,
    Confetti,
    Pinwheel,
    Daylight,
    Picture,
    Paint,
    Memory,
    Graphics,
    Heat,
    Sunset,
    Nebula,
    Galaxy,
    Fireflies,
    Snowfall,
    Moonlight,
    Silk,
    Bloom,
    Pastel,
    Zen,
    Tide,
    Embers,
    Forest,
    Sakura,
    Opal,
    Drift,
    Duet,
    Frost,
    Starlight,
    Clouds,
    Velvet,
    Halo,
    Honey,
    Mirage,
    Prism,
    Lantern,
    Orbit,
    Collide,
    Meteor,
    Bounce,
    Stack,
    Wipe,
    Radar,
    Vortex,
    Glitch,
    Neon,
    Matrix,
    Warp,
    Fireworks,
    Bubbles,
    Candy,
    Disco,
    Tornado,
    Sonar,
    Helix,
    Laser,
    Snake,
    Marquee,
    Checker,
    Kaleido,
    Shockwave,
    Pendulum,
    Loading,
    Traffic,
    Splash,
    Ribbon,
    Edges,
    Mood,
    Flow,
    Dance,
    Thump,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Calm,
    Motion,
    Live,
}

impl Effect {
    pub const ALL: [(Self, &'static str, Family); 97] = [
        (Self::Static, "Static", Family::Calm),
        (Self::Gradient, "Gradient", Family::Calm),
        (Self::Breathe, "Breathe", Family::Calm),
        (Self::Cycle, "Cycle", Family::Calm),
        (Self::Aurora, "Aurora", Family::Calm),
        (Self::Plasma, "Plasma", Family::Calm),
        (Self::Twinkle, "Twinkle", Family::Calm),
        (Self::Ocean, "Ocean", Family::Calm),
        (Self::Lava, "Lava", Family::Calm),
        (Self::Candle, "Candle", Family::Calm),
        (Self::Sunset, "Sunset", Family::Calm),
        (Self::Nebula, "Nebula", Family::Calm),
        (Self::Galaxy, "Galaxy", Family::Calm),
        (Self::Fireflies, "Fireflies", Family::Calm),
        (Self::Snowfall, "Snowfall", Family::Calm),
        (Self::Moonlight, "Moonlight", Family::Calm),
        (Self::Silk, "Silk", Family::Calm),
        (Self::Bloom, "Bloom", Family::Calm),
        (Self::Pastel, "Pastel", Family::Calm),
        (Self::Zen, "Zen", Family::Calm),
        (Self::Tide, "Tide", Family::Calm),
        (Self::Embers, "Embers", Family::Calm),
        (Self::Forest, "Forest", Family::Calm),
        (Self::Sakura, "Sakura", Family::Calm),
        (Self::Opal, "Opal", Family::Calm),
        (Self::Drift, "Drift", Family::Calm),
        (Self::Duet, "Duet", Family::Calm),
        (Self::Frost, "Frost", Family::Calm),
        (Self::Starlight, "Starlight", Family::Calm),
        (Self::Clouds, "Clouds", Family::Calm),
        (Self::Velvet, "Velvet", Family::Calm),
        (Self::Halo, "Halo", Family::Calm),
        (Self::Honey, "Honey", Family::Calm),
        (Self::Mirage, "Mirage", Family::Calm),
        (Self::Prism, "Prism", Family::Calm),
        (Self::Lantern, "Lantern", Family::Calm),
        (Self::Daylight, "Daylight", Family::Calm),
        (Self::Paint, "Paint", Family::Calm),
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
        (Self::Pinwheel, "Pinwheel", Family::Motion),
        (Self::Confetti, "Confetti", Family::Motion),
        (Self::Police, "Police", Family::Motion),
        (Self::Orbit, "Orbit", Family::Motion),
        (Self::Collide, "Collide", Family::Motion),
        (Self::Meteor, "Meteor", Family::Motion),
        (Self::Bounce, "Bounce", Family::Motion),
        (Self::Stack, "Stack", Family::Motion),
        (Self::Wipe, "Wipe", Family::Motion),
        (Self::Radar, "Radar", Family::Motion),
        (Self::Vortex, "Vortex", Family::Motion),
        (Self::Glitch, "Glitch", Family::Motion),
        (Self::Neon, "Neon", Family::Motion),
        (Self::Matrix, "Matrix", Family::Motion),
        (Self::Warp, "Warp", Family::Motion),
        (Self::Fireworks, "Fireworks", Family::Motion),
        (Self::Bubbles, "Bubbles", Family::Motion),
        (Self::Candy, "Candy", Family::Motion),
        (Self::Disco, "Disco", Family::Motion),
        (Self::Tornado, "Tornado", Family::Motion),
        (Self::Sonar, "Sonar", Family::Motion),
        (Self::Helix, "Helix", Family::Motion),
        (Self::Laser, "Laser", Family::Motion),
        (Self::Snake, "Snake", Family::Motion),
        (Self::Marquee, "Marquee", Family::Motion),
        (Self::Checker, "Checker", Family::Motion),
        (Self::Kaleido, "Kaleidoscope", Family::Motion),
        (Self::Shockwave, "Shockwave", Family::Motion),
        (Self::Pendulum, "Pendulum", Family::Motion),
        (Self::Loading, "Loading", Family::Motion),
        (Self::Traffic, "Traffic", Family::Motion),
        (Self::Splash, "Splash", Family::Motion),
        (Self::Ribbon, "Ribbon", Family::Motion),
        (Self::Picture, "Picture", Family::Motion),
        (Self::Screen, "Screen", Family::Live),
        (Self::Edges, "Screen edges", Family::Live),
        (Self::Mood, "Screen mood", Family::Live),
        (Self::Flow, "Screen flow", Family::Live),
        (Self::Spectrum, "Spectrum", Family::Live),
        (Self::Beat, "Beat", Family::Live),
        (Self::Meter, "Meter", Family::Live),
        (Self::Dance, "Dance", Family::Live),
        (Self::Thump, "Thump", Family::Live),
        (Self::Load, "CPU load", Family::Live),
        (Self::Memory, "Memory", Family::Live),
        (Self::Graphics, "GPU load", Family::Live),
        (Self::Heat, "GPU heat", Family::Live),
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
            Self::Ocean => &[0x001a4d, 0x0077b6, 0x48f0e0],
            Self::Lava => &[0x3a0000, 0xff2200, 0xffa500],
            Self::Police => &[0xff0018, 0x0030ff],
            Self::Candle => &[0xff7a1a],
            Self::Load | Self::Memory | Self::Graphics | Self::Heat => &[0x22d3ee, 0x34d399, 0xfbbf24, 0xff2d2d],
            Self::Spectrum | Self::Meter => &[0x22d3ee, 0x6366f1, 0xf43f5e],
            Self::Beat | Self::Comet | Self::Spin => &[0x22d3ee, 0xe879f9],
            Self::Sunset => &[0x2b0a5c, 0xff2e63, 0xff8a2b, 0xffd166],
            Self::Nebula => &[0x1b0b5e, 0x8a2be2, 0xff3d9a, 0x22b8ff],
            Self::Galaxy => &[0x3a1cff, 0xa020f0, 0xff4fd8],
            Self::Fireflies => &[0xffd23f, 0x0c3b1e],
            Self::Snowfall => &[0xffffff, 0x1d5fa8],
            Self::Moonlight => &[0xdbe8ff, 0x14245c],
            Self::Silk => &[0xff5fa2, 0x9b5cff, 0x4cc9f0],
            Self::Bloom => &[0xff4d8d, 0xffb3c6, 0xa45cff],
            Self::Zen => &[0x2dd4bf, 0x60a5fa, 0xa78bfa],
            Self::Tide => &[0x0051a8, 0x00a6d6, 0x7ff5e8],
            Self::Embers => &[0x5c0a00, 0xff3300, 0xffb000],
            Self::Forest => &[0x04360f, 0x1f9d3a, 0xb7f04a],
            Self::Sakura => &[0xffb7d5, 0xff6fa8, 0xffe3ee],
            Self::Drift => &[0x22d3ee, 0x818cf8, 0xf472b6, 0xfb923c],
            Self::Duet => &[0xff3d81, 0x2d7dff],
            Self::Frost => &[0x0b4fd6, 0x48cfff, 0xd6f6ff],
            Self::Starlight => &[0xfff1d0, 0x0a1a5c],
            Self::Clouds => &[0x1e78ff, 0xeaf4ff],
            Self::Velvet => &[0xb0003a],
            Self::Halo => &[0x5b21ff, 0xffd9a0],
            Self::Honey => &[0xb34700, 0xff9d00, 0xffd84d],
            Self::Mirage => &[0xff7b54, 0xffd56f, 0x2ec4b6],
            Self::Lantern => &[0xff8c1a, 0xff3b0a],
            Self::Orbit => &[0x22d3ee, 0xf43f5e, 0xa3e635],
            Self::Collide => &[0xff2d55, 0x2d8cff],
            Self::Meteor => &[0xff8a1f, 0x7a1cff],
            Self::Bounce => &[0x34d399, 0xfbbf24, 0xf472b6],
            Self::Stack => &[0x06b6d4, 0x8b5cf6, 0xf43f5e],
            Self::Wipe => &[0xff2d55, 0xffb020, 0x22d3ee, 0x7c4dff],
            Self::Radar => &[0x00ff66, 0xffef5c],
            Self::Vortex => &[0x6d28d9, 0x22d3ee, 0xf0abfc],
            Self::Glitch => &[0x00f0ff, 0xff00aa, 0xf8ff3a],
            Self::Neon => &[0xff2bd6, 0x00e5ff],
            Self::Matrix => &[0x00ff41, 0x006b1c],
            Self::Warp => &[0x60a5fa, 0xc4b5fd, 0xffffff],
            Self::Fireworks => &[0xff3b3b, 0xffd23f, 0x3bff9d, 0x4d9bff, 0xff5cf0],
            Self::Bubbles => &[0x7df9ff, 0x0052cc],
            Self::Candy => &[0xff1f3d, 0xfff5f5],
            Self::Disco => &[0xff0055, 0xffcc00, 0x00e676, 0x00b0ff, 0xd500f9],
            Self::Tornado => &[0x64748b, 0x38bdf8, 0xe0f2fe],
            Self::Sonar => &[0x14f1c6, 0x0a7bff],
            Self::Helix => &[0x00d4ff, 0xff3d9a],
            Self::Laser => &[0xff1744, 0x00e676, 0x2979ff],
            Self::Snake => &[0xa3e635, 0x16a34a, 0x064e3b],
            Self::Marquee => &[0xffc857, 0xff5d5d],
            Self::Checker => &[0x8b5cf6, 0xfb923c],
            Self::Kaleido => &[0xf43f5e, 0xfacc15, 0x22d3ee, 0xa855f7],
            Self::Shockwave => &[0x38bdf8, 0xf472b6, 0xfacc15],
            Self::Pendulum => &[0xfacc15, 0x3b82f6],
            Self::Loading => &[0x38bdf8, 0xa78bfa, 0xf472b6],
            Self::Traffic => &[0xff2020, 0xfff2d6],
            Self::Splash => &[0xff4d6d, 0xffbe0b, 0x06d6a0, 0x3a86ff, 0x8338ec],
            Self::Ribbon => &[0xec4899, 0x8b5cf6, 0x06b6d4],
            Self::Dance => &[0xf43f5e, 0x8b5cf6, 0x22d3ee, 0xfacc15],
            Self::Thump => &[0xff2d55, 0x7c3aed],
            _ => &[0x38bdf8, 0x8b5cf6, 0xf43f5e],
        };
        colors.iter().map(|c| Rgb::hex(*c)).collect()
    }

    pub fn colored(self) -> bool {
        !matches!(self, Self::Cycle | Self::Rainbow | Self::Screen | Self::Off | Self::Daylight | Self::Picture | Self::Pastel | Self::Opal | Self::Prism | Self::Edges | Self::Mood | Self::Flow)
    }

    pub fn moving(self) -> bool {
        !matches!(self, Self::Static | Self::Gradient | Self::Off | Self::Paint | Self::Daylight | Self::Load | Self::Memory | Self::Graphics | Self::Heat)
    }

    pub fn timed(self) -> bool {
        self.moving() && self.family() != Family::Live
    }

    pub fn sized(self) -> bool {
        matches!(self, Self::Gradient | Self::Rainbow | Self::Wave | Self::Spin | Self::Comet | Self::Chase | Self::Scanner | Self::Ripple | Self::Twinkle | Self::Rain | Self::Fire | Self::Aurora | Self::Plasma | Self::Ocean | Self::Lava | Self::Confetti | Self::Pinwheel) || self.fresh() && !matches!(self, Self::Zen | Self::Drift | Self::Lantern | Self::Disco | Self::Marquee | Self::Neon)
    }

    pub fn themed(self) -> bool {
        self as u32 >= Self::Sunset as u32
    }

    fn fresh(self) -> bool {
        self.family() != Family::Live && self.themed()
    }

    pub fn sees(self) -> bool {
        matches!(self, Self::Screen | Self::Edges | Self::Mood | Self::Flow)
    }

    pub fn hears(self) -> bool {
        matches!(self, Self::Spectrum | Self::Beat | Self::Meter | Self::Dance | Self::Thump)
    }

    pub fn aimed(self) -> bool {
        matches!(self, Self::Gradient | Self::Rainbow | Self::Wave | Self::Spin | Self::Comet | Self::Chase | Self::Scanner | Self::Aurora | Self::Ocean | Self::Fire | Self::Spectrum | Self::Meter | Self::Galaxy | Self::Moonlight | Self::Silk | Self::Pastel | Self::Duet | Self::Mirage | Self::Prism | Self::Meteor | Self::Wipe | Self::Vortex | Self::Candy | Self::Tornado | Self::Helix | Self::Laser | Self::Snake | Self::Kaleido | Self::Traffic | Self::Ribbon | Self::Sonar | Self::Flow | Self::Dance)
    }
}

#[derive(Clone, Debug)]
pub struct Senses {
    pub screen: Vec<[f32; 3]>,
    pub tones: [Tone; TONES],
    pub mood: [f32; 3],
    pub bands: [f32; BANDS],
    pub level: f32,
    pub bass: f32,
    pub load: f32,
    pub memory: f32,
    pub graphics: f32,
    pub heat: f32,
    pub hour: f32,
    pub game: Option<Match>,
}

impl Default for Senses {
    fn default() -> Self {
        Self { screen: vec![[0.; 3]; WIDE * HIGH], tones: Default::default(), mood: [0.; 3], bands: [0.; BANDS], level: 0., bass: 0., load: 0., memory: 0., graphics: 0., heat: 0., hour: 12., game: None }
    }
}

impl Senses {
    pub fn example(time: f64) -> Self {
        let turn = (time * 0.05).fract() as f32;
        let beat = (-(time * 1.8).fract() as f32 * 4.).exp();
        let tones = [0.58, 0.78, 0.93, 0.08].map(|hue| Rgb::hsv(hue + turn, 0.85, 1.)).map(|c| Tone { color: [c.0, c.1, c.2].map(|v| v as f32 / 255.), share: 0.25 });
        let screen = (0..WIDE * HIGH).map(|i| Rgb::hsv(0.5 + (i % WIDE) as f32 / WIDE as f32 * 0.55 + turn, 0.8, 0.55 + 0.45 * noise((i % WIDE) as f32 * 0.3 + turn * 40., (i / WIDE) as f32 * 0.3))).map(|c| [c.0, c.1, c.2].map(|v| v as f32 / 255.)).collect();
        let bands = std::array::from_fn(|i| (noise(i as f32 * 0.7, (time * 3. % 4096.) as f32) * 0.8 + beat * 0.4 * (1. - i as f32 / BANDS as f32)).min(1.));
        Self { screen, mood: tones[0].color, tones, bands, level: 0.35 + 0.5 * beat, bass: beat, load: 0.45, memory: 0.6, graphics: 0.7, heat: 62., ..Default::default() }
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

pub fn blend(colors: &[Rgb], at: f32, wrap: bool) -> Rgb {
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

pub fn solid(color: [f32; 3]) -> Rgb {
    let [r, g, b] = color.map(|c| (c * 255.).clamp(0., 255.) as u8);
    Rgb(r, g, b)
}

pub fn mosaic(tones: &[Tone; TONES], at: f32) -> Rgb {
    let seen: f32 = tones.iter().map(|t| t.share).sum();
    let parts = tones.iter().map(|t| (t.color, t.share.max(0.).powf(0.75))).chain([([0.; 3], (1. - seen).max(0.).powf(0.75))]);
    let parts: Vec<_> = parts.collect();
    let whole = parts.iter().map(|p| p.1).sum::<f32>().max(0.001);
    const TAPS: usize = 7;
    let mut sum = [0.; 3];
    for tap in 0..TAPS {
        let mut left = (at + (tap as f32 / (TAPS - 1) as f32 - 0.5) * 0.1).rem_euclid(1.) * whole;
        let color = parts.iter().find(|p| {
            left -= p.1;
            left <= 0.
        });
        (0..3).for_each(|c| sum[c] += color.map_or(0., |p| p.0[c]) / TAPS as f32);
    }
    solid(sum)
}

pub fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - x.floor()), ease(y - y.floor()));
    let row = |dy: i32| hash(ix, iy + dy) + (hash(ix + 1, iy + dy) - hash(ix, iy + dy)) * fx;
    row(0) + (row(1) - row(0)) * fy
}

pub fn fall(distance: f32, reach: f32) -> f32 {
    (1. - distance / reach.max(0.001)).clamp(0., 1.)
}

pub struct Stage<'a> {
    pub time: f64,
    pub senses: &'a Senses,
    pub index: usize,
    pub total: usize,
    pub leds: usize,
}

fn daylight(hour: f32) -> Rgb {
    const DAY: [(f32, u32); 9] = [(0., 0x2a0e02), (5., 0x401503), (6.5, 0xff7a2e), (8.5, 0xffc48a), (12., 0xfff4ea), (16., 0xffe2c0), (19., 0xff8a3c), (21.5, 0x8a3408), (24., 0x2a0e02)];
    let next = DAY.iter().position(|d| d.0 > hour).unwrap_or(DAY.len() - 1).max(1);
    let (from, to) = (DAY[next - 1], DAY[next]);
    Rgb::hex(from.1).mix(Rgb::hex(to.1), (hour - from.0) / (to.0 - from.0))
}

pub fn sample(cells: &[[f32; 3]], spot: Spot, index: usize) -> Rgb {
    let (x, y) = if spot.round || (spot.y - 0.5).abs() > 0.001 { (spot.x, spot.y) } else { (spot.along, if index % 2 == 0 { 0.8 } else { 0.2 }) };
    let (column, row) = ((x * (WIDE - 1) as f32).round() as usize, (y * (HIGH - 1) as f32).round() as usize);
    let mut sum = [0.; 3];
    let mut weight = 0.;
    for dy in 0..5 {
        for dx in 0..5 {
            let (at, down) = (column + dx, row + dy);
            if at >= 2 && down >= 2 && at - 2 < WIDE && down - 2 < HIGH {
                let cell = cells[(down - 2) * WIDE + at - 2];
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
        Effect::Screen if spot.round => {
            let mut sum = [0.; 3];
            for (reach, weight) in [(1., 0.5), (0.6, 0.3), (0.2, 0.2)] {
                let Rgb(r, g, b) = sample(&senses.screen, Spot { x: 0.5 + (spot.x - 0.5) * reach, y: 0.5 + (spot.y - 0.5) * reach, ..spot }, stage.index);
                [r, g, b].iter().zip(&mut sum).for_each(|(c, total)| *total += *c as f32 / 255. * weight);
            }
            solid(sum)
        }
        Effect::Screen => sample(&senses.screen, spot, stage.index),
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
        Effect::Memory => blend(colors, senses.memory, false),
        Effect::Graphics => blend(colors, senses.graphics, false),
        Effect::Heat => blend(colors, (senses.heat - 35.) / 50., false),
        Effect::Daylight => daylight(senses.hour),
        Effect::Paint => look.pixels.get(number).copied().unwrap_or(first),
        Effect::Picture => Rgb::BLACK,
        Effect::Ocean => {
            let time = (clock * 1.5 % 4096.) as f32;
            let wide = 1.5 + (1. - size) * 4.;
            let swell = noise(chain * wide + time, spot.y * 1.5 - time * 0.4) * 0.6 + noise(chain * wide * 2.3 - time * 0.8, time * 0.6 + 90.) * 0.4;
            blend(colors, (swell - 0.5) * 1.7 + 0.5, false)
        }
        Effect::Lava => {
            let time = (clock * 0.8 % 4096.) as f32;
            let wide = 1.2 + (1. - size) * 3.5;
            let blob = noise(spot.x * wide + shift * 7., spot.y * wide - time) * 0.7 + noise(spot.x * wide * 1.7 + 30., spot.y * wide * 1.7 - time * 1.6) * 0.3;
            let heat = ((blob - 0.32) * 2.4).clamp(0., 1.);
            blend(colors, heat * heat * (3. - 2. * heat), false)
        }
        Effect::Police => {
            let beat = (clock * 1.6).fract() as f32;
            let side = if spot.round { spot.x > 0.5 } else { chain > 0.5 };
            let part = if side { beat } else { (beat + 0.5).fract() };
            let blink = part < 0.5 && (part * 6.).fract() < 0.55;
            if side { second } else { first }.scale(if blink { 1. } else { 0.03 })
        }
        Effect::Candle => {
            let time = (clock * 9. % 4096.) as f32;
            let flicker = noise(time, stage.index as f32 * 17.) * 0.6 + noise(time * 2.7, stage.index as f32 * 17. + 5.) * 0.4;
            first.scale(0.45 + 0.55 * flicker * (0.85 + 0.15 * noise(time, spot.along * 3. + 60.)))
        }
        Effect::Confetti => {
            let phase = clock * 5. + hash(seed, 5) as f64 * 30.;
            let cycle = phase.floor() as i32;
            let light = if hash(seed, cycle) < 0.12 + size * 0.45 { (1. - phase.fract() as f32).powi(2) } else { 0. };
            blend(colors, hash(cycle, seed + 9), true).scale(light)
        }
        Effect::Pinwheel => {
            let angle = (spot.y - 0.5).atan2(spot.x - 0.5) / TAU;
            let arms = 1. + ((1. - size) * 4.).round();
            blend(colors, angle * arms - turn * 3. + shift, true)
        }
        other => View { colors, senses, spot, clock, time: stage.time, chain, local, shift, size, index: stage.index, number, seed }.draw(other),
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
    let frame = (look.effect == Effect::Picture).then(|| picture::frame(&look.file, stage.time * (0.2 + look.speed as f64 * 2.))).flatten();
    for (number, (spot, color)) in spots.iter().zip(out).enumerate() {
        *color = match &stage.senses.game {
            Some(state) => game(state, *spot, stage.time),
            None => match &frame {
                Some(frame) => sample(frame, *spot, stage.index),
                None => paint_one(look, stage, *spot, number),
            },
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
        let senses = Senses { bands: [0.7; BANDS], level: 0.8, bass: 0.9, load: 0.5, screen: vec![[0.5, 0.2, 0.9]; WIDE * HIGH], tones: [Tone { color: [0.5, 0.2, 0.9], share: 0.25 }; TONES], mood: [0.5, 0.2, 0.9], ..Default::default() };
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
                    assert_eq!(brightest > 60, !matches!(effect, Effect::Off | Effect::Picture), "{name} {brightest}");
                }
            }
        }
    }

    #[test]
    fn moving_effects_have_no_jumps() {
        let senses = Senses::default();
        let mut rough = vec![];
        for effect in [Effect::Rainbow, Effect::Wave, Effect::Breathe, Effect::Cycle, Effect::Aurora, Effect::Plasma, Effect::Fire, Effect::Scanner, Effect::Ocean, Effect::Lava, Effect::Pinwheel, Effect::Candle].into_iter().chain(Effect::ALL.iter().map(|e| e.0).filter(|e| e.fresh() && e.family() == Family::Calm)) {
            let look = Look { effect, colors: effect.palette(), ..Default::default() };
            let spots = spots(&Shape::Ring, 16);
            let mut last: Option<Vec<Rgb>> = None;
            let mut worst = 0;
            for step in 0..2400 {
                let mut out = vec![Rgb::BLACK; 16];
                paint(&look, &Stage { time: 5000. + step as f64 / 120., senses: &senses, index: 0, total: 1, leds: 16 }, &spots, &mut out);
                if let Some(last) = &last {
                    let jump = out.iter().zip(last).map(|(a, b)| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)).max(a.2.abs_diff(b.2))).max().unwrap();
                    worst = worst.max(jump);
                }
                last = Some(out);
            }
            if worst >= 48 {
                rough.push((effect, worst));
            }
        }
        assert!(rough.is_empty(), "{rough:?}");
    }
}
