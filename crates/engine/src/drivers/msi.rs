use super::msi_boards::*;
use super::{text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::{Duration, Instant};

const VENDOR: u16 = 0x1462;
const SHARED: u16 = 0x0076;
const SETUP: usize = 185;
const LIGHTS: usize = 725;
const SLOTS: usize = 240;
const SHORT: usize = 40;
const DIRECT: u8 = 0x25;
const STEADY: u8 = 0x01;
const PAUSE: Duration = Duration::from_millis(13);
const TRUST: Duration = Duration::from_secs(2);

const RAINBOW_1: usize = 31;
const RAINBOW_2: usize = 42;
const CORSAIR: usize = 53;
const ONBOARD: usize = 74;
const RGB_2: usize = 174;

struct Header {
    zone: usize,
    offset: usize,
    long: bool,
    port: [u8; 2],
}

pub struct Msi {
    device: HidDevice,
    original: Option<Vec<u8>>,
    zones: Vec<Zone>,
    headers: Vec<Header>,
    fixed: Vec<(usize, usize)>,
    split: Option<bool>,
    sent: Vec<([u8; LIGHTS], Instant)>,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == VENDOR && BOARDS.iter().any(|b| b.0 == info.product_id())
}

fn setup(split: bool, headers: &[Header]) -> [u8; SETUP] {
    let mut p = [0; SETUP];
    p[0] = 0x52;
    let mut zone = |at: usize, effect: u8, flags: u8, color: u8| {
        p[at] = effect;
        p[at + 4] = flags;
        p[at + 8] = color;
    };
    zone(1, STEADY, 0x08, 0x80);
    zone(11, STEADY, 0x2a, 0x80);
    zone(21, STEADY, 0x2a, 0x80);
    let direct = |offset: usize| split && headers.iter().any(|h| h.offset == offset);
    zone(RAINBOW_1, if direct(RAINBOW_1) { DIRECT } else { STEADY }, 0x29, 0x80);
    zone(RAINBOW_2, if direct(RAINBOW_2) { DIRECT } else { STEADY }, 0x29, 0x80);
    zone(64, STEADY, 0x28, 0x80);
    zone(ONBOARD, DIRECT, 0xa9, if split { 0xb1 } else { 0xbf });
    (1..10).for_each(|n| zone(ONBOARD + n * 10, STEADY, 0x28, 0x80));
    zone(RGB_2, STEADY, 0x2a, 0x80);
    p[RAINBOW_1 + 10] = if split { 200 } else { SHORT as u8 };
    p[RAINBOW_2 + 10] = if split { 240 } else { SHORT as u8 };
    p[CORSAIR] = if direct(CORSAIR) { DIRECT } else { STEADY };
    p[CORSAIR + 4] = 0x29;
    p[CORSAIR + 8] = 0x82;
    p[CORSAIR + 10] = if split { 240 } else { 120 };
    p
}

fn sheet(port: [u8; 2]) -> [u8; LIGHTS] {
    let mut p = [0; LIGHTS];
    p[..5].copy_from_slice(&[0x53, 0x25, port[0], port[1], 0]);
    p
}

fn put(sheet: &mut [u8; LIGHTS], from: usize, colors: &[Rgb]) {
    for (slot, color) in sheet[5..].chunks_exact_mut(3).skip(from).zip(colors) {
        slot.copy_from_slice(&[color.0, color.1, color.2]);
    }
}

fn last_lit(colors: &[Rgb]) -> usize {
    colors.iter().rposition(|c| *c != Rgb::BLACK).map_or(0, |at| at + 1)
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let mut wanted = info.product_id();
    if wanted == SHARED {
        let serial = info.serial_number().unwrap_or("");
        wanted = serial.get(..4).and_then(|s| u16::from_str_radix(s, 16).ok()).unwrap_or(SHARED);
    }
    let Some(&(_, board, onboard, pipe_1, pipe_2, strips, parts, firmware)) = BOARDS.iter().find(|b| b.0 == wanted) else {
        return Ok(None);
    };
    if firmware > 0 {
        let mut ask = [0xcc; 64];
        ask[..2].copy_from_slice(&[0x01, 0xb0]);
        text(device.write(&ask))?;
        let mut reply = [0; 64];
        if text(device.read_timeout(&mut reply, 300))? < 3 || reply[2] < firmware {
            return Err("firmware is too old for direct lighting".into());
        }
    }
    let mut original = vec![0; 1024];
    original[0] = 0x52;
    let size = text(device.get_feature_report(&mut original))?;
    if size < SETUP {
        return Err(format!("unexpected settings size {size}"));
    }
    original.truncate(SETUP);
    original[SETUP - 1] = 0;
    let ours = original[ONBOARD] == DIRECT;

    let mut zones = vec![];
    let mut headers = vec![];
    let mut fixed = vec![];
    for (flag, offset, label, most, port) in [(R1, RAINBOW_1, "JRAINBOW1", 200, [4, 0]), (R2, RAINBOW_2, "JRAINBOW2", 240, [4, 1]), (R3, CORSAIR, "JRAINBOW3", 240, [5, 0])] {
        if parts & flag != 0 {
            headers.push(Header { zone: zones.len(), offset, long: flag == R3, port });
            zones.push(Zone::header(label, most));
        }
    }
    let mut at = 0;
    for (count, shown, label) in [(onboard, parts & BOARD != 0, "Board"), (pipe_1, parts & P1 != 0, "Pipe 1"), (pipe_2, parts & P2 != 0, "Pipe 2")] {
        if shown && count > 0 {
            fixed.push((zones.len(), at));
            zones.push(Zone::fixed(label, count, Shape::Line));
        }
        at += count;
    }
    for n in 0..strips {
        fixed.push((zones.len(), at + n));
        zones.push(Zone::fixed(format!("JRGB{}", n + 1), 1, Shape::Line));
    }
    let shared = at + strips;
    fixed.extend(headers.iter().map(|h| (h.zone, shared + place(h))));
    let driver = Msi { device, original: (!ours).then_some(original), zones, headers, fixed, split: None, sent: vec![] };
    Ok(Some(Found { id: String::new(), name: format!("MSI {board}"), kind: Kind::Board, driver: Box::new(driver) }))
}

fn place(header: &Header) -> usize {
    match header.offset {
        RAINBOW_1 => 0,
        RAINBOW_2 => SHORT,
        _ => SHORT * 2,
    }
}

impl Driver for Msi {
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
    }

    fn gap(&self) -> Duration {
        PAUSE
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        let long = self.headers.iter().any(|h| last_lit(&colors[h.zone]) > if h.long { 120 } else { SHORT });
        let split = long || self.split == Some(true);
        if self.split.is_none() && !split {
            text(self.device.send_feature_report(&setup(true, &self.headers)))?;
            std::thread::sleep(PAUSE);
            for header in &self.headers {
                text(self.device.send_feature_report(&sheet(header.port)))?;
                std::thread::sleep(PAUSE);
            }
        }
        if self.split != Some(split) {
            text(self.device.send_feature_report(&setup(split, &self.headers)))?;
            std::thread::sleep(PAUSE);
            self.split = Some(split);
            self.sent.clear();
        }
        if split {
            for header in &self.headers {
                let mut sheet = sheet(header.port);
                put(&mut sheet, 0, &colors[header.zone]);
                if self.sent.iter().any(|(s, at)| *s == sheet && at.elapsed() < TRUST) {
                    continue;
                }
                self.sent.retain(|(s, _)| s[..5] != sheet[..5]);
                self.sent.push((sheet, Instant::now()));
                if let Err(e) = self.device.send_feature_report(&sheet) {
                    self.sent.clear();
                    return Err(e.to_string());
                }
                std::thread::sleep(PAUSE);
            }
        }
        let mut shared = sheet([6, 0]);
        for &(zone, at) in &self.fixed {
            let header = self.headers.iter().find(|h| h.zone == zone);
            match header {
                Some(_) if split => {}
                Some(h) => put(&mut shared, at, &colors[zone][..colors[zone].len().min(if h.long { 120 } else { SHORT }).min(SLOTS - at)]),
                None => put(&mut shared, at, &colors[zone]),
            }
        }
        text(self.device.send_feature_report(&shared))
    }

    fn release(&mut self) {
        if let Some(original) = &self.original {
            let _ = self.device.send_feature_report(original);
        }
        self.split = None;
        self.sent.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers() -> Vec<Header> {
        vec![Header { zone: 0, offset: RAINBOW_1, long: false, port: [4, 0] }, Header { zone: 1, offset: RAINBOW_2, long: false, port: [4, 1] }]
    }

    #[test]
    fn the_setup_packet_never_saves_to_flash() {
        for split in [false, true] {
            let p = setup(split, &headers());
            assert_eq!((p.len(), p[0], p[184]), (185, 0x52, 0));
            assert_eq!(p[ONBOARD], DIRECT);
            assert_eq!(p[RAINBOW_1], if split { DIRECT } else { STEADY });
            assert_eq!(p[ONBOARD + 8], if split { 0xb1 } else { 0xbf });
        }
    }

    #[test]
    fn lights_land_in_their_slots() {
        let mut p = sheet([4, 1]);
        put(&mut p, 2, &[Rgb(1, 2, 3)]);
        assert_eq!(&p[..5], &[0x53, 0x25, 4, 1, 0]);
        assert_eq!(&p[11..14], &[1, 2, 3]);
        put(&mut p, 239, &[Rgb::WHITE; 9]);
        assert_eq!(&p[722..], &[255; 3]);
    }

    #[test]
    fn boards_fit_the_shared_sheet() {
        for b in BOARDS {
            let used = b.2 + b.3 + b.4 + b.5 + SHORT * 2 + if b.6 & R3 != 0 { 120 } else { 0 };
            assert!(used <= SLOTS, "{}", b.1);
        }
    }
}
