use super::{name, text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};

const VENDOR: u16 = 0x0b05;
const BOARDS: [u16; 5] = [0x18f3, 0x1939, 0x19af, 0x1aa6, 0x1bed];
const HUBS: [u16; 4] = [0x1867, 0x1872, 0x18a3, 0x18a5];
const PACKET: usize = 20;
const DIRECT: u8 = 0xff;

struct Aura {
    device: HidDevice,
    zones: Vec<Zone>,
    channels: Vec<u8>,
    effects: Vec<u8>,
    ready: bool,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == VENDOR && (BOARDS.contains(&info.product_id()) || HUBS.contains(&info.product_id())) && (info.product_id() != 0x19af || info.usage_page() == 0xff72)
}

fn packet(bytes: &[u8]) -> [u8; 65] {
    let mut p = [0; 65];
    p[0] = 0xec;
    p[1..=bytes.len()].copy_from_slice(bytes);
    p
}

fn ask(device: &HidDevice, bytes: &[u8]) -> Outcome<[u8; 65]> {
    let mut reply = [0; 65];
    while text(device.read_timeout(&mut reply, 5))? > 0 {}
    text(device.write(&packet(bytes)))?;
    text(device.read_timeout(&mut reply, 500))?;
    Ok(reply)
}

fn direct(channel: u8, colors: &[Rgb]) -> Vec<[u8; 65]> {
    let count = colors.chunks(PACKET).len();
    colors
        .chunks(PACKET)
        .enumerate()
        .map(|(index, part)| {
            let start = index * PACKET;
            let command = channel | if start > 255 { 0x10 } else { 0 } | if index + 1 == count { 0x80 } else { 0 };
            let mut p = packet(&[0x40, command, start as u8, part.len() as u8]);
            for (slot, c) in p[5..].chunks_exact_mut(3).zip(part) {
                slot.copy_from_slice(&[c.0, c.1, c.2]);
            }
            p
        })
        .collect()
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let board = BOARDS.contains(&info.product_id());
    let reply = ask(&device, &[0xb0])?;
    if reply[1] != 0x30 {
        return Err("no configuration table".into());
    }
    let table = &reply[4..64];
    let headers = (table[0x02] as usize).min(8);
    let onboard = if board { table[0x1b] as usize } else { 0 };
    let (mut zones, mut channels, mut effects) = (vec![], vec![], vec![]);
    if onboard > 0 {
        zones.push(Zone::fixed("Board", onboard, Shape::Line));
        channels.push(4);
        effects.push(0);
    }
    for n in 0..headers {
        zones.push(Zone::header(format!("ARGB {}", n + 1), 120));
        channels.push(n as u8);
        effects.push(effects.len() as u8);
    }
    if zones.is_empty() {
        return Ok(None);
    }
    let label = if board { "ASUS Aura".into() } else { name(&info, "ASUS Aura") };
    Ok(Some(Found { id: String::new(), name: label, kind: if board { Kind::Board } else { Kind::Hub }, driver: Box::new(Aura { device, zones, channels, effects, ready: false }) }))
}

impl Driver for Aura {
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        if !self.ready {
            text(self.device.write(&packet(&[0x52, 0x53, 0, 1])))?;
            std::thread::sleep(std::time::Duration::from_millis(50));
            for channel in &self.effects {
                text(self.device.write(&packet(&[0x35, *channel, 0, 0, DIRECT])))?;
            }
            self.ready = true;
        }
        for (channel, colors) in self.channels.iter().zip(colors) {
            for p in direct(*channel, colors) {
                text(self.device.write(&p))?;
            }
        }
        Ok(())
    }
}

#[test]
fn only_the_last_packet_applies() {
    let sent = direct(1, &[Rgb(9, 8, 7); 45]);
    assert_eq!(sent.iter().map(|p| (p[2], p[3], p[4])).collect::<Vec<_>>(), [(1, 0, 20), (1, 20, 20), (0x81, 40, 5)]);
    assert_eq!(&sent[2][5..8], &[9, 8, 7]);
    assert_eq!(sent[2][20], 0);
}
