use lights::update;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

const FIRST: Duration = Duration::from_secs(5);
const EVERY: Duration = Duration::from_secs(5 * 60);
const NUDGE: Duration = Duration::from_secs(60);
const DETACHED: u32 = 0x8 | 0x200;

#[derive(Clone, Default)]
pub enum Fresh {
    #[default]
    Idle,
    Unsupported,
    Checking,
    Current,
    Loading(String, f32),
    Ready(String, PathBuf),
    Failed,
}

#[derive(Default)]
pub struct Updates {
    state: Mutex<Fresh>,
    asked: Mutex<bool>,
    bell: Condvar,
    checked: Mutex<Option<Instant>>,
}

impl Fresh {
    pub fn text(&self) -> String {
        match self {
            Self::Idle => format!("Iridane {}", env!("CARGO_PKG_VERSION")),
            Self::Unsupported => "Not installed".into(),
            Self::Checking => "Checking for updates".into(),
            Self::Current => "Up to date".into(),
            Self::Loading(version, part) => format!("Downloading {version}, {:.0}%", part * 100.),
            Self::Ready(version, _) => format!("{version} is ready"),
            Self::Failed => "Could not check".into(),
        }
    }
}

pub fn launch(installer: &Path, silent: bool) -> std::io::Result<()> {
    let mut command = std::process::Command::new(installer);
    command.arg("--update");
    if silent {
        command.arg("--silent");
    }
    command.creation_flags(DETACHED).spawn().map(drop)
}

impl Updates {
    pub fn state(&self) -> Fresh {
        self.state.lock().unwrap().clone()
    }

    pub fn ask(&self) {
        *self.asked.lock().unwrap() = true;
        self.bell.notify_all();
    }

    pub fn nudge(&self) {
        if self.checked.lock().unwrap().is_some_and(|at| at.elapsed() > NUDGE) {
            self.ask();
        }
    }

    fn check(&self, wake: &impl Fn()) {
        let set = |fresh: Fresh| {
            *self.state.lock().unwrap() = fresh;
            wake();
        };
        if matches!(self.state(), Fresh::Ready(..)) {
            return;
        }
        if !update::supported() {
            return set(Fresh::Unsupported);
        }
        *self.checked.lock().unwrap() = Some(Instant::now());
        set(Fresh::Checking);
        let found = match update::check() {
            Ok(Some(found)) => found,
            Ok(None) => return set(Fresh::Current),
            Err(_) => return set(Fresh::Failed),
        };
        let mut shown = 0.;
        set(Fresh::Loading(found.version.clone(), shown));
        let file = found.download(|part| {
            if part >= shown + 0.02 {
                shown = part;
                set(Fresh::Loading(found.version.clone(), part));
            }
        });
        set(file.map_or(Fresh::Failed, |file| Fresh::Ready(found.version.clone(), file)));
    }

    pub fn run(&self, wanted: impl Fn() -> bool, wake: impl Fn()) {
        let mut wait = FIRST;
        loop {
            let held = self.asked.lock().unwrap();
            let (mut held, _) = self.bell.wait_timeout_while(held, wait, |asked| !*asked).unwrap();
            let asked = std::mem::take(&mut *held);
            drop(held);
            wait = EVERY;
            if asked || wanted() {
                self.check(&wake);
            }
        }
    }
}
