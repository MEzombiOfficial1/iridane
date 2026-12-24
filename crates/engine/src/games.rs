use crate::config::Games;
use crate::device::Outcome;
use crate::http;
use crate::system;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub const PORT: u16 = 47831;
const LARGEST: usize = 1 << 20;
const FILE: &str = "gamestate_integration_iridane.cfg";

#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub health: f32,
    pub alive: bool,
    pub flash: f32,
    pub burning: f32,
    pub triumph: f32,
    pub bomb: Option<f32>,
}

impl Default for Match {
    fn default() -> Self {
        Self { health: 1., alive: true, flash: 0., burning: 0., triumph: 0., bomb: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub state: Match,
    pub planted: bool,
    pub score: i64,
}

pub fn valve(json: &Value) -> Option<Report> {
    if json["provider"]["appid"] == 570 {
        let hero = &json["hero"];
        let health = hero["health_percent"].as_f64()? as f32 / 100.;
        let kills = json["player"]["kills"].as_i64().unwrap_or(0);
        return Some(Report { state: Match { health, alive: hero["alive"].as_bool().unwrap_or(true), ..Default::default() }, planted: false, score: kills });
    }
    let player = &json["player"];
    if player["activity"] == "menu" {
        return None;
    }
    let state = &player["state"];
    let health = state["health"].as_f64()? as f32 / 100.;
    let part = |name: &str| state[name].as_f64().unwrap_or(0.) as f32 / 255.;
    Some(Report {
        state: Match { health, alive: health > 0., flash: part("flashed"), burning: part("burning"), triumph: 0., bomb: None },
        planted: json["round"]["bomb"] == "planted",
        score: state["round_kills"].as_i64().unwrap_or(0),
    })
}

pub fn league(json: &Value) -> Option<Report> {
    let stats = &json["activePlayer"]["championStats"];
    let most = stats["maxHealth"].as_f64().filter(|m| *m > 0.)?;
    let health = (stats["currentHealth"].as_f64()? / most) as f32;
    let me = json["activePlayer"]["riotId"].as_str().or(json["activePlayer"]["summonerName"].as_str());
    let kills = json["allPlayers"].as_array().and_then(|all| all.iter().find(|p| p["riotId"].as_str() == me || p["summonerName"].as_str() == me)).and_then(|p| p["scores"]["kills"].as_i64());
    Some(Report { state: Match { health, alive: health > 0., ..Default::default() }, planted: false, score: kills.unwrap_or(0) })
}

fn body(stream: &mut TcpStream) -> Option<Vec<u8>> {
    stream.set_read_timeout(Some(Duration::from_millis(800))).ok()?;
    let (mut data, mut part) = (vec![], [0; 8192]);
    loop {
        if let Some(split) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&data[..split]).to_lowercase();
            let size: usize = head.lines().find_map(|l| l.strip_prefix("content-length:"))?.trim().parse().ok()?;
            if size > LARGEST {
                return None;
            }
            while data.len() < split + 4 + size {
                match stream.read(&mut part) {
                    Ok(count) if count > 0 => data.extend(&part[..count]),
                    _ => return None,
                }
            }
            return Some(data[split + 4..split + 4 + size].to_vec());
        }
        match stream.read(&mut part) {
            Ok(count) if count > 0 && data.len() < LARGEST => data.extend(&part[..count]),
            _ => return None,
        }
    }
}

pub fn receive(token: String, reports: Sender<Option<Report>>) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else { return };
        for mut stream in listener.incoming().flatten() {
            let json = body(&mut stream).and_then(|data| serde_json::from_slice::<Value>(&data).ok());
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            if let Some(json) = json.filter(|j| j["auth"]["token"] == token) {
                if reports.send(valve(&json)).is_err() {
                    return;
                }
            }
        }
    });
}

pub fn poll_league() -> Option<Report> {
    let data = http::secure("127.0.0.1", 2999, "/liveclientdata/allgamedata", true, |_| true).ok()?;
    league(&serde_json::from_slice(&data).ok()?)
}

#[derive(Default)]
pub struct Story {
    last: Option<(Report, Instant)>,
    planted: Option<Instant>,
    triumph: Option<Instant>,
}

impl Story {
    pub fn tell(&mut self, report: Option<Report>) {
        let Some(report) = report else {
            *self = Self::default();
            return;
        };
        match (&self.planted, report.planted) {
            (None, true) => self.planted = Some(Instant::now()),
            (_, false) => self.planted = None,
            _ => {}
        }
        if self.last.as_ref().is_some_and(|(last, _)| report.score > last.score) {
            self.triumph = Some(Instant::now());
        }
        self.last = Some((report, Instant::now()));
    }

