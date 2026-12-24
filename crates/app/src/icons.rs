use crate::icon_data::ICONS;
use eframe::egui::*;
use once_cell::sync::Lazy;
use std::collections::HashMap;

type Lines = Vec<Vec<Pos2>>;

static SHAPES: Lazy<HashMap<&str, Lines>> = Lazy::new(|| ICONS.iter().map(|(name, path)| (*name, parse(path))).collect());

fn arc(out: &mut Vec<Pos2>, from: Pos2, mut rx: f32, mut ry: f32, turn: f32, large: bool, sweep: bool, to: Pos2) {
    if rx == 0. || ry == 0. || from == to {
        out.push(to);
        return;
    }
    let (sin, cos) = turn.to_radians().sin_cos();
    let half = (from - to) * 0.5;
    let x = cos * half.x + sin * half.y;
    let y = -sin * half.x + cos * half.y;
    let fit = (x / rx).powi(2) + (y / ry).powi(2);
    if fit > 1. {
        rx *= fit.sqrt();
        ry *= fit.sqrt();
    }
    let below = (rx * y).powi(2) + (ry * x).powi(2);
    let mut scale = (((rx * ry).powi(2) - below).max(0.) / below).sqrt();
    if large == sweep {
        scale = -scale;
    }
    let (cx, cy) = (scale * rx * y / ry, -scale * ry * x / rx);
    let center = pos2(cos * cx - sin * cy + (from.x + to.x) * 0.5, sin * cx + cos * cy + (from.y + to.y) * 0.5);
    let start = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut delta = ((-y - cy) / ry).atan2((-x - cx) / rx) - start;
    let full = std::f32::consts::TAU;
    if sweep && delta < 0. {
        delta += full;
    } else if !sweep && delta > 0. {
        delta -= full;
    }
    let steps = ((delta.abs() * rx.max(ry)).sqrt() * 4.).ceil().clamp(4., 40.) as usize;
    for i in 1..=steps {
        let (s, c) = (start + delta * i as f32 / steps as f32).sin_cos();
        out.push(center + vec2(cos * rx * c - sin * ry * s, sin * rx * c + cos * ry * s));
    }
}

fn parse(path: &str) -> Lines {
    let mut tokens = path.split_whitespace().peekable();
    let mut lines: Lines = vec![];
    let mut at = Pos2::ZERO;
    let mut control = Pos2::ZERO;
    let mut command = 'M';
    while let Some(token) = tokens.peek() {
        if token.starts_with(|c: char| c.is_ascii_alphabetic()) {
            command = tokens.next().unwrap().chars().next().unwrap();
            if command.eq_ignore_ascii_case(&'z') {
                if let Some(line) = lines.last_mut() {
                    let first = line[0];
                    line.push(first);
                    at = first;
                }
                continue;
            }
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative { at.to_vec2() } else { Vec2::ZERO };
        let mut number = || tokens.next().and_then(|t| t.parse::<f32>().ok()).unwrap_or(0.);
        match command.to_ascii_uppercase() {
            'M' => {
                at = pos2(number(), number()) + base;
                lines.push(vec![at]);
                command = if relative { 'l' } else { 'L' };
                control = at;
                continue;
            }
            'L' => at = pos2(number(), number()) + base,
            'H' => at.x = number() + base.x,
            'V' => at.y = number() + base.y,
            'A' => {
                let (rx, ry, turn, large, sweep) = (number(), number(), number(), number() != 0., number() != 0.);
                let to = pos2(number(), number()) + base;
                arc(lines.last_mut().unwrap(), at, rx, ry, turn, large, sweep, to);
                at = to;
                control = at;
                continue;
            }
            kind @ ('C' | 'S' | 'Q') => {
                let from = at;
                let a = if kind == 'S' { from + (from - control) } else { pos2(number(), number()) + base };
                let b = if kind == 'Q' { a } else { pos2(number(), number()) + base };
                let to = pos2(number(), number()) + base;
                let (a, b) = if kind == 'Q' { (from + (a - from) * (2. / 3.), to + (a - to) * (2. / 3.)) } else { (a, b) };
                let line = lines.last_mut().unwrap();
                for i in 1..=10 {
                    let t = i as f32 / 10.;
                    let u = 1. - t;
                    line.push((from.to_vec2() * (u * u * u) + a.to_vec2() * (3. * u * u * t) + b.to_vec2() * (3. * u * t * t) + to.to_vec2() * (t * t * t)).to_pos2());
                }
                control = b;
                at = to;
                continue;
            }
            _ => {
                number();
                continue;
            }
        }
        control = at;
        lines.last_mut().unwrap().push(at);
    }
    lines
}

pub fn paint(painter: &Painter, name: &str, center: Pos2, size: f32, color: Color32) {
    let Some(lines) = SHAPES.get(name) else { return };
    let scale = size / 24.;
    let stroke = Stroke::new((1.9 * scale).max(1.2), color);
    for line in lines {
        let points = line.iter().map(|p| center + (*p - pos2(12., 12.)) * scale).collect();
        painter.add(Shape::line(points, stroke));
    }
}

pub fn button(ui: &mut Ui, icon: &str, tip: &str, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size + 14., size + 12.), Sense::click());
    if response.clicked() {
        crate::sound::click();
    }
    let time = ui.style().animation_time;
    let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), time);
    if hover > 0. {
        ui.painter().rect_filled(rect.shrink(3. * (1. - hover)), 7, ui.visuals().extreme_bg_color.gamma_multiply(hover));
    }
    let lift = if response.is_pointer_button_down_on() { 1. } else { -hover };
    paint(ui.painter(), icon, rect.center() + vec2(0., lift), size, color);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
    response.on_hover_text(tip)
}

#[test]
fn every_icon_draws_inside_its_box() {
    for (name, lines) in SHAPES.iter() {
        assert!(!lines.is_empty(), "{name}");
        for point in lines.iter().flatten() {
            assert!((-1.0..=25.0).contains(&point.x) && (-1.0..=25.0).contains(&point.y), "{name} {point:?}");
        }
    }
}
