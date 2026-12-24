use super::text;
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const VERSION: u32 = 3;
const COUNT: u32 = 0;
const DATA: u32 = 1;
const PROTOCOL: u32 = 40;
const CLIENT: u32 = 50;
const LEDS: u32 = 1050;
const CUSTOM: u32 = 1100;
const LARGEST: usize = 8 << 20;

struct Link {
    stream: TcpStream,
}

struct Remote {
    link: Link,
    index: u32,
    zones: Vec<Zone>,
    ready: bool,
}

impl Link {
    fn open(address: &str) -> Outcome<Self> {
        let target = text(address.to_socket_addrs())?.next().ok_or("address not found")?;
        let stream = text(TcpStream::connect_timeout(&target, Duration::from_millis(700)))?;
        text(stream.set_read_timeout(Some(Duration::from_secs(2))))?;
        text(stream.set_write_timeout(Some(Duration::from_secs(2))))?;
        text(stream.set_nodelay(true))?;
        let mut link = Self { stream };
        link.send(0, PROTOCOL, &VERSION.to_le_bytes())?;
        link.receive(PROTOCOL)?;
        link.send(0, CLIENT, b"Iridane\0")?;
        Ok(link)
    }

    fn send(&mut self, device: u32, command: u32, data: &[u8]) -> Outcome {
        let mut p = b"ORGB".to_vec();
        for value in [device, command, data.len() as u32] {
            p.extend(value.to_le_bytes());
        }
        p.extend(data);
        text(self.stream.write_all(&p))
    }

    fn receive(&mut self, command: u32) -> Outcome<Vec<u8>> {
        loop {
            let mut head = [0; 16];
            text(self.stream.read_exact(&mut head))?;
            let field = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
            let size = field(12) as usize;
            if &head[..4] != b"ORGB" || size > LARGEST {
                return Err("unexpected reply".into());
            }
            let mut data = vec![0; size];
            text(self.stream.read_exact(&mut data))?;
            if field(8) == command {
                return Ok(data);
            }
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Outcome<&'a [u8]> {
        if count > self.0.len() {
            return Err("the device description is cut short".into());
        }
        let (part, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(part)
    }

    fn short(&mut self) -> Outcome<usize> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    }

    fn long(&mut self) -> Outcome<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }

    fn string(&mut self) -> Outcome<String> {
        let size = self.short()?;
        Ok(String::from_utf8_lossy(self.take(size)?).trim_end_matches('\0').to_string())
    }
}

struct Description {
    name: String,
    location: String,
    kind: Kind,
    zones: Vec<Zone>,
}

fn describe(data: &[u8]) -> Outcome<Description> {
    let mut r = Reader(data);
    r.long()?;
    let kind = match r.long()? {
        0 => Kind::Board,
        1 => Kind::Memory,
        2 => Kind::Graphics,
        3 => Kind::Cooler,
        4 => Kind::Strip,
        5 => Kind::Keyboard,
        6 => Kind::Mouse,
        7 => Kind::Pad,
        8 | 9 => Kind::Headset,
        _ => Kind::Other,
    };
    let name = r.string()?;
    for _ in 0..4 {
        r.string()?;
    }
    let location = r.string()?;
    let modes = r.short()?;
    r.long()?;
    for _ in 0..modes {
        r.string()?;
        r.take(48)?;
        let colors = r.short()?;
        r.take(colors * 4)?;
    }
    let mut zones = vec![];
    for _ in 0..r.short()? {
        let label = r.string()?;
        r.take(12)?;
        let leds = r.long()? as usize;
        let matrix = r.short()?;
        let mut map = Reader(r.take(matrix)?);
        let shape = if matrix >= 8 {
            let (rows, columns) = (map.long()? as usize, map.long()? as usize);
            let mut places = vec![[0.5; 2]; leds.min(LARGEST)];
            for y in 0..rows {
                for x in 0..columns {
                    if let Some(place) = places.get_mut(map.long()? as usize) {
                        *place = [x as f32 / (columns.max(2) - 1) as f32, y as f32 / (rows.max(2) - 1) as f32];
                    }
                }
            }
            Shape::Map(places)
        } else {
            Shape::Line
        };
        zones.push(Zone::fixed(label, leds, shape));
    }
    Ok(Description { name, location, kind, zones })
}

fn product(location: &str) -> Option<(u16, u16)> {
    let lower = location.to_lowercase();
    let part = |key: &str| lower.split_once(key).and_then(|(_, rest)| rest.get(..4)).and_then(|hex| u16::from_str_radix(hex, 16).ok());
    Some((part("vid_")?, part("pid_")?))
}

pub fn open(address: &str, taken: &HashSet<(u16, u16)>, skip: &HashSet<String>) -> Outcome<Vec<Found>> {
    let mut link = Link::open(address)?;
    link.send(0, COUNT, &[])?;
    let reply = link.receive(COUNT)?;
    let count = reply.first_chunk().map_or(0, |b| u32::from_le_bytes(*b)).min(256);
    let mut found = vec![];
    for index in 0..count {
        link.send(index, DATA, &VERSION.to_le_bytes())?;
        let Description { name, location, kind, zones } = describe(&link.receive(DATA)?)?;
        let id = format!("openrgb:{index}:{name}");
        if zones.iter().all(|z| z.leds == 0) || product(&location).is_some_and(|p| taken.contains(&p)) || skip.contains(&id) {
            continue;
        }
        let remote = Remote { link: Link::open(address)?, index, zones, ready: false };
        found.push(Found { id, name, kind, driver: Box::new(remote) });
    }
    Ok(found)
}

impl Driver for Remote {
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        if !self.ready {
            self.link.send(self.index, CUSTOM, &[])?;
            self.ready = true;
        }
        let count = colors.iter().map(Vec::len).sum::<usize>();
        let mut data = ((count * 4 + 6) as u32).to_le_bytes().to_vec();
        data.extend((count as u16).to_le_bytes());
        data.extend(colors.iter().flatten().flat_map(|c| [c.0, c.1, c.2, 0]));
        self.link.send(self.index, LEDS, &data)
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(33)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(out: &mut Vec<u8>, text: &str) {
        out.extend((text.len() as u16 + 1).to_le_bytes());
        out.extend(text.as_bytes());
        out.push(0);
    }

    #[test]
    fn a_description_is_understood() {
        let mut d = vec![0; 4];
        d.extend(1u32.to_le_bytes());
        for text in ["Fury", "Kingston", "RAM", "1", "2", "I2C: 0x61"] {
            string(&mut d, text);
        }
        d.extend(1u16.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        string(&mut d, "Direct");
        d.extend([0; 48]);
        d.extend(1u16.to_le_bytes());
        d.extend([0; 4]);
        d.extend(1u16.to_le_bytes());
        string(&mut d, "Stick");
        d.extend([0; 12]);
        d.extend(12u32.to_le_bytes());
        d.extend(0u16.to_le_bytes());
        let found = describe(&d).unwrap();
        assert_eq!((found.name.as_str(), found.location.as_str(), found.kind), ("Fury", "I2C: 0x61", Kind::Memory));
        assert_eq!(found.zones, [Zone::fixed("Stick", 12, Shape::Line)]);
        assert!(describe(&d[..d.len() - 9]).is_err());
    }

    #[test]
    fn usb_locations_name_their_product() {
        assert_eq!(product(r"HID: \\?\HID#VID_1462&PID_7C56#7"), Some((0x1462, 0x7c56)));
        assert_eq!(product("I2C: address 0x61"), None);
    }
}