    pub fn now(&self) -> Option<Match> {
        let (report, at) = self.last.as_ref()?;
        if at.elapsed() > Duration::from_secs(35) {
            return None;
        }
        let mut state = report.state.clone();
        state.triumph = self.triumph.map_or(0., |t| (1. - t.elapsed().as_secs_f32() / 0.9).max(0.));
        state.bomb = self.planted.map(|t| (1. - t.elapsed().as_secs_f32() / 40.).max(0.));
        Some(state)
    }
}

fn libraries() -> Vec<PathBuf> {
    let Some(steam) = system::steam() else { return vec![] };
    let listing = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut folders: Vec<PathBuf> = paths(&listing).into_iter().map(PathBuf::from).collect();
    folders.push(steam);
    folders
}

fn paths(listing: &str) -> Vec<String> {
    listing.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")).map(|l| l.trim().trim_matches('"').replace("\\\\", "\\")).collect()
}

fn setting(token: &str, data: &str) -> String {
    format!(
        "\"Iridane\"\n{{\n  \"uri\" \"http://127.0.0.1:{PORT}\"\n  \"timeout\" \"2.0\"\n  \"buffer\" \"0.05\"\n  \"throttle\" \"0.05\"\n  \"heartbeat\" \"10.0\"\n  \"auth\"\n  {{\n    \"token\" \"{token}\"\n  }}\n  \"data\"\n  {{\n{data}  }}\n}}\n"
    )
}

fn lines(names: &[&str]) -> String {
    names.iter().map(|n| format!("    \"{n}\" \"1\"\n")).collect()
}

fn place(folder: &str, inner: &str, on: bool, text: &str) -> Outcome<bool> {
    let mut found = false;
    for library in libraries() {
        let root = library.join("steamapps/common").join(folder);
        let parent = root.join(inner);
        if !root.exists() || !parent.parent().is_some_and(|p| p.exists()) {
            continue;
        }
        found = true;
        let file = parent.join(FILE);
        let result = match on {
            true => std::fs::create_dir_all(&parent).and_then(|_| std::fs::write(&file, text)),
            false if file.exists() => std::fs::remove_file(&file),
            false => Ok(()),
        };
        result.map_err(|e| e.to_string())?;
    }
    Ok(found)
}

pub fn connect(games: &Games, token: &str) -> Outcome<[bool; 2]> {
    let shooter = setting(token, &lines(&["provider", "round", "player_id", "player_state"]));
    let arena = setting(token, &lines(&["provider", "player", "hero"]));
    Ok([
        place("Counter-Strike Global Offensive", "game/csgo/cfg", games.counter_strike, &shooter)?,
        place("dota 2 beta", "game/dota/cfg/gamestate_integration", games.dota, &arena)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counter_strike_reports_are_read() {
        let data = json!({"provider": {"appid": 730}, "round": {"bomb": "planted"}, "player": {"activity": "playing", "state": {"health": 40, "flashed": 255, "burning": 0, "round_kills": 2}}});
        let report = valve(&data).unwrap();
        assert_eq!((report.state.health, report.state.flash, report.planted, report.score), (0.4, 1., true, 2));
        assert_eq!(valve(&json!({"player": {"activity": "menu"}})), None);
    }

    #[test]
    fn dota_and_league_reports_are_read() {
        let dota = valve(&json!({"provider": {"appid": 570}, "hero": {"health_percent": 75, "alive": true}, "player": {"kills": 4}})).unwrap();
        assert_eq!((dota.state.health, dota.score), (0.75, 4));
        let league = league(&json!({"activePlayer": {"riotId": "a#1", "championStats": {"currentHealth": 300., "maxHealth": 600.}}, "allPlayers": [{"riotId": "a#1", "scores": {"kills": 3}}]})).unwrap();
        assert_eq!((league.state.health, league.score), (0.5, 3));
    }

    #[test]
    fn a_kill_flashes_and_a_menu_clears() {
        let mut story = Story::default();
        let report = |score| Some(Report { state: Match::default(), planted: true, score });
        story.tell(report(0));
        assert_eq!(story.now().unwrap().triumph, 0.);
        story.tell(report(1));
        assert!(story.now().unwrap().triumph > 0.9 && story.now().unwrap().bomb.unwrap() > 0.9);
        story.tell(None);
        assert_eq!(story.now(), None);
    }

    #[test]
    fn steam_folders_are_found() {
        assert_eq!(paths("\"0\"\n{\n\t\"path\"\t\t\"C:\\\\Games\\\\Steam\"\n}"), [r"C:\Games\Steam"]);
    }
}
