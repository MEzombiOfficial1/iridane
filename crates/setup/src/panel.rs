use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont};

pub const SIZE: f32 = 288.;
pub const CARD: f32 = 232.;
const MIDDLE: f32 = SIZE / 2.;
const TOP: f32 = 22.;
const BUTTON: [f32; 4] = [MIDDLE, TOP + 185., 48., 16.];
const CROSS: [f32; 2] = [MIDDLE + CARD / 2. - 34., TOP + 34.];
const LINE: f32 = TOP + 101.;
const REACH: f32 = 86.;
const TUBE: f32 = 6.5;
const DROP: f32 = 10.5;

#[derive(Clone, Copy, Default)]
pub struct Look {
    pub title: &'static str,
    pub note: Option<&'static str>,
    pub percent: f32,
    pub time: f32,
    pub hover: f32,
    pub button: f32,
    pub label: &'static str,
    pub close: f32,
    pub cross: f32,
}

pub struct Panel {
    font: FontRef<'static>,
    scale: f32,
    pub side: usize,
    card: Vec<[f32; 4]>,
    frame: Vec<[f32; 4]>,
    title: &'static str,
    shown: [u32; 2],
    pub pixels: Vec<u32>,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn squircle(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let (qx, qy) = (x.abs() - half + radius, y.abs() - half + radius);
    if qx > 0. && qy > 0. {
        (qx.powf(2.6) + qy.powf(2.6)).powf(1. / 2.6) - radius
    } else {
        qx.max(qy) - radius
    }
}

fn capsule(x: f32, y: f32, from: f32, to: f32, radius: f32) -> f32 {
    let x = x - x.clamp(from, to.max(from));
    (x * x + y * y).sqrt() - radius
}

fn head(percent: f32) -> f32 {
    mix(-REACH + TUBE, REACH - TUBE, percent)
}

fn glass(x: f32, y: f32, at: f32) -> f32 {
    let tube = capsule(x, y, -REACH + TUBE, REACH - TUBE, TUBE);
    let drop = capsule(x, y, at - 3., at + 3., DROP);
    let near = (0.5 + 0.5 * (tube - drop) / 7.).clamp(0., 1.);
    mix(tube, drop, near) - 7. * near * (1. - near)
}

fn inside(x: f32, y: f32, front: f32, time: f32) -> f32 {
    let wave = 0.7 * (y * 0.5 + time * 3.1).sin();
    let full = 1. - smooth(-0.8, 0.8, capsule(x - wave, y, -REACH - 40., front, TUBE + 1.5));
    let flow = (x * 0.055 - time * 2.4 + 0.5 * (y * 0.35 + time).sin()).sin();
    let sheen = 0.5 + 0.5 * flow;
    mix(0.085, 0.70 + 0.24 * sheen * sheen - 0.012 * y, full)
}

fn over(below: &mut [f32; 4], color: [f32; 3], a: f32) {
    let a = a.clamp(0., 1.);
    for i in 0..3 {
        below[i] = color[i] * a + below[i] * (1. - a);
    }
    below[3] = a + below[3] * (1. - a);
}

pub fn on_button(x: f32, y: f32) -> bool {
    let [cx, cy, wide, high] = BUTTON;
    (x - cx).abs() <= wide && (y - cy).abs() <= high
}

pub fn on_cross(x: f32, y: f32) -> bool {
    (x - CROSS[0]).hypot(y - CROSS[1]) <= 14.
}

pub fn on_card(x: f32, y: f32) -> bool {
    squircle(x - MIDDLE, y - TOP - CARD / 2., CARD / 2., 46.) <= 0.
}

impl Panel {
    pub fn new(scale: f32) -> Self {
        let side = (SIZE * scale).round() as usize;
        let mut card = vec![[0.; 4]; side * side];
        for (i, pixel) in card.iter_mut().enumerate() {
            let (x, y) = (((i % side) as f32 + 0.5) / scale - MIDDLE, ((i / side) as f32 + 0.5) / scale - TOP - CARD / 2.);
            let shadow = squircle(x, y - 6., CARD / 2., 46.);
            let border = (MIDDLE - x.abs()).min(SIZE - TOP - CARD / 2. - y);
            over(pixel, [0.; 3], 0.42 / (1. + (shadow / 5.5).exp()) * smooth(0., 9., border));
            let d = squircle(x, y, CARD / 2., 46.);
            let cover = (0.5 - d * scale).clamp(0., 1.);
            let base = mix(0.052, 0.026, smooth(-CARD / 2., CARD / 2., y));
            over(pixel, [base; 3], cover);
            let rim = (-((d + 0.7).abs() / 0.6).powi(2)).exp();
            over(pixel, [1.; 3], cover * rim * mix(0.20, 0.08, smooth(-CARD / 2., CARD / 3., y)));
        }
        let font = FontRef::try_from_slice(include_bytes!("../../app/assets/FredokaOne-Regular.ttf")).unwrap();
        Self { font, scale, side, pixels: vec![0; side * side], frame: card.clone(), card, title: "", shown: [0; 2] }
    }

    fn text(&self, into: &mut [[f32; 4]], text: &str, y: f32, size: f32, light: f32, a: f32) {
        let font = self.font.as_scaled(PxScale::from(size * self.scale));
        let digit = font.h_advance(font.glyph_id('0'));
        let step = |c: char| if c.is_ascii_digit() { digit } else { font.h_advance(font.glyph_id(c)) };
        let mut at = MIDDLE * self.scale - text.chars().map(step).sum::<f32>() / 2.;
        let base = y * self.scale + (font.ascent() + font.descent()) / 2.;
        for c in text.chars() {
            let id = font.glyph_id(c);
            let glyph: Glyph = id.with_scale_and_position(font.scale(), ab_glyph::point(at + (step(c) - font.h_advance(id)) / 2., base));
            at += step(c);
            if let Some(shape) = self.font.outline_glyph(glyph) {
                let origin = shape.px_bounds().min;
                shape.draw(|x, y, cover| {
                    let (x, y) = (origin.x as i32 + x as i32, origin.y as i32 + y as i32);
                    if (0..self.side as i32).contains(&x) && (0..self.side as i32).contains(&y) {
                        over(&mut into[y as usize * self.side + x as usize], [light; 3], cover * a);
                    }
                });
            }
        }
    }

