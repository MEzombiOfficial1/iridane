use crate::motion::mix;
use eframe::egui::*;
use lights::device::Kind;
use lights::plan::{Role, Target};
use lights::Rgb;
use once_cell::sync::Lazy;
use std::f32::consts::TAU;

const DARK: Color32 = Color32::from_rgb(20, 20, 23);
const DEEP: Color32 = Color32::from_rgb(9, 9, 11);
const RIM: Color32 = Color32::from_rgb(46, 46, 52);
const ROUND: usize = 16;
const STEPS: usize = 72;

fn turns(count: usize, from: f32) -> Vec<Vec2> {
    (0..count).map(|i| Vec2::angled((i as f32 / count as f32 + from) * TAU)).collect()
}

fn curve(power: f32) -> [f32; 256] {
    std::array::from_fn(|i| (i as f32 / 255.).powf(power))
}

static SPOKES: Lazy<Vec<Vec2>> = Lazy::new(|| turns(ROUND, 0.));
static WAYS: Lazy<Vec<Vec2>> = Lazy::new(|| turns(STEPS, -0.25));
static LIFT: Lazy<[f32; 256]> = Lazy::new(|| curve(0.72));
static SHOW: Lazy<[f32; 256]> = Lazy::new(|| curve(0.4));

pub fn color(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

fn vivid(c: Rgb) -> Color32 {
    let lift = |v: u8| (LIFT[v as usize] * 255.) as u8;
    mix(Color32::from_rgb(28, 28, 31), Color32::from_rgb(lift(c.0), lift(c.1), lift(c.2)), SHOW[c.0.max(c.1).max(c.2) as usize])
}

fn add(c: Rgb, strength: f32) -> Color32 {
    let part = |v: u8| (v as f32 * strength).min(255.) as u8;
    Color32::from_rgba_premultiplied(part(c.0), part(c.1), part(c.2), 0)
}

pub fn between(colors: &[Rgb], at: f32, wrap: bool) -> Rgb {
    let n = colors.len();
    if n < 2 {
        return colors.first().copied().unwrap_or(Rgb::BLACK);
    }
    let place = if wrap { at.rem_euclid(1.) * n as f32 } else { at.clamp(0., 1.) * (n - 1) as f32 };
    let low = (place as usize).min(n - 1);
    let high = if wrap { (low + 1) % n } else { (low + 1).min(n - 1) };
    colors[low].mix(colors[high], place - low as f32)
}

fn join(mesh: &mut Mesh, columns: usize, rows: usize) {
    for c in 0..columns as u32 - 1 {
        for r in 0..rows as u32 - 1 {
            let at = c * rows as u32 + r;
            let next = at + rows as u32;
            mesh.add_triangle(at, at + 1, next);
            mesh.add_triangle(at + 1, next + 1, next);
        }
    }
}

fn halo(mesh: &mut Mesh, center: Pos2, radius: f32, tint: Color32) {
    rings(mesh, center, radius, tint, 1, &[(0.35, 0.42), (0.68, 0.1), (1., 0.)]);
}

fn rings(mesh: &mut Mesh, center: Pos2, radius: f32, tint: Color32, skip: usize, rings: &[(f32, f32)]) {
    let base = mesh.vertices.len() as u32;
    let round = (ROUND / skip) as u32;
    mesh.colored_vertex(center, tint);
    for (ring, part) in rings {
        let shade = tint.gamma_multiply(*part);
        SPOKES.iter().step_by(skip).for_each(|way| mesh.colored_vertex(center + *way * radius * *ring, shade));
    }
    for i in 0..round {
        let next = (i + 1) % round;
        mesh.add_triangle(base, base + 1 + i, base + 1 + next);
        for ring in 0..rings.len() as u32 - 1 {
            let (a, b) = (base + 1 + ring * round + i, base + 1 + ring * round + next);
            mesh.add_triangle(a, a + round, b);
            mesh.add_triangle(b, a + round, b + round);
        }
    }
}

pub fn glow(p: &Painter, center: Pos2, radius: f32, tint: Color32) {
    let mut mesh = Mesh::default();
    halo(&mut mesh, center, radius, tint);
    p.add(Shape::mesh(mesh));
}

pub fn band(p: &Painter, r: Rect, radius: f32, tint: impl Fn(f32) -> Color32) {
    let feather = 0.6 / p.ctx().pixels_per_point();
    let radius = radius.min(r.height() * 0.5).min(r.width() * 0.5);
    let bend = 6;
    let mut xs: Vec<f32> = (0..=bend).map(|i| radius * (1. - (i as f32 / bend as f32 * TAU * 0.25).cos())).collect();
    let steps = (r.width() / 5.).clamp(4., 90.) as usize;
    xs.extend((1..steps).map(|i| radius + (r.width() - 2. * radius) * i as f32 / steps as f32));
    xs.extend((0..=bend).rev().map(|i| r.width() - radius * (1. - (i as f32 / bend as f32 * TAU * 0.25).cos())));
    let mut mesh = Mesh::default();
    for x in &xs {
        let edge = (radius - x).max(x - (r.width() - radius)).max(0.);
        let inset = radius - (radius * radius - edge * edge).max(0.).sqrt();
        let c = tint(x / r.width());
        let at = r.min.x + x;
        for (y, c) in [(r.min.y + inset - feather, Color32::TRANSPARENT), (r.min.y + inset + feather, c), (r.max.y - inset - feather, c), (r.max.y - inset + feather, Color32::TRANSPARENT)] {
            mesh.colored_vertex(pos2(at, y), c);
        }
    }
    join(&mut mesh, xs.len(), 4);
    p.add(Shape::mesh(mesh));
}

fn sweep(p: &Painter, center: Pos2, stops: &[(f32, f32)], colors: &[Rgb], tint: impl Fn(Rgb, f32) -> Color32) {
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let c = between(colors, i as f32 / STEPS as f32, true);
        for (radius, strength) in stops {
            mesh.colored_vertex(center + WAYS[i % STEPS] * *radius, tint(c, *strength));
        }
    }
    join(&mut mesh, STEPS + 1, stops.len());
    p.add(Shape::mesh(mesh));
}

