use super::{text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::Duration;

const PRODUCTS: [(u16, &str, usize); 7] = [
    (0x0c1a, "Lighting Node Core", 1),
    (0x0c0b, "Lighting Node Pro", 2),
    (0x0c10, "Commander Pro", 2),
    (0x0c1e, "LS100", 1),
    (0x1d00, "Obsidian 1000D", 2),
    (0x1d04, "Spec Omega RGB", 2),
    (0x0c23, "LT100", 2),
];
const PACKET: usize = 50;

struct Corsair {
    device: HidDevice,
    channels: usize,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == 0x1b1c && PRODUCTS.iter().any(|p| p.0 == info.product_id())
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let Some(&(_, name, channels)) = PRODUCTS.iter().find(|p| p.0 == info.product_id()) else { return Ok(None) };
    Ok(Some(Found { id: String::new(), name: format!("Corsair {name}"), kind: Kind::Hub, driver: Box::new(Corsair { device, channels }) }))
}

impl Corsair {
    fn send(&self, head: &[u8], data: &[u8]) -> Outcome {
        let mut p = [0; 65];
        p[1..=head.len()].copy_from_slice(head);
        p[head.len() + 1..][..data.len()].copy_from_slice(data);
        text(self.device.write(&p))?;
        text(self.device.read_timeout(&mut [0; 17], 15)).map(drop)
    }
}

impl Driver for Corsair {
    fn zones(&self) -> Vec<Zone> {
        (1..=self.channels).map(|n| Zone::header(format!("Channel {n}"), 204)).collect()
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(33)
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        for (channel, colors) in colors.iter().enumerate() {
            let channel = channel as u8;
            self.send(&[0x38, channel, 2], &[])?;
            for (index, part) in colors.chunks(PACKET).enumerate() {
                let start = (index * PACKET) as u8;
                for (plane, pick) in [|c: &Rgb| c.0, |c: &Rgb| c.1, |c: &Rgb| c.2].into_iter().enumerate() {
                    let values: Vec<u8> = part.iter().map(pick).collect();
                    self.send(&[0x32, channel, start, part.len() as u8, plane as u8], &values)?;
                }
            }
        }
        self.send(&[0x33, 0xff], &[])
    }

    fn release(&mut self) {
        for channel in 0..self.channels as u8 {
            let _ = self.send(&[0x38, channel, 1], &[]);
        }
        let _ = self.send(&[0x33, 0xff], &[]);
    }
}
