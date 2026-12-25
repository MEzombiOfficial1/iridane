use crate::draw::{between, color};
use crate::look::{card, small, title};
use crate::{icons, App};
use eframe::egui::*;
use lights::effects::Effect;
use lights::heat::{read, Part, Reading};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const KEPT: usize = 300;

struct Track {
    now: Reading,
    low: f32,
    high: f32,
    past: VecDeque<f32>,
}

#[derive(Default)]
struct Shared {
    on: AtomicBool,
    tracks: Mutex<Vec<Track>>,
}

pub struct Temps {
    shared: Arc<Shared>,
    thread: std::thread::Thread,
}

fn keep(tracks: &mut Vec<Track>, readings: Vec<Reading>) {
    let same = |a: &Reading, b: &Reading| a.part == b.part && a.name == b.name;
    tracks.retain(|t| readings.iter().any(|r| same(r, &t.now)));
    for reading in readings {
        let heat = reading.heat;
        let at = tracks.iter().position(|t| same(&t.now, &reading)).unwrap_or_else(|| {
            tracks.push(Track { now: reading.clone(), low: heat, high: heat, past: VecDeque::new() });
            tracks.len() - 1
        });
        let track = &mut tracks[at];
        (track.now, track.low, track.high) = (reading, track.low.min(heat), track.high.max(heat));
        track.past.push_back(heat);
        if track.past.len() > KEPT {
            track.past.pop_front();
        }
    }
    tracks.sort_by_key(|t| t.now.part as u8);
}

impl Temps {
    pub fn start(ctx: Context) -> Self {
        let shared = Arc::new(Shared::default());
        let watched = shared.clone();
        let thread = std::thread::spawn(move || loop {
            if !watched.on.load(Relaxed) {
                std::thread::park();
                continue;
            }
            keep(&mut watched.tracks.lock().unwrap(), read());
            ctx.request_repaint();
            std::thread::sleep(Duration::from_secs(1));
        });
        Self { shared, thread: thread.thread().clone() }
    }

    pub fn watch(&self, on: bool) {
        if self.shared.on.swap(on, Relaxed) != on && on {
            self.thread.unpark();
        }
    }
}

fn graph(ui: &Ui, r: Rect, track: &Track, tint: Color32) {
    let (low, high) = ((track.low - 4.).min(track.high - 14.), track.high + 4.);
    let step = r.width() / (KEPT - 1) as f32;
    let from = r.right() - step * (track.past.len() - 1) as f32;
    let line: Vec<Pos2> = track.past.iter().enumerate().map(|(i, heat)| pos2(from + step * i as f32, r.bottom() - r.height() * (heat - low) / (high - low))).collect();
    let mut under = Mesh::default();
    for (i, at) in line.iter().enumerate() {
        under.colored_vertex(*at, tint.gamma_multiply(0.22));
        under.colored_vertex(pos2(at.x, r.bottom()), Color32::TRANSPARENT);
        if i > 0 {
            let n = i as u32 * 2;
            under.add_triangle(n - 2, n - 1, n);
            under.add_triangle(n - 1, n, n + 1);
        }
    }
    ui.painter().add(Shape::mesh(under));
    let last = *line.last().unwrap_or(&r.right_bottom());
    ui.painter().add(Shape::line(line, Stroke::new(1.8_f32, tint)));
    ui.painter().circle_filled(last, 3., tint);
}

impl App {
    pub fn temperatures(&mut self, ui: &mut Ui) {
        let c = self.colors;
        ui.label(RichText::new("Temps").size(24.));
        let tracks = self.temps.shared.tracks.lock().unwrap();
        for track in tracks.iter() {
            let heat = track.now.heat;
            let tint = color(between(&Effect::Load.palette(), (heat - 30.) / 60., false));
            card(ui, c, |ui| {
                ui.horizontal(|ui| {
                    let symbol = match track.now.part {
                        Part::Processor => "CircuitBoard",
                        Part::Graphics => "MonitorPlay",
                        Part::Drive => "MemoryStick",
                    };
                    let (r, _) = ui.allocate_exact_size(vec2(22., 29.), Sense::hover());
                    icons::paint(ui.painter(), symbol, r.center(), 17., c.fg);
                    title(ui, &track.now.name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{heat:.0} °C")).size(24.).color(tint));
                    });
                });
                ui.add_space(6.);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::hover());
                graph(ui, r.shrink2(vec2(4., 4.)), track, tint);
                ui.horizontal(|ui| {
                    ui.label(small(format!("Lowest {:.0} °C", track.low), c));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small(format!("Highest {:.0} °C", track.high), c)));
                });
            });
        }
        if !tracks.is_empty() && tracks.iter().all(|t| t.now.part != Part::Processor) {
            card(ui, c, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22., 29.), Sense::hover());
                    icons::paint(ui.painter(), "CircuitBoard", r.center(), 17., c.dim);
                    title(ui, "CPU");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(small("Needs Afterburner, Core Temp or HWiNFO running", c)));
                });
            });
        }
    }
}

#[test]
fn tracks_follow_their_readings() {
    let gpu = |heat| Reading { part: Part::Graphics, name: "GPU".into(), heat };
    let mut tracks = vec![];
    keep(&mut tracks, vec![gpu(50.)]);
    keep(&mut tracks, vec![gpu(62.), Reading { part: Part::Processor, name: "CPU".into(), heat: 40. }]);
    assert_eq!(tracks.iter().map(|t| (t.now.part, t.low, t.high, t.past.len())).collect::<Vec<_>>(), [(Part::Processor, 40., 40., 1), (Part::Graphics, 50., 62., 2)]);
    (0..KEPT).for_each(|_| keep(&mut tracks, vec![gpu(45.)]));
    assert_eq!((tracks.len(), tracks[0].past.len(), tracks[0].low), (1, KEPT, 45.));
}