pub fn ring(p: &Painter, center: Pos2, radius: f32, width: f32, colors: &[Rgb]) {
    let feather = 0.6 / p.ctx().pixels_per_point();
    let half = width * 0.5;
    let haze = [(radius - width * 4.5, 0.), (radius - width * 2., 0.12), (radius - half, 0.42), (radius + half, 0.42), (radius + width * 1.6, 0.1), (radius + width * 3.4, 0.)];
    sweep(p, center, &haze, colors, add);
    sweep(p, center, &[(radius - half - feather, 0.), (radius - half + feather, 1.), (radius + half - feather, 1.), (radius + half + feather, 0.)], colors, |c, strength| vivid(c).gamma_multiply(strength));
}

fn body(p: &Painter, r: Rect, radius: f32) {
    p.rect_filled(r, radius, DARK);
    p.rect_stroke(r, radius, Stroke::new(1_f32, RIM), StrokeKind::Inside);
}

fn fan(p: &Painter, r: Rect, colors: &[Rgb], spin: f32) {
    let size = r.width();
    let center = r.center();
    body(p, r, size * 0.17);
    for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let at = center + vec2(x, y) * size * 0.415;
        p.circle_filled(at, size * 0.026, DEEP);
        p.circle_stroke(at, size * 0.026, Stroke::new(0.8_f32, RIM));
    }
    let reach = size * 0.455;
    p.circle_filled(center, reach, DEEP);
    let mut mesh = Mesh::default();
    for blade in 0..7 {
        let base = mesh.vertices.len() as u32;
        for step in 0..=8 {
            let t = step as f32 / 8.;
            let radius = size * (0.12 + 0.262 * t);
            let middle = spin + blade as f32 / 7. * TAU + t * 0.75;
            let wide = 0.3 - 0.03 * t;
            for (side, shade) in [(-1., 0.55), (1., 1.)] {
                let angle = middle + side * wide;
                let near = between(colors, angle / TAU + 0.25, true);
                let lit = mix(Color32::from_rgb(30, 30, 34), color(near), 0.08 + 0.42 * t * t);
                mesh.colored_vertex(center + Vec2::angled(angle) * radius, mix(Color32::BLACK, lit, shade));
            }
        }
        for step in 0..8 {
            let at = base + step * 2;
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at + 1, at + 3, at + 2);
        }
    }
    p.add(Shape::mesh(mesh));
    ring(p, center, size * 0.418, size * 0.045, colors);
    p.circle_filled(center, size * 0.135, Color32::from_rgb(24, 24, 27));
    p.circle_stroke(center, size * 0.135, Stroke::new(1_f32, RIM));
    p.circle_filled(center - vec2(0., size * 0.03), size * 0.085, Color32::from_white_alpha(5));
}

