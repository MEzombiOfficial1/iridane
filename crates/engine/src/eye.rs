use crate::effects::{HIGH, WIDE};

pub const TONES: usize = 4;
const CLOSE: f32 = 0.09;
const DARK: f32 = 0.004;
const CURVE: f32 = 0.73;
const PATIENCE: u32 = 40;

pub type Color = [f32; 3];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone {
    pub color: Color,
    pub share: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sight {
    pub cells: Vec<Color>,
    pub tones: [Tone; TONES],
    pub mood: Color,
}

impl Default for Sight {
    fn default() -> Self {
        Self { cells: vec![[0.; 3]; WIDE * HIGH], tones: Default::default(), mood: [0.; 3] }
    }
}

#[derive(Default)]
pub struct Eye {
    bars: [usize; 2],
    hint: [usize; 2],
    age: u32,
    centers: [Option<Color>; TONES],
    exposure: f32,
}

fn peak(color: Color) -> f32 {
    color[0].max(color[1]).max(color[2])
}

fn light([r, g, b]: Color) -> f32 {
    r * 0.2126 + g * 0.7152 + b * 0.0722
}

fn step(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn oklab([r, g, b]: Color) -> Color {
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

fn far(a: Color, b: Color) -> f32 {
    (((a[0] - b[0]) * 0.6).powi(2) + (a[1] - b[1]).powi(2) * 2. + (a[2] - b[2]).powi(2) * 2.).sqrt()
}

fn mean(colors: impl Iterator<Item = Color>) -> (Color, usize) {
    let (sum, count) = colors.fold(([0f32; 3], 0), |(sum, count), c| ([sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]], count + 1));
    (sum.map(|c| c / count.max(1) as f32), count)
}

fn glow(color: Color, saturation: f32, gain: f32, curve: f32, trust: f32) -> Color {
    let high = peak(color);
    let level = (high.powf(curve) * gain - 0.018).clamp(0., 1.);
    if level == 0. {
        return [0.; 3];
    }
    let depth = saturation * 0.85 * (0.3 + 0.7 * trust.max(step(0.015, 0.12, high)));
    color.map(|c| (c / high).powf(depth) * level)
}

impl Eye {
    fn frame(&mut self, pixels: &[Color], width: usize, height: usize) {
        let lit = |c: &Color| peak(*c) > DARK;
        let rows = |y: usize| pixels[y * width..(y + 1) * width].iter().filter(|c| lit(c)).count() * 50 > width;
        let columns = |x: usize| (0..height).filter(|y| lit(&pixels[y * width + x])).count() * 50 > height;
        let bar = |count: usize, used: &dyn Fn(usize) -> bool| {
            let limit = count / 5;
            let first = (0..limit).find(|i| used(*i)).unwrap_or(limit);
            let last = (0..limit).find(|i| used(count - 1 - i)).unwrap_or(limit);
            if first.abs_diff(last) <= 1 && first.max(last) < limit { first.min(last) } else { 0 }
        };
        let found = [bar(width, &columns), bar(height, &rows)];
        let bright = pixels.iter().filter(|c| peak(**c) > 0.03).count() * 4 > pixels.len();
        for (at, found) in found.into_iter().enumerate() {
            self.bars[at] = self.bars[at].min(found.max(if bright { 0 } else { self.bars[at] }));
        }
        if found != self.hint {
            (self.hint, self.age) = (found, 0);
        } else if bright {
            self.age += 1;
        }
        if self.age >= PATIENCE {
            self.bars = found;
        }
    }

    fn sort(&mut self, pixels: &[Color]) -> [Tone; TONES] {
        let seen: Vec<(Color, Color)> = pixels.iter().filter(|c| peak(**c) > 0.018).map(|c| (*c, oklab(*c))).collect();
        let least = pixels.len() / 100;
        if seen.len() <= least {
            self.centers = [None; TONES];
            return Default::default();
        }
        let mut groups = vec![0; seen.len()];
        for _ in 0..4 {
            for slot in 0..TONES {
                if self.centers[slot].is_some() {
                    continue;
                }
                let known: Vec<Color> = self.centers.iter().flatten().copied().collect();
                let fresh = if known.is_empty() {
                    Some(mean(seen.iter().map(|s| s.1)).0)
                } else {
                    let gap = |lab: Color| known.iter().map(|k| far(lab, *k)).fold(f32::MAX, f32::min);
                    let strays: Vec<Color> = seen.iter().map(|s| s.1).filter(|s| gap(*s) > CLOSE * 1.3).collect();
                    let crowd = |seed: Color| mean(strays.iter().copied().filter(move |s| far(*s, seed) < CLOSE));
                    let seeds = strays.iter().step_by(strays.len() / 24 + 1);
                    seeds.map(|s| crowd(*s)).max_by_key(|c| c.1).filter(|c| c.1 > least).map(|c| c.0)
                };
                self.centers[slot] = fresh;
            }
            let near = |lab: Color| (0..TONES).filter_map(|i| self.centers[i].map(|c| (i, far(lab, c)))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |n| n.0);
            groups.iter_mut().zip(&seen).for_each(|(group, s)| *group = near(s.1));
            for slot in 0..TONES {
                let (center, count) = mean(seen.iter().zip(&groups).filter(|(_, g)| **g == slot).map(|(s, _)| s.1));
                self.centers[slot] = (count > least).then_some(center);
            }
            for a in 0..TONES {
                for b in a + 1..TONES {
                    if matches!((self.centers[a], self.centers[b]), (Some(x), Some(y)) if far(x, y) < CLOSE) {
                        self.centers[b] = None;
                        groups.iter_mut().filter(|g| **g == b).for_each(|g| *g = a);
                    }
                }
            }
        }
        std::array::from_fn(|slot| {
            let (color, count) = mean(seen.iter().zip(&groups).filter(|(_, g)| **g == slot).map(|(s, _)| s.0));
            if count > least { Tone { color, share: count as f32 / pixels.len() as f32 } } else { Tone::default() }
        })
    }

    pub fn see(&mut self, pixels: &[Color], width: usize, height: usize, saturation: f32) -> Sight {
        self.frame(pixels, width, height);
        let [side, top] = self.bars;
        let (across, down) = (width - side * 2, height - top * 2);
        let span = |at: usize, count: usize, size: usize| {
            let from = at * size / count;
            from..((at + 1) * size / count).max(from + 1)
        };
        let cells: Vec<Color> = (0..WIDE * HIGH)
            .map(|i| mean(span(i / WIDE, HIGH, down).flat_map(|y| span(i % WIDE, WIDE, across).map(move |x| pixels[(y + top) * width + x + side]))).0)
            .collect();
        let inside: Vec<Color> = (0..down).flat_map(|y| pixels[(y + top) * width + side..][..across].iter().copied()).collect();
        let mut levels: Vec<f32> = cells.iter().map(|c| light(*c).max(peak(*c) * 0.5).powf(CURVE)).collect();
        levels.sort_by(f32::total_cmp);
        let wanted = (0.75 / levels[levels.len() * 9 / 10].max(0.01)).clamp(1., 1.8);
        self.exposure = if self.exposure == 0. { wanted } else { self.exposure + (wanted - self.exposure) * 0.04 };
        let gain = self.exposure;
        let tones = self.sort(&inside).map(|t| Tone { color: glow(t.color, saturation, gain, CURVE, 0.), ..t });
        let covered: f32 = tones.iter().map(|t| t.share).sum();
        let trust = if covered > 0. { 1. } else { 0. };
        let mood = glow(mean(inside.iter().copied()).0, saturation, gain.min(1.5), 0.66, trust).map(|c| c * (0.2 + 0.8 * step(0., 0.35, covered)));
        Sight { cells: cells.iter().map(|c| glow(*c, saturation, gain, CURVE, 0.)).collect(), tones, mood }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 60;
    const HEIGHT: usize = 34;

    fn srgb(value: u32) -> Color {
        [value >> 16, value >> 8 & 255, value & 255].map(|c| (c as f32 / 255.).powf(2.2))
    }

    fn picture(paint: impl Fn(usize, usize) -> u32) -> Vec<Color> {
        (0..WIDTH * HEIGHT).map(|i| srgb(paint(i % WIDTH, i / WIDTH))).collect()
    }

    fn see(pixels: &[Color]) -> Sight {
        Eye::default().see(pixels, WIDTH, HEIGHT, 1.3)
    }

    #[test]
    fn a_little_blue_stays_little() {
        let sight = see(&picture(|x, y| if x < 10 && y < 10 { 0x1060ff } else { 0 }));
        let blue = sight.cells.iter().filter(|c| c[2] > 0.05).count() as f32 / sight.cells.len() as f32;
        assert!(blue > 0.03 && blue < 0.08, "{blue}");
        let shares: f32 = sight.tones.iter().map(|t| t.share).sum();
        assert!((shares - 100. / 2040.).abs() < 0.01, "{shares}");
        assert!(sight.mood[2] > 0.02 && sight.mood[2] < 0.1, "{:?}", sight.mood);
    }

    #[test]
    fn dark_themes_are_not_blue() {
        for theme in [0x0d1117, 0x1e1e2e, 0x000000, 0x111827] {
            let sight = see(&picture(|_, _| theme));
            assert!(sight.cells.iter().chain([&sight.mood]).all(|c| peak(*c) < 0.13 && c[2] - c[0] < 0.07), "{theme:x} {:?} {:?}", sight.cells[0], sight.mood);
        }
    }

    #[test]
    fn colors_keep_their_hue_and_share() {
        let sight = see(&picture(|x, _| [0xff2010, 0xff2010, 0x10c040, 0xffffff][x * 4 / WIDTH]));
        let find = |test: fn(&Color) -> bool| sight.tones.iter().filter(|t| t.share > 0. && test(&t.color)).map(|t| t.share).sum::<f32>();
        assert!((find(|c| c[0] > 0.8 && c[1] < 0.2) - 0.5).abs() < 0.03, "{:?}", sight.tones);
        assert!((find(|c| c[1] > 0.5 && c[0] < 0.2) - 0.25).abs() < 0.03, "{:?}", sight.tones);
        assert!((find(|c| c[0] > 0.9 && c[2] > 0.9) - 0.25).abs() < 0.03, "{:?}", sight.tones);
    }

    #[test]
    fn mixed_pictures_split_into_their_colors() {
        let speck = |x: usize, y: usize| (x * 7 + y * 13) % 97 == 0;
        let scene = picture(|x, y| if speck(x, y) { 0x00ff00 } else if y > 24 { 0 } else if x < 36 { 0xd06a10 } else if x < 50 { 0xf0f0f0 } else { 0x30a0e0 });
        let mut eye = Eye::default();
        let sight = (0..5).map(|_| eye.see(&scene, WIDTH, HEIGHT, 1.3)).last().unwrap();
        assert!(sight.tones.iter().filter(|t| t.share > 0.08).count() == 3, "{:?}", sight.tones);
    }

    #[test]
    fn movie_bars_are_skipped_and_come_back() {
        let movie = picture(|_, y| if (4..30).contains(&y) { 0xff8020 } else { 0 });
        let mut eye = Eye::default();
        let first = eye.see(&movie, WIDTH, HEIGHT, 1.);
        assert_eq!(first.cells[0], [0.; 3]);
        let later = (0..60).map(|_| eye.see(&movie, WIDTH, HEIGHT, 1.)).last().unwrap();
        assert!(later.cells.iter().all(|c| c[0] > 0.7));
        let full = eye.see(&picture(|_, y| if y < 4 { 0x2040ff } else { 0xff8020 }), WIDTH, HEIGHT, 1.);
        assert!(full.cells[0][2] > full.cells[0][0]);
    }

    #[test]
    fn tones_stay_in_place() {
        let mut eye = Eye::default();
        let scene = |shift: usize| picture(move |x, _| [0xff2010, 0x10c040, 0x2050ff][((x + shift) / 20) % 3]);
        let first = eye.see(&scene(0), WIDTH, HEIGHT, 1.3);
        for shift in 1..40 {
            let next = eye.see(&scene(shift), WIDTH, HEIGHT, 1.3);
            for (a, b) in first.tones.iter().zip(&next.tones) {
                assert!((0..3).all(|c| (a.color[c] - b.color[c]).abs() < 0.1), "{shift} {a:?} {b:?}");
            }
        }
    }
}
