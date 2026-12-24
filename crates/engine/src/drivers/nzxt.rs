use super::{text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::{Duration, Instant};

const PRODUCTS: [(u16, &str, usize); 21] = [
    (0x2001, "Hue 2", 4),
    (0x2002, "Hue 2 Ambient", 2),
    (0x2005, "Motherboard", 2),
    (0x200b, "Motherboard", 2),
    (0x2006, "Smart Device V2", 2),
    (0x200d, "Smart Device V2", 2),
    (0x200f, "Smart Device V2", 2),
    (0x2007, "Kraken X3", 3),
    (0x2014, "Kraken X3 RGB", 3),
    (0x3012, "Kraken Elite RGB", 2),
    (0x2009, "RGB & Fan Controller", 2),
    (0x2010, "RGB & Fan Controller", 2),
    (0x200e, "RGB & Fan Controller", 2),
    (0x2011, "RGB & Fan Controller", 6),
    (0x2019, "RGB & Fan Controller", 6),
    (0x2020, "RGB & Fan Controller", 6),
    (0x201f, "RGB & Fan Controller", 6),
    (0x2022, "RGB & Fan Controller", 6),
    (0x201b, "N7 Motherboard", 6),
    (0x2012, "RGB Controller", 3),
    (0x2021, "RGB Controller", 3),
];
const MOST: usize = 40;

struct Nzxt {
    device: HidDevice,
    zones: Vec<Zone>,
    ports: Vec<(u8, usize, usize)>,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == 0x1e71 && PRODUCTS.iter().any(|p| p.0 == info.product_id())
}

fn accessory(code: u8) -> Option<(&'static str, usize, bool)> {
    Some(match code {
        0x01 | 0x04 => ("Strip", 10, false),
        0x05 => ("Strip", 8, false),
        0x06 => ("Strip", 6, false),
        0x02 | 0x0b | 0x0c | 0x17..=0x19 => ("Fan", 8, true),
        0x08 => ("Cable comb", 14, false),
        0x09 => ("Underglow", 15, false),
        0x0a => ("Underglow", 10, false),
        0x10 => ("Ring", 8, true),
        0x11 => ("Logo", 1, false),
        0x13 | 0x14 => ("Fan", 18, true),
        0x15 | 0x16 => ("Fan Duo", 20, true),
        0x1c => ("Fans 280", 16, false),
        0x1d | 0x1f | 0x2a => ("Fans 360", 24, false),
        0x1e => ("Ring", 24, true),
        _ => return None,
    })
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let Some(&(product, name, channels)) = PRODUCTS.iter().find(|p| p.0 == info.product_id()) else { return Ok(None) };
    let mut ask = [0; 64];
    ask[..2].copy_from_slice(&[0x20, 0x03]);
    text(device.write(&ask))?;
    let begun = Instant::now();
    let mut reply = [0; 64];
    while begun.elapsed() < Duration::from_millis(600) {
        if text(device.read_timeout(&mut reply, 100))? > 0 && reply[..2] == [0x21, 0x03] {
            break;
        }
        reply = [0; 64];
    }
    let (mut zones, mut ports) = (vec![], vec![]);
    for channel in 0..channels {
        let mut start = 0;
        for slot in 0..6 {
            let code = reply.get(0x0f + channel * 6 + slot).copied().unwrap_or(0);
            let Some((label, leds, round)) = accessory(code) else { continue };
            if start + leds > MOST {
                break;
            }
            ports.push((channel as u8, start, leds));
            zones.push(Zone::fixed(format!("{label} {}.{}", channel + 1, slot + 1), leds, if round { Shape::Ring } else { Shape::Line }));
            start += leds;
        }
    }
    if zones.is_empty() {
        return Ok(None);
    }
    let kind = match product {
        0x2007 | 0x2014 | 0x3012 => Kind::Cooler,
        0x2005 | 0x200b | 0x201b => Kind::Board,
        _ => Kind::Hub,
    };
    Ok(Some(Found { id: String::new(), name: format!("NZXT {name}"), kind, driver: Box::new(Nzxt { device, zones, ports }) }))
}

impl Driver for Nzxt {
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(33)
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        let mut channels: Vec<(u8, Vec<u8>)> = vec![];
        for ((channel, ..), colors) in self.ports.iter().zip(colors) {
            if channels.last().is_none_or(|c| c.0 != *channel) {
                channels.push((*channel, vec![]));
            }
            channels.last_mut().unwrap().1.extend(colors.iter().flat_map(|c| [c.1, c.0, c.2]));
        }
        for (channel, bytes) in channels {
            for (group, part) in bytes.chunks(60).enumerate() {
                let mut p = [0; 64];
                p[..3].copy_from_slice(&[0x22, 0x10 | group as u8, 1 << channel]);
                p[4..4 + part.len()].copy_from_slice(part);
                text(self.device.write(&p))?;
            }
            let mut apply = [0; 64];
            apply[..16].copy_from_slice(&[0x22, 0xa0, 1 << channel, 0, 1, 0, 0, 0x28, 0, 0, 0x80, 0, 0x32, 0, 0, 1]);
            text(self.device.write(&apply))?;
        }
        Ok(())
    }
}