fn cooler(p: &Painter, r: Rect, colors: &[Rgb]) {
    let size = r.width();
    let center = r.center();
    p.circle_filled(center, size * 0.49, DARK);
    p.circle_stroke(center, size * 0.49, Stroke::new(1_f32, RIM));
    sweep(p, center, &[(0., 0.05), (size * 0.2, 0.09), (size * 0.34, 0.24), (size * 0.4, 0.3)], colors, add);
    ring(p, center, size * 0.405, size * 0.05, colors);
    p.circle_filled(center, size * 0.27, Color32::from_rgba_unmultiplied(10, 10, 12, 215));
    p.circle_stroke(center, size * 0.27, Stroke::new(1_f32, Color32::from_white_alpha(26)));
}

fn strip(p: &Painter, r: Rect, colors: &[Rgb]) {
    let bar = Rect::from_center_size(r.center(), vec2(r.width(), r.height() * 0.44));
    let count = colors.len().clamp(1, 24);
    let mut haze = Mesh::default();
    for i in 0..count {
        let at = (i as f32 + 0.5) / count as f32;
        halo(&mut haze, pos2(bar.min.x + bar.width() * at, bar.center().y), r.height() * 0.95, add(between(colors, at, false), 0.2 * (24. / count as f32).min(2.2).sqrt()));
    }
    p.add(Shape::mesh(haze));
    band(p, bar.expand(2.), 8., |_| DARK);
    band(p, bar.shrink(1.5), 6., |t| vivid(between(colors, t, false)));
}

fn key_places(target: &Target, r: Rect) -> (Vec2, Vec<Pos2>) {
    let inner = r.shrink(8.);
    let across = target.spots.iter().map(|s| (s.y * 20.).round() as i32).collect::<std::collections::BTreeSet<_>>().len().max(1);
    let most = (target.spots.len() as f32 / across as f32).max(1.);
    let columns = if most > 16. { 21. } else { most.ceil() };
    let cell = vec2(inner.width() / columns, inner.height() / across as f32);
    let place = |spot: &lights::effects::Spot| inner.min + vec2(cell.x * 0.5 + spot.x * (inner.width() - cell.x), cell.y * 0.5 + if across > 1 { spot.y * (inner.height() - cell.y) } else { 0. });
    (cell, target.spots.iter().map(place).collect())
}

fn keys(p: &Painter, r: Rect, target: &Target, colors: &[Rgb]) {
    body(p, r, 10.);
    let (cell, places) = key_places(target, r);
    let size = (cell - Vec2::splat(2.5)).max(Vec2::splat(2.));
    let mut haze = Mesh::default();
    let mut caps = vec![];
    for (at, c) in places.into_iter().zip(colors) {
        rings(&mut haze, at, cell.max_elem() * 1.15, add(*c, 0.16), 2, &[(0.45, 0.32), (1., 0.)]);
        caps.push(Shape::rect_filled(Rect::from_center_size(at, size), 2.5, vivid(*c)));
    }
    p.add(Shape::mesh(haze));
    p.extend(caps);
}

fn dots(p: &Painter, colors: &[Rgb], from: Pos2, to: Pos2, size: f32) {
    let count = colors.len().min(16);
    for i in 0..count {
        let at = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
        let (place, c) = (from.lerp(to, at), between(colors, at, false));
        glow(p, place, size * 6.5, add(c, 0.42));
        p.circle_filled(place, size, vivid(c));
    }
}

