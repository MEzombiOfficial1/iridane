use super::razer_models::MODELS;
use super::{text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::Duration;

const DONE: u8 = 2;

struct Razer {
    device: HidDevice,
    transaction: u8,
    extended: bool,
    rows: usize,
    columns: usize,
    keys: bool,
    ready: bool,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == 0x1532 && MODELS.iter().any(|m| m.0 == info.product_id())
}

fn report(transaction: u8, class: u8, command: u8, size: u8, data: &[u8]) -> [u8; 91] {
    let mut p = [0; 91];
    p[2] = transaction;
    p[6] = size;
    p[7] = class;
    p[8] = command;
    p[9..9 + data.len()].copy_from_slice(data);
    p[89] = p[3..89].iter().fold(0, |sum, b| sum ^ b);
    p
}

fn answers(device: &HidDevice, transaction: u8) -> bool {
    if device.send_feature_report(&report(transaction, 0, 0x81, 2, &[])).is_err() {
        return false;
    }
    (0..20).any(|_| {
        std::thread::sleep(Duration::from_millis(3));
        let mut reply = [0; 91];
        device.get_feature_report(&mut reply).is_ok() && reply[1] == DONE && reply[7..9] == [0, 0x81]
    })
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let Some(&(_, name, kind, extended, transaction, rows, columns)) = MODELS.iter().find(|m| m.0 == info.product_id()) else { return Ok(None) };
    if !answers(&device, transaction) {
        return Ok(None);
    }
    let driver = Razer { device, transaction, extended, rows: rows as usize, columns: columns as usize, keys: kind == Kind::Keyboard, ready: false };
    Ok(Some(Found { id: String::new(), name: format!("Razer {name}"), kind, driver: Box::new(driver) }))
}

impl Razer {
    fn send(&self, class: u8, command: u8, size: u8, data: &[u8]) -> Outcome {
        text(self.device.send_feature_report(&report(self.transaction, class, command, size, data)))?;
        std::thread::sleep(Duration::from_micros(800));
        Ok(())
    }
}

impl Driver for Razer {
    fn zones(&self) -> Vec<Zone> {
        let shape = if self.rows > 1 { Shape::grid(self.columns, self.rows) } else { Shape::Line };
        vec![Zone::fixed(if self.keys { "Keys" } else { "Lights" }, self.rows * self.columns, shape)]
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        for (row, colors) in colors[0].chunks(self.columns).enumerate() {
            let last = colors.len() as u8 - 1;
            let mut data = if self.extended { vec![0, 0, row as u8, 0, last] } else { vec![0xff, row as u8, 0, last] };
            data.extend(colors.iter().flat_map(|c| [c.0, c.1, c.2]));
            let (class, command) = if self.extended { (0x0f, 0x03) } else { (0x03, 0x0b) };
            self.send(class, command, data.len() as u8, &data)?;
        }
        if !self.ready || !self.extended {
            match self.extended {
                true => self.send(0x0f, 0x02, 0x0c, &[0, 0, 8])?,
                false => self.send(0x03, 0x0a, 2, &[5, 0])?,
            }
            self.ready = true;
        }
        Ok(())
    }

    fn release(&mut self) {
        let _ = match self.extended {
            true => self.send(0x0f, 0x02, 0x06, &[0, 0, 3]),
            false => self.send(0x03, 0x0a, 1, &[4]),
        };
        self.ready = false;
    }
}

#[test]
fn reports_fit_and_carry_their_checksum() {
    let p = report(0x1f, 0x0f, 0x03, 80, &[1; 80]);
    assert_eq!(p[89], 80 ^ 0x0f ^ 0x03);
    assert!(MODELS.iter().all(|m| m.6 as usize * 3 + 5 <= 80));
    assert!(MODELS.windows(2).all(|m| m[0].0 < m[1].0));
}