    fn area(&self, into: &mut [[f32; 4]], [cx, cy, wide, high]: [f32; 4], mut paint: impl FnMut(&mut [f32; 4], f32, f32)) {
        let to = |at: f32| ((at * self.scale) as usize).min(self.side);
        for row in to(cy - high)..to(cy + high) {
            for column in to(cx - wide)..to(cx + wide) {
                paint(&mut into[row * self.side + column], (column as f32 + 0.5) / self.scale - cx, (row as f32 + 0.5) / self.scale - cy);
            }
        }
    }

    pub fn draw(&mut self, look: &Look) {
        let scale = self.scale;
        let mut frame = std::mem::take(&mut self.frame);
        let mut from = ((LINE - 26.) * scale) as usize * self.side;
        let shown = [look.close.to_bits(), look.cross.to_bits()];
        if self.title != look.title || self.shown != shown {
            (self.title, self.shown) = (look.title, shown);
            from = 0;
        }
        frame[from..].copy_from_slice(&self.card[from..]);
        if from == 0 {
            self.text(&mut frame, look.title, TOP + 56., 24., 0.96, 1.);
            if look.close > 0. {
                self.area(&mut frame, [CROSS[0], CROSS[1], 14., 14.], |pixel, x, y| {
                    let disc = (0.5 - (x.hypot(y) - 11.) * scale).clamp(0., 1.);
                    over(pixel, [1.; 3], disc * look.close * mix(0.05, 0.14, look.cross));
                    let (a, b) = ((x + y).abs() * 0.7071, (x - y).abs() * 0.7071);
                    let line = (a.min(b) - 0.8).max(a.max(b) - 4.6);
                    over(pixel, [1.; 3], (0.5 - line * scale).clamp(0., 1.) * look.close * mix(0.6, 1., look.cross));
                });
            }
        }
        let at = head(look.percent);
        let front = at - 2. - 24. * (1. - smooth(0., 0.05, look.percent)) + 18. * smooth(0.86, 0.95, look.percent);
        self.area(&mut frame, [MIDDLE, LINE, REACH + 20., 24.], |pixel, x, y| {
            let d = glass(x, y, at);
            if d > 20. {
                return;
            }
            let cover = (0.5 - d * scale).clamp(0., 1.);
            if cover < 1. {
                let spill = (-(d.max(0.) / 7.)).exp() * (1. - smooth(at - 6., at + 16., x)) * smooth(0., 0.03, look.percent) * (1. - smooth(12., 24., y.abs()));
                over(pixel, [1.; 3], 0.085 * spill);
            }
            if cover <= 0. {
                return;
            }
            let (nx, ny) = (glass(x + 0.05, y, at) - glass(x - 0.05, y, at), glass(x, y + 0.05, at) - glass(x, y - 0.05, at));
            let long = nx.hypot(ny).max(1e-4);
            let (nx, ny) = (nx / long, ny / long);
            let depth = -d;
            let u = 1. - (depth / 6.5).clamp(0., 1.);
            let bend = 13. * (1. - (1. - u * u).max(0.).sqrt());
            let mut color = [0.; 3];
            for (channel, spread) in color.iter_mut().zip([1.09, 1., 0.91]) {
                *channel = inside(x - nx * bend * spread, y - ny * bend * spread, front, look.time);
            }
            let up = (-ny).max(0.);
            let down = ny.max(0.);
            let shade = 1. - 0.30 * u * u * (0.35 + 0.65 * down);
            let rim = (-((depth - 0.75) / 0.7).powi(2)).exp();
            let gloss = (-((depth - 3.) / 1.3).powi(2)).exp() * up.powi(3);
            for channel in &mut color {
                *channel *= shade;
                *channel = mix(*channel, 1., (rim * (0.10 + 0.55 * up * up + 0.34 * down.powi(4)) + 0.22 * gloss).min(1.));
            }
            over(pixel, color, cover);
        });
        let note = look.note.map_or_else(|| format!("{}%", (look.percent * 100.).round()), String::from);
        self.text(&mut frame, &note, TOP + 133., 15., 0.62, 1.);
        if look.button > 0. {
            let [_, _, wide, high] = BUTTON;
            self.area(&mut frame, [BUTTON[0], BUTTON[1], wide + 3., high + 3.], |pixel, x, y| {
                let d = capsule(x, y, -wide + high, wide - high, high);
                let cover = (0.5 - d * scale).clamp(0., 1.) * look.button;
                over(pixel, [1.; 3], cover * mix(0.085, 0.15, look.hover));
                let rim = (-((d + 0.7) / 0.6).powi(2)).exp();
                over(pixel, [1.; 3], cover * rim * (0.08 + 0.22 * smooth(0., high, -y) + 0.10 * smooth(high * 0.4, high, y)));
            });
            self.text(&mut frame, look.label, BUTTON[1], 14.5, mix(0.86, 1., look.hover), look.button);
        }
        for (to, from) in self.pixels[from..].iter_mut().zip(&frame[from..]) {
            let byte = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u32;
            *to = byte(from[3]) << 24 | byte(from[0]) << 16 | byte(from[1]) << 8 | byte(from[2]);
        }
        self.frame = frame;
    }
}
