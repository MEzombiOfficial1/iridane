use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const BLACK: Self = Self(0, 0, 0);
    pub const WHITE: Self = Self(255, 255, 255);

    pub const fn hex(value: u32) -> Self {
        Self((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }

    pub fn hue(turn: f32) -> Self {
        Self::hsv(turn, 1., 1.)
    }

    pub fn hsv(turn: f32, saturation: f32, value: f32) -> Self {
        let channel = |shift: f32| {
            let k = (shift + turn.rem_euclid(1.) * 6.) % 6.;
            let level = value * (1. - saturation * k.min(4. - k).clamp(0., 1.));
            (level * 255.).round() as u8
        };
        Self(channel(5.), channel(3.), channel(1.))
    }

    pub fn to_hsv(self) -> [f32; 3] {
        let [r, g, b] = [self.0, self.1, self.2].map(|c| c as f32 / 255.);
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let range = high - low;
        let turn = if range == 0. {
            0.
        } else if high == r {
            ((g - b) / range).rem_euclid(6.)
        } else if high == g {
            (b - r) / range + 2.
        } else {
            (r - g) / range + 4.
        };
        [turn / 6., if high == 0. { 0. } else { range / high }, high]
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0., 1.);
        let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Self(blend(self.0, other.0), blend(self.1, other.1), blend(self.2, other.2))
    }

    pub fn scale(self, by: f32) -> Self {
        Self::BLACK.mix(self, by)
    }

    pub fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0), self.1.saturating_add(other.1), self.2.saturating_add(other.2))
    }

    pub fn ordered(self, order: Order) -> Self {
        let Self(r, g, b) = self;
        match order {
            Order::Rgb => self,
            Order::Rbg => Self(r, b, g),
            Order::Grb => Self(g, r, b),
            Order::Gbr => Self(g, b, r),
            Order::Brg => Self(b, r, g),
            Order::Bgr => Self(b, g, r),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Rgb,
    Rbg,
    Grb,
    Gbr,
    Brg,
    Bgr,
}

impl Order {
    pub const ALL: [(Self, &'static str); 6] = [(Self::Rgb, "RGB"), (Self::Rbg, "RBG"), (Self::Grb, "GRB"), (Self::Gbr, "GBR"), (Self::Brg, "BRG"), (Self::Bgr, "BGR")];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Board,
    Hub,
    Cooler,
    Keyboard,
    Mouse,
    Pad,
    Headset,
    Memory,
    Graphics,
    Strip,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Line,
    Ring,
    Map(Vec<[f32; 2]>),
}

impl Shape {
    pub fn grid(columns: usize, rows: usize) -> Self {
        let part = |at: usize, of: usize| if of > 1 { at as f32 / (of - 1) as f32 } else { 0.5 };
        Self::Map((0..rows).flat_map(|y| (0..columns).map(move |x| [part(x, columns), part(y, rows)])).collect())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub leds: usize,
    pub header: bool,
    pub shape: Shape,
}

impl Zone {
    pub fn fixed(name: impl Into<String>, leds: usize, shape: Shape) -> Self {
        Self { name: name.into(), leds, header: false, shape }
    }

    pub fn header(name: impl Into<String>, most: usize) -> Self {
        Self { name: name.into(), leds: most, header: true, shape: Shape::Line }
    }
}

pub type Outcome<T = ()> = Result<T, String>;

pub fn realign(colors: &mut [Rgb], shift: u8) {
    if shift == 0 || shift > 7 {
        return;
    }
    if let Some(first) = colors.first_mut() {
        let most = 255 >> shift;
        if first.1 > most {
            *first = first.scale(most as f32 / first.1 as f32);
        }
    }
    for at in 0..colors.len() {
        let next = colors.get(at + 1).map_or(0, |c| c.1);
        let Rgb(r, g, b) = colors[at];
        let pull = |now: u8, after: u8| now << shift | after >> (8 - shift);
        colors[at] = Rgb(pull(r, b), pull(g, r), pull(b, next));
    }
}

pub trait Driver: Send {
    fn zones(&self) -> Vec<Zone>;
    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome;
    fn release(&mut self) {}
    fn hold(&mut self, _: bool) {}
    fn fills(&self) -> bool {
        true
    }
    fn gap(&self) -> Duration {
        Duration::from_millis(16)
    }
}

pub struct Found {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub driver: Box<dyn Driver>,
}

#[test]
fn colors_survive_a_round_trip() {
    assert_eq!([Rgb::hue(0.), Rgb::hue(1. / 3.), Rgb::hue(2. / 3.)], [Rgb(255, 0, 0), Rgb(0, 255, 0), Rgb(0, 0, 255)]);
    for value in [0x38bdf8, 0xf43f5e, 0x808080, 0x000000, 0xffffff, 0x10b981] {
        let color = Rgb::hex(value);
        let [h, s, v] = color.to_hsv();
        let back = Rgb::hsv(h, s, v);
        assert!(back.0.abs_diff(color.0) <= 1 && back.1.abs_diff(color.1) <= 1 && back.2.abs_diff(color.2) <= 1, "{color:?} {back:?}");
    }
    assert_eq!(Rgb(1, 2, 3).ordered(Order::Grb), Rgb(2, 1, 3));
}

#[test]
fn realigned_colors_arrive_whole() {
    for shift in 1..8 {
        let wanted: Vec<Rgb> = (0..12).map(|i| if i == 0 { Rgb(9, 1, 200) } else { Rgb::hue(i as f32 / 12.) }).collect();
        let mut sent = wanted.clone();
        realign(&mut sent, shift);
        let wire: Vec<u8> = sent.iter().flat_map(|c| [c.1, c.0, c.2]).collect();
        let late: Vec<u8> = (0..wire.len()).map(|i| wire[i] >> shift | if i > 0 { wire[i - 1] << (8 - shift) } else { 0 }).collect();
        let seen: Vec<Rgb> = late.chunks(3).map(|w| Rgb(w[1], w[0], w[2])).collect();
        assert_eq!(seen, wanted);
    }
}
