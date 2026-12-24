use super::{text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::Duration;

const PRODUCTS: [u16; 4] = [0x8297, 0x8950, 0x5702, 0x5711];
const PACKET: usize = 19;
const STRIPS: [(u8, u8); 4] = [(0x58, 0x01), (0x59, 0x02), (0x62, 0x08), (0x63, 0x10)];

struct Fusion {
    device: HidDevice,
    zones: Vec<Zone>,
    orders: Vec<[usize; 3]>,
    board: Rgb,
    ready: bool,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == 0x048d && PRODUCTS.contains(&info.product_id()) && info.usage_page() == 0xff89 && info.usage() == 0xcc
}

fn packet(bytes: &[u8]) -> [u8; 64] {
    let mut p = [0; 64];
    p[0] = 0xcc;
    p[1..=bytes.len()].copy_from_slice(bytes);
    p
}

fn order(table: &[u8]) -> [usize; 3] {
    let places = [table[2] as usize, table[1] as usize, table[0] as usize];
    let mut sorted = places;
    sorted.sort_unstable();
    if sorted == [0, 1, 2] { places } else { [1, 0, 2] }
}

fn strip(header: u8, places: [usize; 3], colors: &[Rgb]) -> impl Iterator<Item = [u8; 64]> + '_ {
    colors.chunks(PACKET).enumerate().map(move |(index, part)| {
        let offset = ((index * PACKET * 3) as u16).to_le_bytes();
        let mut p = packet(&[header, offset[0], offset[1], part.len() as u8 * 3]);
        for (slot, c) in p[5..].chunks_exact_mut(3).zip(part) {
            slot[places[0]] = c.0;
            slot[places[1]] = c.1;
            slot[places[2]] = c.2;
        }
        p
    })
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    text(device.send_feature_report(&packet(&[0x60])))?;
    let mut report = [0; 64];
    report[0] = 0xcc;
    if text(device.get_feature_report(&mut report))? < 64 {
        return Err("no hardware report".into());
    }
    let mut orders = vec![order(&report[44..]), order(&report[48..])];
    if info.product_id() == 0x5711 {
        text(device.send_feature_report(&packet(&[0x61])))?;
        let mut more = [0; 64];
        more[0] = 0xcc;
        text(device.get_feature_report(&mut more))?;
        orders.extend([order(&more[4..]), order(&more[8..])]);
    }
    let mut zones: Vec<Zone> = (1..=orders.len()).map(|n| Zone::header(format!("ARGB {n}"), 256)).collect();
    zones.push(Zone::fixed("Board", 1, Shape::Line));
    let label = String::from_utf8_lossy(&report[12..40]).trim_matches(['\0', ' ']).to_string();
    let name = if label.is_empty() { "Gigabyte RGB Fusion".into() } else { format!("Gigabyte {label}") };
    Ok(Some(Found { id: String::new(), name, kind: Kind::Board, driver: Box::new(Fusion { device, zones, orders, board: Rgb::BLACK, ready: false }) }))
}

impl Fusion {
    fn send(&self, bytes: &[u8]) -> Outcome {
        text(self.device.send_feature_report(&packet(bytes)))
    }

    fn prepare(&mut self) -> Outcome {
        for register in 0x20..=0x27 {
            self.send(&[register])?;
        }
        self.send(&[0x28, 0xff])?;
        self.send(&[0x31, 0])?;
        self.send(&[0x34, 0x22, 0x22, 0x22])?;
        self.send(&[0x32, STRIPS[..self.orders.len()].iter().fold(0, |mask, s| mask | s.1)])?;
        std::thread::sleep(Duration::from_millis(50));
        self.ready = true;
        Ok(())
    }

    fn onboard(&mut self, color: Rgb) -> Outcome {
        for zone in [0u8, 1, 2, 3, 4, 7] {
            let mut p = [0; 24];
            p[0] = 0x20 + zone;
            p[1] = 1 << zone;
            p[10] = 1;
            p[11] = 255;
            p[13..16].copy_from_slice(&[color.2, color.1, color.0]);
            self.send(&p)?;
        }
        self.send(&[0x28, 0x9f])?;
        self.board = color;
        Ok(())
    }
}

impl Driver for Fusion {
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(33)
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        let fresh = !self.ready;
        if fresh {
            self.prepare()?;
        }
        for ((places, colors), (header, _)) in self.orders.iter().zip(colors).zip(STRIPS) {
            for p in strip(header, *places, colors) {
                text(self.device.send_feature_report(&p))?;
            }
        }
        let board = colors.last().and_then(|z| z.first()).copied().unwrap_or_default();
        if fresh || board != self.board {
            self.onboard(board)?;
        }
        Ok(())
    }

    fn release(&mut self) {
        let _ = self.send(&[0x32, 0]);
        self.ready = false;
    }
}

#[test]
fn strips_follow_the_calibrated_order() {
    assert_eq!(order(&[2, 0, 1, 0]), [1, 0, 2]);
    assert_eq!(order(&[0, 0, 0, 0]), [1, 0, 2]);
    let sent: Vec<_> = strip(0x59, [1, 0, 2], &[Rgb(1, 2, 3); 20]).collect();
    assert_eq!(&sent[0][..8], &[0xcc, 0x59, 0, 0, 57, 2, 1, 3]);
    assert_eq!(&sent[1][..8], &[0xcc, 0x59, 57, 0, 3, 2, 1, 3]);
}
