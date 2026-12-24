use super::{name, text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::{Duration, Instant};

const SOFTWARE: u8 = 0x0a;
const KEYS_V2: u16 = 0x8081;
const EFFECTS_V1: u16 = 0x8070;
const EFFECTS_V2: u16 = 0x8071;
const NAME: u16 = 0x0005;

struct Port {
    device: HidDevice,
    index: u8,
}

enum Lights {
    Keys { feature: u8, codes: Vec<u8>, areas: u8 },
    Areas { feature: u8, modern: bool, steady: Vec<u8> },
}

struct Logitech {
    port: Port,
    lights: Lights,
    control: Option<(u8, bool)>,
    last: Vec<Rgb>,
    fresh: Option<std::time::Instant>,
    ready: bool,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == 0x046d && matches!((info.usage_page(), info.usage()), (0xff43, 0x0602) | (0xff00, 0x0002))
}

impl Port {
    fn send(&self, feature: u8, function: u8, data: &[u8]) -> Outcome {
        let mut p = [0; 20];
        p[..4].copy_from_slice(&[0x11, self.index, feature, function << 4 | SOFTWARE]);
        p[4..4 + data.len()].copy_from_slice(data);
        text(self.device.write(&p)).map(drop)
    }

    fn ask(&self, feature: u8, function: u8, data: &[u8]) -> Outcome<[u8; 16]> {
        self.send(feature, function, data)?;
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_millis(150) {
            let mut reply = [0; 20];
            if text(self.device.read_timeout(&mut reply, 50))? == 0 || reply[1] != self.index {
                continue;
            }
            if reply[2] == feature && reply[3] == function << 4 | SOFTWARE {
                return Ok(reply[4..].try_into().unwrap());
            }
            if matches!(reply[2], 0xff | 0x8f) && reply[3] == feature {
                return Err(format!("request refused with {:#04x}", reply[5]));
            }
        }
        Err("no reply".into())
    }

    fn feature(&self, page: u16) -> Option<u8> {
        self.ask(0, 0, &page.to_be_bytes()).ok().map(|r| r[0]).filter(|index| *index != 0)
    }

    fn name(&self) -> Option<String> {
        let feature = self.feature(NAME)?;
        let long = self.ask(feature, 0, &[]).ok()?[0] as usize;
        let mut bytes = vec![];
        while bytes.len() < long {
            bytes.extend(self.ask(feature, 1, &[bytes.len() as u8]).ok()?);
        }
        bytes.truncate(long);
        String::from_utf8(bytes).ok().map(|s| s.trim_matches(['\0', ' ']).to_string()).filter(|s| !s.is_empty())
    }
}

fn place(code: u8) -> Option<[f32; 2]> {
    const ROWS: [(&[u8], f32, f32); 6] = [
        (&[0x29, 0, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48], 0., 0.),
        (&[0x35, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2d, 0x2e, 0x2a, 0x49, 0x4a, 0x4b, 0x53, 0x54, 0x55, 0x56], 0., 1.),
        (&[0x2b, 0x14, 0x1a, 0x08, 0x15, 0x17, 0x1c, 0x18, 0x0c, 0x12, 0x13, 0x2f, 0x30, 0x31, 0x4c, 0x4d, 0x4e, 0x5f, 0x60, 0x61, 0x57], 0., 2.),
        (&[0x39, 0x04, 0x16, 0x07, 0x09, 0x0a, 0x0b, 0x0d, 0x0e, 0x0f, 0x33, 0x34, 0x32, 0x28, 0, 0, 0, 0x5c, 0x5d, 0x5e], 0., 3.),
        (&[0xe1, 0x64, 0x1d, 0x1b, 0x06, 0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0, 0xe5, 0, 0x52, 0, 0x59, 0x5a, 0x5b, 0x58], 0., 4.),
        (&[0xe0, 0xe3, 0xe2, 0, 0, 0, 0x2c, 0, 0, 0, 0xe6, 0xe7, 0x65, 0xe4, 0x50, 0x51, 0x4f, 0x62, 0, 0x63], 0., 5.),
    ];
    ROWS.iter().find_map(|(keys, left, row)| keys.iter().position(|k| *k == code && code != 0).map(|at| [(left + at as f32) / 20., row / 5.]))
}

fn usage(zone: u8) -> u8 {
    match zone {
        104..=111 => zone + 0x78,
        _ => zone.saturating_add(3),
    }
}

fn keys(port: &Port, feature: u8) -> Outcome<Vec<u8>> {
    let mut codes = vec![];
    for page in 0..3u16 {
        let Ok(reply) = port.ask(feature, 0, &page.to_be_bytes()) else { break };
        for bit in 0..112u16 {
            let code = page * 112 + bit;
            if reply[2 + bit as usize / 8] >> (bit % 8) & 1 == 1 && (1..255).contains(&code) {
                codes.push(code as u8);
            }
        }
    }
    if codes.is_empty() { Err("no keys were listed".into()) } else { Ok(codes) }
}

fn areas(port: &Port, feature: u8, modern: bool) -> Outcome<Vec<u8>> {
    let count = if modern { port.ask(feature, 0, &[0xff, 0xff])?[2] } else { port.ask(feature, 0, &[])?[0] };
    (0..count.min(8))
        .map(|area| {
            let info = if modern { port.ask(feature, 0, &[area, 0xff])? } else { port.ask(feature, 1, &[area])? };
            let effects = info[if modern { 4 } else { 3 }];
            let steady = (0..effects).find(|effect| {
                let reply = if modern { port.ask(feature, 0, &[area, *effect]) } else { port.ask(feature, 2, &[area, *effect]) };
                reply.is_ok_and(|r| r[2..4] == [0, 1])
            });
            steady.ok_or_else(|| "no steady color mode".to_string())
        })
        .collect()
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let mut port = Port { device, index: 0xff };
    let feature = |port: &mut Port, page: u16| {
        for index in [0xff, 1, 2, 3, 4, 5, 6] {
            port.index = index;
            match port.feature(page) {
                Some(found) => return Some(found),
                None if index == 0xff && port.ask(0, 1, &[0, 0, 0x5a]).is_ok() => return None,
                None => {}
            }
        }
        None
    };
    let modern = feature(&mut port, EFFECTS_V2).map(|f| (f, true));
    let effects = modern.or_else(|| feature(&mut port, EFFECTS_V1).map(|f| (f, false)));
    let per_key = match effects {
        Some(_) => port.feature(KEYS_V2),
        None => feature(&mut port, KEYS_V2),
    };
    let lights = match (per_key, effects) {
        (Some(feature), _) => {
            let count = effects.and_then(|(f, modern)| if modern { port.ask(f, 0, &[0xff, 0xff]).ok().map(|r| r[2]) } else { port.ask(f, 0, &[]).ok().map(|r| r[0]) });
            Lights::Keys { feature, codes: keys(&port, feature)?, areas: count.unwrap_or(0).min(16) }
        }
        (None, Some((feature, modern))) => Lights::Areas { feature, modern, steady: areas(&port, feature, modern)? },
        _ => return Ok(None),
    };
    let label = port.name().unwrap_or_else(|| name(&info, "Logitech"));
    let lower = label.to_lowercase();
    let kind = match () {
        _ if matches!(lights, Lights::Keys { .. }) || lower.contains("keyboard") => Kind::Keyboard,
        _ if lower.contains("headset") => Kind::Headset,
        _ if lower.contains("powerplay") => Kind::Pad,
        _ => Kind::Mouse,
    };
    let name = if lower.contains("logi") { label } else { format!("Logitech {label}") };
    let driver = Logitech { port, lights, control: effects, last: vec![], fresh: None, ready: false };
    Ok(Some(Found { id: String::new(), name, kind, driver: Box::new(driver) }))
}

impl Logitech {
    fn own(&self, on: bool) -> Outcome {
        match self.control {
            Some((feature, true)) => self.port.send(feature, 5, &[1, if on { 3 } else { 0 }, if on { 5 } else { 0 }]),
            Some((feature, false)) => self.port.send(feature, 8, &[on as u8, on as u8]),
            None => Ok(()),
        }
    }
}

impl Driver for Logitech {
    fn zones(&self) -> Vec<Zone> {
        match &self.lights {
            Lights::Keys { codes, .. } => {
                let mut spare = 0.;
                let at = codes.iter().map(|code| {
                    place(usage(*code)).unwrap_or_else(|| {
                        spare += 1.;
                        [(spare * 0.09) % 1., 0.]
                    })
                });
                vec![Zone::fixed("Keys", codes.len(), Shape::Map(at.collect()))]
            }
            Lights::Areas { steady, .. } => vec![Zone::fixed("Lights", steady.len(), Shape::Line)],
        }
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(if matches!(self.lights, Lights::Keys { .. }) { 33 } else { 66 })
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        if !self.ready {
            self.own(true)?;
            if let (Lights::Keys { areas, .. }, Some((feature, modern))) = (&self.lights, self.control) {
                for area in 0..*areas {
                    self.port.send(feature, if modern { 1 } else { 3 }, &[area, 0])?;
                }
            }
            self.last.clear();
            self.ready = true;
        }
        if self.fresh.is_none_or(|at| at.elapsed() > Duration::from_secs(3)) {
            self.last.clear();
            self.fresh = Some(std::time::Instant::now());
        }
        let colors = &colors[0];
        let changed: Vec<usize> = (0..colors.len()).filter(|i| self.last.get(*i) != Some(&colors[*i])).collect();
        match &self.lights {
            Lights::Keys { feature, codes, .. } => {
                for group in changed.chunks(4) {
                    let mut data = vec![];
                    for &i in group {
                        data.extend([codes[i], colors[i].0, colors[i].1, colors[i].2]);
                    }
                    self.port.send(*feature, 1, &data)?;
                }
                if !changed.is_empty() {
                    self.port.send(*feature, 7, &[0; 5])?;
                }
            }
            Lights::Areas { feature, modern, steady } => {
                for i in changed {
                    let mut data = [0; 16];
                    data[..5].copy_from_slice(&[i as u8, steady[i], colors[i].0, colors[i].1, colors[i].2]);
                    self.port.send(*feature, if *modern { 1 } else { 3 }, &data)?;
                }
            }
        }
        while text(self.port.device.read_timeout(&mut [0; 20], 0))? > 0 {}
        self.last = colors.clone();
        Ok(())
    }

    fn release(&mut self) {
        let _ = self.own(false);
        self.ready = false;
    }
}

#[test]
fn letters_sit_where_they_do_on_a_keyboard() {
    let at = |code| place(usage(code)).unwrap();
    let (q, w, a, control, escape) = (at(17), at(23), at(1), at(104), at(38));
    assert!(q[0] < w[0] && q[1] == w[1] && a[1] > q[1]);
    assert!(control[1] == 1. && control[0] == 0. && escape == [0., 0.]);
}