fn board(p: &Painter, r: Rect, colors: &[Rgb]) {
    body(p, r, r.width() * 0.09);
    let size = r.width();
    let line = Stroke::new(1_f32, Color32::from_rgb(38, 38, 43));
    let place = |x: f32, y: f32| r.min + vec2(x, y) * size;
    for i in 0..5 {
        let y = 0.6 + i as f32 * 0.055;
        p.line_segment([place(0.1, y), place(0.42 + (i % 2) as f32 * 0.07, y)], line);
    }
    p.rect_filled(Rect::from_min_max(place(0.16, 0.16), place(0.44, 0.44)), 4., DEEP);
    p.rect_stroke(Rect::from_min_max(place(0.16, 0.16), place(0.44, 0.44)), 4., line, StrokeKind::Inside);
    for i in 0..4 {
        let x = 0.54 + i as f32 * 0.055;
        p.line_segment([place(x, 0.14), place(x, 0.5)], line);
    }
    dots(p, colors, place(0.86, 0.2), place(0.86, 0.82), size * 0.024);
}

fn mouse(p: &Painter, r: Rect, colors: &[Rgb]) {
    body(p, r, r.width() * 0.48);
    let line = Stroke::new(1_f32, RIM);
    p.line_segment([r.center_top() + vec2(0., 2.), pos2(r.center().x, r.min.y + r.height() * 0.36)], line);
    let edge = r.shrink(r.width() * 0.17);
    dots(p, colors, pos2(edge.center().x, edge.min.y + edge.height() * 0.14), pos2(edge.center().x, edge.max.y - edge.height() * 0.08), r.width() * 0.045);
}

pub fn extent(target: &Target) -> Vec2 {
    target.size.into()
}

pub fn nearest(target: &Target, r: Rect, at: Pos2) -> usize {
    let count = target.spots.len().max(1);
    let along = |t: f32| (t.clamp(0., 1.) * (count - 1) as f32).round() as usize;
    match target.role {
        Role::Fan | Role::Cooler => (((at - r.center()).angle() / TAU + 0.25).rem_euclid(1.) * count as f32).round() as usize % count,
        Role::Fixed(Kind::Keyboard) if count > 12 => {
            let places = key_places(target, r).1;
            let far = |i: &usize| places[*i].distance_sq(at);
            (0..count).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
        }
        Role::Fixed(Kind::Mouse | Kind::Board) if count > 1 => along((at.y - r.min.y - r.height() * 0.2) / (r.height() * 0.62)),
        _ => along((at.x - r.min.x) / r.width()),
    }
}

pub fn lamps(p: &Painter, lamps: &[(Pos2, Rgb)], size: f32) {
    let mut haze = Mesh::default();
    lamps.iter().for_each(|(at, c)| halo(&mut haze, *at, size * 5., add(*c, 0.3)));
    p.add(Shape::mesh(haze));
    p.extend(lamps.iter().map(|(at, c)| Shape::circle_filled(*at, size, vivid(*c))));
}

pub fn light(p: &Painter, r: Rect, target: &Target, colors: &[Rgb], spin: f32) {
    match target.role {
        Role::Fan => fan(p, r, colors, spin),
        Role::Cooler => cooler(p, r, colors),
        Role::Fixed(Kind::Keyboard) if target.spots.len() > 12 => keys(p, r, target, colors),
        Role::Fixed(Kind::Mouse) => mouse(p, r, colors),
        Role::Fixed(Kind::Board) if colors.len() > 1 => board(p, r, colors),
        _ => strip(p, r, colors),
    }
}

pub fn icon(role: Role) -> &'static str {
    match role {
        Role::Fan => "Fan",
        Role::Cooler => "Waves",
        Role::Strip => "SlidersHorizontal",
        Role::Fixed(kind) => kind_icon(kind),
    }
}

pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Board => "CircuitBoard",
        Kind::Hub => "Fan",
        Kind::Cooler => "Waves",
        Kind::Keyboard => "Keyboard",
        Kind::Mouse => "Mouse",
        Kind::Headset => "Headphones",
        Kind::Memory | Kind::Graphics => "MemoryStick",
        _ => "Lightbulb",
    }
}
