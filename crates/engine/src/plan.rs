use crate::config::{Config, Header, Look, PartKind, Profile};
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
}

pub fn zone_key(device: &Device, zone: usize) -> String {
    format!("{}|{zone}", device.id)
}

pub fn header(config: &Config, key: &str) -> Header {
    config.headers.get(key).cloned().unwrap_or_default()
}

pub fn plan(config: &Config, profile: &Profile, devices: &[Device]) -> Vec<Target> {
    let mut targets: Vec<Target> = vec![];
    let mut counts = [0; 3];
    for (d, device) in devices.iter().enumerate().filter(|(_, d)| !config.hidden.contains(&d.id)) {
        for (z, zone) in device.zones.iter().enumerate() {
            let key = zone_key(device, z);
            let mut add = |part: usize, name: String, role: Role, start: usize, spots: Vec<Spot>| {
                let key = format!("{key}|{part}");
                let look = profile.own.get(&key).unwrap_or(&profile.base).clone();
                targets.push(Target { key, name, role, device: d, zone: z, start, spots, look, index: 0, total: 1 });
            };
            if !zone.header {
                let name = if device.zones.len() > 1 { zone.name.clone() } else { device.name.clone() };
                add(0, name, Role::Fixed(device.kind), 0, spots(&zone.shape, zone.leds));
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
                add(p, format!("{label} {}", counts[part.kind as usize]), role, start, spots(&shape, leds));
                start += leds;
            }
        }
    }
    for at in 0..targets.len() {
        let same = |t: &&Target| t.look == targets[at].look;
        let (index, total) = (targets[..at].iter().filter(same).count(), targets.iter().filter(same).count());
        (targets[at].index, targets[at].total) = (index, total);
    }
    targets
}

impl Target {
    pub fn paint(&self, time: f64, senses: &Senses, out: &mut Vec<Rgb>) {
        out.clear();
        out.resize(self.spots.len(), Rgb::BLACK);
        paint(&self.look, &Stage { time, senses, index: self.index, total: self.total, leds: out.len() }, &self.spots, out);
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
        let fan = Part { kind: PartKind::Fan, leds: 16 };
        config.headers.insert("board|0".into(), Header { parts: vec![fan, Part { kind: PartKind::Cooler, leds: 30 }, fan, fan], ..Default::default() });
        let targets = plan(&config, config.profile(), &[board()]);
        let shape: Vec<_> = targets.iter().map(|t| (t.name.as_str(), t.start, t.spots.len(), t.index)).collect();
        assert_eq!(shape, [("Fan 1", 0, 16, 0), ("Cooler 1", 16, 30, 1), ("Fan 2", 46, 14, 2), ("Board", 0, 6, 3)]);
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
