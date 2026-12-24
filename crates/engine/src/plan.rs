use crate::config::{Config, Header, Look, Part, PartKind, Place, Profile};
use crate::device::{Kind, Rgb, Shape, Zone};
use crate::effects::{paint, spots, Senses, Spot, Stage};

#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub zones: Vec<Zone>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Fan,
    Cooler,
    Strip,
    Fixed(Kind),
}

#[derive(Clone, Debug)]
pub struct Target {
    pub key: String,
    pub name: String,
    pub role: Role,
    pub device: usize,
    pub zone: usize,
    pub start: usize,
    pub spots: Vec<Spot>,
    pub look: Look,
    pub index: usize,
    pub total: usize,
    pub part: Option<Part>,
    pub size: [f32; 2],
    pub place: Place,
    pub field: Option<Vec<Spot>>,
}

pub fn zone_key(device: &Device, zone: usize) -> String {
    format!("{}|{zone}", device.id)
}

pub fn header(config: &Config, key: &str) -> Header {
    config.headers.get(key).cloned().unwrap_or_default()
}

fn extent(role: Role, leds: usize) -> [f32; 2] {
    match role {
        Role::Fan => [126.; 2],
        Role::Cooler => [134.; 2],
        Role::Strip => [240., 46.],
        Role::Fixed(Kind::Keyboard) if leds > 12 => [330., 122.],
        Role::Fixed(Kind::Mouse) => [74., 122.],
        Role::Fixed(Kind::Board) if leds > 1 => [122.; 2],
        Role::Fixed(_) if leds > 60 => [280., 46.],
        Role::Fixed(_) if leds == 1 => [90., 46.],
        Role::Fixed(_) => [170., 46.],
    }
}

fn arrange(targets: &mut [Target], config: &Config) {
    let (mut x, mut y, mut high) = (0., 0., 0_f32);
    for target in targets {
        let [wide, tall] = target.size;
        if x > 0. && x + wide > 900. {
            (x, y, high) = (0., y + high + 44., 0.);
        }
        let free = Place { x: x + wide * 0.5, y: y + tall * 0.5, ..Default::default() };
        target.place = config.layout.places.get(&target.key).copied().unwrap_or(free);
        x += wide + 24.;
        high = high.max(tall);
    }
}

