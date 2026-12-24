mod material;
mod paint;
mod spring;
mod thumb;
mod widgets;

pub use material::{Corner, Material};
pub use paint::{menus, paint, Glass, Op};
pub use spring::{Spring, Tuning, POINTS};
pub use widgets::{button, segmented, slider, switch, Kind};

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub rgb: [f32; 3],
    pub a: f32,
}

impl Color {
    pub fn gray(level: f32, a: f32) -> Self {
        Self { rgb: [level; 3], a }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self { rgb: std::array::from_fn(|i| lerp(self.rgb[i], other.rgb[i], t)), a: lerp(self.a, other.a, t) }
    }

    pub fn fade(self, by: f32) -> Self {
        Self { a: self.a * by, ..self }
    }
}

impl From<eframe::egui::Color32> for Color {
    fn from(c: eframe::egui::Color32) -> Self {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        Self { rgb: [r, g, b].map(|x| x as f32 / 255.), a: a as f32 / 255. }
    }
}
