use super::{name, text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::collections::HashMap;
use std::time::Duration;

const PAGE: u32 = 0x59;
const ATTRIBUTES: u32 = 0x02;
const LAMP_REQUEST: u32 = 0x20;
const LAMP_REPLY: u32 = 0x22;
const UPDATE: u32 = 0x50;
const CONTROL: u32 = 0x70;
const MOST: usize = 2000;

struct Lamps {
    device: HidDevice,
    update: u8,
    control: u8,
    places: Vec<[f32; 2]>,
    gap: Duration,
    ready: bool,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.usage_page() as u32 == PAGE && info.usage() == 1
}

fn reports(descriptor: &[u8]) -> HashMap<u32, u8> {
    let mut found = HashMap::new();
    let (mut page, mut local, mut at) = (0u32, vec![], 0);
    let mut open: Vec<u32> = vec![];
    while at < descriptor.len() {
        let head = descriptor[at];
        let size = [0, 1, 2, 4][(head & 3) as usize];
        let value = descriptor.get(at + 1..at + 1 + size).unwrap_or(&[]).iter().rev().fold(0u32, |v, b| v << 8 | *b as u32);
        at += 1 + size;
        match head & 0xfc {
            0x04 => page = value,
            0x08 => local.push(if size == 4 { value } else { page << 16 | value }),
            0x84 => {
                if let Some(usage) = open.iter().rev().find(|u| *u >> 16 == PAGE && **u & 0xffff != 1) {
                    found.entry(usage & 0xffff).or_insert(value as u8);
                }
            }
            0xa0 => {
                open.push(local.first().copied().unwrap_or(0));
                local.clear();
            }
            0xc0 => {
                open.pop();
                local.clear();
            }
            0x80 | 0x90 | 0xb0 => local.clear(),
            _ => {}
        }
    }
    found
}

fn feature(device: &HidDevice, id: u8) -> Outcome<[u8; 64]> {
    let mut data = [0; 64];
    data[0] = id;
    text(device.get_feature_report(&mut data))?;
    Ok(data)
}

fn long(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let mut descriptor = [0; hidapi::MAX_REPORT_DESCRIPTOR_SIZE];
    let size = text(device.get_report_descriptor(&mut descriptor))?;
    let ids = reports(&descriptor[..size]);
    let id = |usage: u32| ids.get(&usage).copied().ok_or_else(|| format!("lighting report {usage:#x} is missing"));
    let (request, reply, update, control) = (id(LAMP_REQUEST)?, id(LAMP_REPLY)?, id(UPDATE)?, id(CONTROL)?);
    let all = feature(&device, id(ATTRIBUTES)?)?;
    let count = u16::from_le_bytes([all[1], all[2]]) as usize;
    if !(1..=MOST).contains(&count) {
        return Ok(None);
    }
    let (wide, high, deep) = (long(&all, 3).max(1) as f32, long(&all, 7).max(1) as f32, long(&all, 11).max(1) as f32);
    let kind = match long(&all, 15) {
        1 => Kind::Keyboard,
        2 => Kind::Mouse,
        7 => Kind::Board,
        _ => Kind::Other,
    };
    let gap = Duration::from_micros(long(&all, 19) as u64).clamp(Duration::from_millis(16), Duration::from_millis(200));
    text(device.send_feature_report(&[request, 0, 0]))?;
    let mut places = vec![[0.5; 2]; count];
    for _ in 0..count {
        let lamp = feature(&device, reply)?;
        let at = u16::from_le_bytes([lamp[1], lamp[2]]) as usize;
        let (x, y, z) = (long(&lamp, 3) as f32 / wide, long(&lamp, 7) as f32 / high, long(&lamp, 11) as f32 / deep);
        if let Some(place) = places.get_mut(at) {
            *place = [x.clamp(0., 1.), if deep > high * 2. { z } else { y }.clamp(0., 1.)];
        }
    }
    let label = name(&info, "Dynamic Lighting device");
    Ok(Some(Found { id: String::new(), name: label, kind, driver: Box::new(Lamps { device, update, control, places, gap, ready: false }) }))
}

fn batch(id: u8, first: usize, colors: &[Rgb], last: bool) -> [u8; 51] {
    let mut p = [0; 51];
    p[..3].copy_from_slice(&[id, colors.len() as u8, last as u8]);
    for (i, c) in colors.iter().enumerate() {
        p[3 + i * 2..5 + i * 2].copy_from_slice(&((first + i) as u16).to_le_bytes());
        p[19 + i * 4..23 + i * 4].copy_from_slice(&[c.0, c.1, c.2, 255]);
    }
    p
}

impl Driver for Lamps {
    fn zones(&self) -> Vec<Zone> {
        vec![Zone::fixed("Lights", self.places.len(), Shape::Map(self.places.clone()))]
    }

    fn gap(&self) -> Duration {
        self.gap
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        if !self.ready {
            text(self.device.send_feature_report(&[self.control, 0]))?;
            self.ready = true;
        }
        let groups = colors[0].len().div_ceil(8);
        for (index, part) in colors[0].chunks(8).enumerate() {
            text(self.device.send_feature_report(&batch(self.update, index * 8, part, index + 1 == groups)))?;
        }
        Ok(())
    }

    fn release(&mut self) {
        let _ = self.device.send_feature_report(&[self.control, 1]);
        self.ready = false;
    }
}

#[test]
fn report_numbers_come_from_the_descriptor() {
    let descriptor = [
        0x05, 0x59, 0x09, 0x01, 0xa1, 0x01, 0x85, 0x01, 0x09, 0x02, 0xa1, 0x02, 0x09, 0x03, 0xb1, 0x03, 0xc0, 0x09, 0x20, 0xa1, 0x02, 0x85, 0x05, 0x09, 0x21, 0xb1, 0x02, 0xc0, 0x09, 0x70, 0xa1, 0x02, 0x85, 0x09, 0xc0, 0xc0,
    ];
    let ids = reports(&descriptor);
    assert_eq!((ids.get(&LAMP_REQUEST), ids.get(&CONTROL)), (Some(&5), Some(&9)));
}

#[test]
fn the_last_batch_closes_the_frame() {
    let p = batch(6, 8, &[Rgb(1, 2, 3); 2], true);
    assert_eq!(&p[..7], &[6, 2, 1, 8, 0, 9, 0]);
    assert_eq!(&p[19..27], &[1, 2, 3, 255, 1, 2, 3, 255]);
}