fn spread(targets: &mut [Target]) {
    let global: Vec<Vec<[f32; 2]>> = targets
        .iter()
        .map(|t| {
            let (sin, cos) = (t.place.turn * std::f32::consts::TAU).sin_cos();
            let at = |s: &Spot| {
                let (x, y) = ((s.x - 0.5) * t.size[0] * t.place.scale * 0.85, (s.y - 0.5) * t.size[1] * t.place.scale * 0.85);
                [t.place.x + x * cos - y * sin, t.place.y + x * sin + y * cos]
            };
            t.spots.iter().map(at).collect()
        })
        .collect();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for point in global.iter().flatten() {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    let range = [0, 1].map(|axis| (high[axis] - low[axis]).max(1.));
    for (target, points) in targets.iter_mut().zip(global).filter(|(t, _)| t.look.linked) {
        let (sin, cos) = (target.look.angle * std::f32::consts::TAU).sin_cos();
        let reach = (range[0] * cos).abs() + (range[1] * sin).abs();
        target.field = Some(
            points
                .iter()
                .map(|p| {
                    let (dx, dy) = (p[0] - low[0] - range[0] * 0.5, p[1] - low[1] - range[1] * 0.5);
                    Spot { along: (0.5 + (dx * cos + dy * sin) / reach).clamp(0., 1.), x: dx / range[0] + 0.5, y: (dy / range[1] + 0.5).max(1e-4), round: false }
                })
                .collect(),
        );
        (target.index, target.total) = (0, 1);
    }
}

pub fn plan(config: &Config, profile: &Profile, devices: &[Device]) -> Vec<Target> {
    let mut targets: Vec<Target> = vec![];
    let mut counts = [0; 3];
    for (d, device) in devices.iter().enumerate().filter(|(_, d)| !config.hidden.contains(&d.id)) {
        for (z, zone) in device.zones.iter().enumerate() {
            let key = zone_key(device, z);
            let mut add = |part: usize, name: String, role: Role, start: usize, spots: Vec<Spot>, made: Option<Part>| {
                let key = format!("{key}|{part}");
                let look = profile.own.get(&key).unwrap_or(&profile.base).clone();
                let name = config.names.get(&key).cloned().unwrap_or(name);
                let size = extent(role, spots.len());
                targets.push(Target { key, name, role, device: d, zone: z, start, spots, look, index: 0, total: 1, part: made, size, place: Place::default(), field: None });
            };
            if !zone.header {
                let name = if device.zones.len() > 1 { zone.name.clone() } else { config.names.get(&device.id).unwrap_or(&device.name).clone() };
                add(0, name, Role::Fixed(device.kind), 0, spots(&zone.shape, zone.leds), None);
                continue;
            }
            let mut start = 0;
            for (p, part) in header(config, &key).parts.iter().enumerate() {
                let leds = part.leds.min(zone.leds - start);
                if leds == 0 {
                    break;
                }
                let (role, label, shape) = match part.kind {
                    PartKind::Fan => (Role::Fan, "Fan", Shape::Ring),
                    PartKind::Cooler => (Role::Cooler, "Cooler", Shape::Ring),
                    PartKind::Strip => (Role::Strip, "Strip", Shape::Line),
                };
                counts[part.kind as usize] += 1;
                add(p, format!("{label} {}", counts[part.kind as usize]), role, start, spots(&shape, leds), Some(*part));
                start += leds;
            }
        }
    }
    for at in 0..targets.len() {
        let same = |t: &&Target| t.look == targets[at].look;
        let (index, total) = (targets[..at].iter().filter(same).count(), targets.iter().filter(same).count());
        (targets[at].index, targets[at].total) = (index, total);
    }
    arrange(&mut targets, config);
    if config.layout.on {
        spread(&mut targets);
    }
    targets
}

impl Target {
    pub fn paint(&self, time: f64, senses: &Senses, out: &mut Vec<Rgb>) {
        out.clear();
        out.resize(self.spots.len(), Rgb::BLACK);
        paint(&self.look, &Stage { time, senses, index: self.index, total: self.total, leds: out.len() }, self.field.as_ref().unwrap_or(&self.spots), out);
    }

    pub fn wire(&self, led: usize) -> usize {
        self.part.map_or(led, |part| part.wire(led, self.spots.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Part;

    fn board() -> Device {
        Device { id: "board".into(), name: "Board".into(), kind: Kind::Board, zones: vec![Zone::header("JRAINBOW1", 60), Zone::fixed("Board", 6, Shape::Line)] }
    }

    #[test]
    fn headers_split_into_their_parts() {
        let mut config = Config::default();
        let fan = Part::new(PartKind::Fan, 16);
        config.headers.insert("board|0".into(), Header { parts: vec![fan, Part::new(PartKind::Cooler, 30), fan, fan], ..Default::default() });
        let targets = plan(&config, config.profile(), &[board()]);
        let shape: Vec<_> = targets.iter().map(|t| (t.name.as_str(), t.start, t.spots.len(), t.index)).collect();
        assert_eq!(shape, [("Fan 1", 0, 16, 0), ("Cooler 1", 16, 30, 1), ("Fan 2", 46, 14, 2), ("Board", 0, 6, 3)]);
    }

    #[test]
    fn a_layout_spans_all_devices() {
        let mut config = Config::default();
        config.layout.on = true;
        let targets = plan(&config, config.profile(), &[board()]);
        let along: Vec<f32> = targets.iter().flat_map(|t| t.field.as_ref().unwrap()).map(|s| s.along).collect();
        assert!(along.iter().all(|a| (0. ..=1.).contains(a)));
        assert!(along.iter().any(|a| *a < 0.01) && along.iter().any(|a| *a > 0.99));
        config.profile_mut().base.linked = false;
        assert!(plan(&config, config.profile(), &[board()]).iter().all(|t| t.field.is_none()));
    }

    #[test]
    fn own_looks_leave_the_shared_flow() {
        let mut config = Config::default();
        config.profile_mut().own.insert("board|1|0".into(), Look { speed: 0.9, ..Default::default() });
        let targets = plan(&config, config.profile(), &[board()]);
        assert_eq!(targets.iter().map(|t| (t.index, t.total)).collect::<Vec<_>>(), [(0, 1), (0, 1)]);
        config.hidden.insert("board".into());
        assert!(plan(&config, config.profile(), &[board()]).is_empty());
    }
}
