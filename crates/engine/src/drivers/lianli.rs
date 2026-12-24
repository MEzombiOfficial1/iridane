use super::{text, Candidate};
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Zone};
use hidapi::{DeviceInfo, HidDevice};
use std::time::{Duration, Instant};

const PRODUCTS: [(u16, &str); 3] = [(0xa103, "Uni Hub SL V2"), (0xa104, "Uni Hub AL V2"), (0xa105, "Uni Hub SL V2")];
const PER_FAN: usize = 16;
const FANS: usize = 6;
const POWER: u32 = 460;

struct LianLi {
    device: HidDevice,
    last: Vec<Vec<Rgb>>,
    fresh: Option<Instant>,
}

pub fn matches(info: &DeviceInfo) -> bool {
    info.vendor_id() == 0x0cf2 && PRODUCTS.iter().any(|p| p.0 == info.product_id()) && info.usage_page() == 0xff72
}

pub fn open(candidate: Candidate) -> Outcome<Option<Found>> {
    let Candidate { device, info } = candidate;
    let Some(&(_, name)) = PRODUCTS.iter().find(|p| p.0 == info.product_id()) else { return Ok(None) };
    Ok(Some(Found { id: String::new(), name: format!("Lian Li {name}"), kind: Kind::Hub, driver: Box::new(LianLi { device, last: vec![], fresh: None }) }))
}

fn safe(color: Rgb) -> Rgb {
    let sum = color.0 as u32 + color.1 as u32 + color.2 as u32;
    if sum > POWER { color.scale(POWER as f32 / sum as f32) } else { color }
}

impl LianLi {
    fn send(&self, bytes: &[u8]) -> Outcome {
        let mut p = [0; 353];
        p[0] = 0xe0;
        p[1..=bytes.len()].copy_from_slice(bytes);
        text(self.device.write(&p))?;
        std::thread::sleep(Duration::from_millis(5));
        Ok(())
    }
}

impl Driver for LianLi {
    fn zones(&self) -> Vec<Zone> {
        (1..=4).map(|n| Zone::header(format!("Port {n}"), PER_FAN * FANS)).collect()
    }

    fn fills(&self) -> bool {
        false
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(66)
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        if self.fresh.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
            self.last.clear();
            self.fresh = Some(Instant::now());
        }
        for (channel, colors) in colors.iter().enumerate() {
            if self.last.get(channel) == Some(colors) {
                continue;
            }
            let fans = colors.len().div_ceil(PER_FAN).clamp(1, FANS) as u8;
            let channel = channel as u8;
            self.send(&[0x10, 0x60, (channel << 4) + fans])?;
            let mut data = vec![0x30 + channel];
            data.extend(colors.iter().map(|c| safe(*c)).flat_map(|c| [c.0, c.2, c.1]));
            self.send(&data)?;
            self.send(&[0x10 + channel, 1, 2, 0, 0])?;
        }
        self.last = colors.to_vec();
        Ok(())
    }
}

#[test]
fn bright_colors_stay_inside_the_power_limit() {
    let c = safe(Rgb::WHITE);
    assert!(c.0 as u32 * 3 <= POWER + 3 && c.0 > 150);
    assert_eq!(safe(Rgb(255, 0, 100)), Rgb(255, 0, 100));
}
