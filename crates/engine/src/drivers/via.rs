use super::{name, text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::Duration;

const SET: u8 = 0x07;
const GET: u8 = 0x08;
const BRIGHTNESS: u8 = 1;
const EFFECT: u8 = 2;
const COLOR: u8 = 4;
const MODERN: u16 = 12;

struct Via {
    device: HidDevice,
    channel: u8,
    before: [[u8; 2]; 3],
    solid: bool,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.usage_page() == 0xff60 && info.usage() == 0x61
}

fn send(device: &HidDevice, bytes: &[u8]) -> Outcome<[u8; 32]> {
    let mut p = [0; 33];
    p[1..=bytes.len()].copy_from_slice(bytes);
    text(device.write(&p))?;
    let mut reply = [0; 32];
    match text(device.read_timeout(&mut reply, 200))? {
        0 => Err("no reply".into()),
        _ => Ok(reply),
    }
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let version = send(&device, &[1])?;
    if u16::from_be_bytes([version[1], version[2]]) < MODERN {
        return Ok(None);
    }
    for channel in [3, 2] {
        let state = [BRIGHTNESS, EFFECT, COLOR].map(|value| send(&device, &[GET, channel, value]));
        if state.iter().all(|r| r.as_ref().is_ok_and(|r| r[0] == GET)) {
            let before = state.map(|r| r.map_or([0; 2], |r| [r[3], r[4]]));
            let driver = Via { device, channel, before, solid: false };
            return Ok(Some(Found { id: String::new(), name: name(&info, "Keyboard"), kind: Kind::Keyboard, driver: Box::new(driver) }));
        }
    }
    Ok(None)
}

impl Driver for Via {
    fn zones(&self) -> Vec<Zone> {
        vec![Zone::fixed("Keys", 1, Shape::Line)]
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(33)
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        let color = colors.first().and_then(|z| z.first()).copied().unwrap_or_default();
        if !self.solid {
            send(&self.device, &[SET, self.channel, EFFECT, 1])?;
            self.solid = true;
        }
        let [h, s, v] = color.to_hsv().map(|x| (x * 255.).round() as u8);
        send(&self.device, &[SET, self.channel, COLOR, h, s])?;
        send(&self.device, &[SET, self.channel, BRIGHTNESS, v]).map(drop)
    }

    fn release(&mut self) {
        for (value, [a, b]) in [BRIGHTNESS, EFFECT, COLOR].into_iter().zip(self.before) {
            let _ = send(&self.device, &[SET, self.channel, value, a, b]);
        }
        self.solid = false;
    }
}
