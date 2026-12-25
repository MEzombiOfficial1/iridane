use super::text;
use crate::device::{Driver, Found, Kind, Outcome, Rgb, Zone};
use crate::http;
use serde_json::Value;
use std::net::{ToSocketAddrs, UdpSocket};
use std::time::Duration;

const PORT: u16 = 21324;
const PACKET: usize = 489;

struct Wled {
    socket: UdpSocket,
    leds: usize,
    seconds: u8,
}

pub fn open(address: &str) -> Outcome<Found> {
    let host = address.trim().trim_start_matches("http://").trim_end_matches('/');
    let info: Value = text(serde_json::from_slice(&http::local(host, 80, "/json/info")?))?;
    let leds = info["leds"]["count"].as_u64().filter(|n| (1..=4096).contains(n)).ok_or("this is not a WLED device")? as usize;
    let target = text((host, PORT).to_socket_addrs())?.find(|a| a.is_ipv4()).ok_or("address not found")?;
    let socket = text(UdpSocket::bind("0.0.0.0:0"))?;
    text(socket.connect(target))?;
    Ok(Found { id: format!("wled:{host}"), name: info["name"].as_str().unwrap_or("WLED").into(), kind: Kind::Strip, driver: Box::new(Wled { socket, leds, seconds: 5 }) })
}

impl Driver for Wled {
    fn zones(&self) -> Vec<Zone> {
        vec![Zone::fixed("Strip", self.leds, crate::device::Shape::Line)]
    }

    fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
        for (index, part) in colors[0].chunks(PACKET).enumerate() {
            let [high, low] = ((index * PACKET) as u16).to_be_bytes();
            let mut p = vec![4, self.seconds, high, low];
            p.extend(part.iter().flat_map(|c| [c.0, c.1, c.2]));
            text(self.socket.send(&p))?;
        }
        Ok(())
    }

    fn hold(&mut self, on: bool) {
        self.seconds = if on { 255 } else { 5 };
    }

    fn gap(&self) -> Duration {
        Duration::from_millis(20)
    }
}
