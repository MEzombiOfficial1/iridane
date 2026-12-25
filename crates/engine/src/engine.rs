use crate::config::Config;
use crate::device::{realign, Driver, Found, Rgb, Zone};
use crate::drivers::{self, openrgb, wled};
use crate::effects::{Effect, Senses};
use crate::games::{self, Match, Report, Story};
use crate::plan::{header, plan, zone_key, Device, Target};
use crate::senses::Sensors;
use crate::system::{self, Load};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;

const REFRESH: Duration = Duration::from_secs(3);
const PATIENCE: u32 = 6;
const FLASH: f64 = 4.;
const BLACKOUT: Duration = Duration::from_millis(2500);

const RIVALS: [(&str, &str); 14] = [
    ("icue.exe", "iCUE"),
    ("lightingservice.exe", "Armoury Crate"),
    ("armourycrate.service.exe", "Armoury Crate"),
    ("msi.centralserver.exe", "MSI Center"),
    ("mysticlight_service.exe", "MSI Center"),
    ("dragoncenter.exe", "Dragon Center"),
    ("rgbfusion.exe", "RGB Fusion"),
    ("gcc.exe", "Gigabyte Control Center"),
    ("signalrgb.exe", "SignalRGB"),
    ("nzxt cam.exe", "NZXT CAM"),
    ("l-connect 3.exe", "L-Connect"),
    ("razer synapse 3.exe", "Razer Synapse"),
    ("razerappengine.exe", "Razer Synapse"),
    ("lghub.exe", "G HUB"),
];

enum Message {
    Config(Box<Config>),
    Found(Vec<Found>, Vec<String>, bool),
    Lost(String),
    Report(Source, Option<Report>),
    Changed,
    Flash(String),
    Rest(bool),
    Gauge(bool),
    Dark(bool, Sender<()>),
    Quit,
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Valve,
    League,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub scanning: bool,
    pub active: usize,
    pub program: String,
    pub game: Option<Match>,
    pub installed: [bool; 2],
    pub rivals: Vec<&'static str>,
    pub problems: Vec<String>,
    pub bridged: bool,
    pub resting: bool,
}

struct Shared {
    senses: Mutex<Senses>,
    devices: Mutex<Arc<Vec<Device>>>,
    status: Mutex<Status>,
    flash: Mutex<Option<(String, f64)>>,
    wake: Box<dyn Fn() + Send + std::marker::Sync>,
}

pub struct Engine {
    sender: Sender<Message>,
    shared: Arc<Shared>,
    begun: Instant,
    thread: Mutex<Option<JoinHandle<()>>>,
    watch: Mutex<Option<isize>>,
}

enum Order {
    Show(Vec<Vec<Rgb>>),
    Renew,
    Dark(Sender<()>),
    Stop { dark: bool },
}

fn signal(until: f64, time: f64) -> Rgb {
    const STEPS: [Rgb; 4] = [Rgb(255, 0, 0), Rgb(0, 255, 0), Rgb(0, 0, 255), Rgb::BLACK];
    STEPS[((time - until + FLASH).max(0.) / FLASH * 8.) as usize % 4]
}

fn padded(colors: &[Rgb], leds: usize) -> Vec<Rgb> {
    let mut whole = colors.to_vec();
    whole.resize(leds.max(colors.len()), Rgb::BLACK);
    whole
}

fn blackout(driver: &mut dyn Driver, zones: &[Zone]) {
    let frame: Vec<Vec<Rgb>> = zones.iter().map(|zone| vec![Rgb::BLACK; zone.leds]).collect();
    let mut left = 2;
    driver.hold(true);
    for _ in 0..PATIENCE {
        left -= driver.write(&frame).is_ok() as u32;
        std::thread::sleep(driver.gap());
        if left == 0 {
            break;
        }
    }
    driver.hold(false);
}

struct Worker {
    mailbox: Arc<(Mutex<Option<Order>>, Condvar)>,
    thread: JoinHandle<()>,
}

impl Worker {
    fn start(id: String, mut driver: Box<dyn Driver>, sender: Sender<Message>) -> Self {
        let mailbox = Arc::new((Mutex::new(None), Condvar::new()));
        let post = mailbox.clone();
        let thread = std::thread::spawn(move || {
            let zones = driver.zones();
            let (mut last, mut sent, mut failures): (Vec<Vec<Rgb>>, _, _) = (vec![], None::<Instant>, 0);
            loop {
                let order = {
                    let (lock, ready) = &*post;
                    let mut held = lock.lock().unwrap();
                    loop {
                        match held.take() {
                            Some(order) => break order,
                            None => held = ready.wait(held).unwrap(),
                        }
                    }
                };
                let frame = match order {
                    Order::Show(frame) => frame,
                    Order::Renew => {
                        driver.release();
                        sent = None;
                        continue;
                    }
                    Order::Dark(_done) => {
                        blackout(&mut *driver, &zones);
                        sent = None;
                        continue;
                    }
                    Order::Stop { dark: true } => break blackout(&mut *driver, &zones),
                    Order::Stop { dark: false } => break driver.release(),
                };
                if frame == last && sent.is_some_and(|t| t.elapsed() < REFRESH) {
                    continue;
                }
                let same = sent.is_some() && last.len() == frame.len() && last.iter().zip(&frame).all(|(a, b)| a.len() == b.len());
                let result = if same || !driver.fills() {
                    driver.write(&frame)
                } else {
                    let whole: Vec<Vec<Rgb>> = frame.iter().zip(&zones).map(|(colors, zone)| padded(colors, zone.leds)).collect();
                    driver.write(&whole)
                };
                match result {
                    Ok(()) => {
                        failures = 0;
                        last = frame;
                        sent = Some(Instant::now());
                        std::thread::sleep(driver.gap());
                    }
                    Err(_) => {
                        failures += 1;
                        sent = None;
                        if failures == PATIENCE {
                            let _ = sender.send(Message::Lost(id));
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(80));
                    }
                }
            }
        });
        Self { mailbox, thread }
    }

    fn post(&self, order: Order) {
        let (lock, ready) = &*self.mailbox;
        let mut held = lock.lock().unwrap();
        if !matches!((&*held, &order), (Some(Order::Stop { .. } | Order::Renew | Order::Dark(_)), Order::Show(_))) {
            *held = Some(order);
            ready.notify_one();
        }
    }
}

struct Runtime {
    config: Config,
    token: String,
    devices: Vec<Device>,
    workers: HashMap<String, Worker>,
    targets: Vec<Target>,
    shared: Arc<Shared>,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    sensors: Sensors,
    senses: Senses,
    load: Load,
    stories: [Story; 2],
    profile: usize,
    program: String,
    process: Option<u32>,
    scanning: bool,
    again: bool,
    gauge: bool,
    dark: bool,
    league: Arc<std::sync::atomic::AtomicBool>,
}

impl Runtime {
    fn scan(&mut self) {
        if self.scanning {
            self.again = true;
            return;
        }
        self.scanning = true;
        self.status(|s| s.scanning = true);
        let taken: HashSet<String> = self.devices.iter().map(|d| d.id.clone()).collect();
        let (config, sender) = (self.config.clone(), self.sender.clone());
        std::thread::spawn(move || {
            let mut problems = vec![];
            let mut found = vec![];
            let mut products = HashSet::new();
            #[cfg(feature = "demo")]
            if std::env::var_os("IRIDANE_DEMO").is_some() {
                let _ = sender.send(Message::Found(drivers::demo::devices(), vec![], false));
                return;
            }
            match drivers::survey(&taken) {
                Ok(survey) => {
                    found = survey.found;
                    problems = survey.problems;
                    products = survey.products;
                }
                Err(e) => problems.push(e),
            }
            let mut bridged = false;
            if config.openrgb.on {
                match openrgb::open(&config.openrgb.address, &products, &taken) {
                    Ok(more) => {
                        bridged = true;
                        found.extend(more);
                    }
                    Err(e) => problems.push(format!("OpenRGB: {e}")),
                }
            }
            for address in config.wled.iter().filter(|a| !taken.contains(&format!("wled:{a}"))) {
                match wled::open(address) {
                    Ok(strip) => found.push(strip),
                    Err(e) => problems.push(format!("{address}: {e}")),
                }
            }
            let _ = sender.send(Message::Found(found, problems, bridged));
        });
    }

    fn status(&self, change: impl FnOnce(&mut Status)) {
        change(&mut self.shared.status.lock().unwrap());
        (self.shared.wake)();
    }

    fn arrange(&mut self) {
        self.targets = plan(&self.config, &self.config.profiles[self.profile], &self.devices);
        let uses = |list: &[Effect]| self.config.on && self.targets.iter().any(|t| list.contains(&t.look.effect));
        self.sensors.need(uses(&[Effect::Screen]), uses(&[Effect::Spectrum, Effect::Beat, Effect::Meter]), &self.config.sync);
        self.sensors.gauge(self.gauge || uses(&[Effect::Graphics, Effect::Heat]));
    }

    fn publish(&mut self) {
        self.devices.sort_by(|a, b| (a.kind as u8, &a.name, &a.id).cmp(&(b.kind as u8, &b.name, &b.id)));
        *self.shared.devices.lock().unwrap() = Arc::new(self.devices.clone());
        self.arrange();
        (self.shared.wake)();
    }

    fn remove(&mut self, id: &str) {
        self.devices.retain(|d| d.id != id);
        if let Some(worker) = self.workers.remove(id) {
            worker.post(Order::Stop { dark: false });
        }
        self.publish();
    }

    fn choose(&mut self) {
        let rule = self.config.rules.iter().find(|r| r.program.eq_ignore_ascii_case(&self.program));
        let wanted = rule.and_then(|r| self.config.profiles.iter().position(|p| p.name == r.profile)).unwrap_or(self.config.active);
        if wanted != self.profile {
            self.profile = wanted;
            self.arrange();
        }
        let program = self.program.clone();
        self.status(|s| {
            s.active = wanted;
            s.program = program;
        });
    }

    fn observe(&mut self) {
        let process = system::focused();
        if process == self.process {
            return;
        }
        self.process = process;
        let programs = system::programs();
        let name = programs.iter().find(|(id, _)| Some(*id) == process).map(|(_, name)| name.clone()).unwrap_or_default();
        let mut rivals: Vec<&str> = RIVALS.iter().filter(|(file, _)| programs.iter().any(|(_, n)| n == file)).map(|(_, label)| *label).collect();
        rivals.dedup();
        let known = self.shared.status.lock().unwrap().rivals.clone();
        if known != rivals {
            if known.iter().any(|name| !rivals.contains(name)) {
                self.workers.values().for_each(|w| w.post(Order::Renew));
            }
            self.status(|s| s.rivals = rivals);
        }
        let league = self.config.games.league && programs.iter().any(|(_, n)| n == "league of legends.exe");
        self.league.store(league, std::sync::atomic::Ordering::Relaxed);
        if name != self.program && std::process::id() != process.unwrap_or(0) {
            self.program = name;
            self.choose();
        }
    }

    fn connect(&self) {
        if let Ok(installed) = games::connect(&self.config.games, &self.token) {
            self.status(|s| s.installed = installed);
        }
    }

    fn take(&mut self, message: Message, time: f64) -> bool {
        match message {
            Message::Quit => return false,
            Message::Changed => self.scan(),
            Message::Rest(on) => self.status(|s| s.resting = on),
            Message::Gauge(on) => {
                self.gauge = on;
                self.arrange();
            }
            Message::Dark(on, done) => {
                self.dark = on;
                if on {
                    self.workers.values().for_each(|w| w.post(Order::Dark(done.clone())));
                }
            }
            Message::Flash(key) => *self.shared.flash.lock().unwrap() = Some((key, time + FLASH)),
            Message::Config(config) => {
                let old = std::mem::replace(&mut self.config, *config);
                self.profile = self.profile.min(self.config.profiles.len() - 1);
                if old.games != self.config.games {
                    self.connect();
                    self.stories = Default::default();
                    self.process = None;
                }
                if old.openrgb != self.config.openrgb || old.wled != self.config.wled {
                    let gone: Vec<String> = self.devices.iter().map(|d| d.id.clone()).filter(|id| id.starts_with("openrgb:") || id.starts_with("wled:")).collect();
                    gone.iter().for_each(|id| self.remove(id));
                    self.scan();
                }
                for device in &self.devices {
                    if self.config.hidden.contains(&device.id) != old.hidden.contains(&device.id) {
                        if let Some(worker) = self.workers.get(&device.id) {
                            worker.post(Order::Renew);
                        }
                    }
                }
                self.choose();
                self.arrange();
            }
            Message::Found(found, problems, bridged) => {
                self.scanning = false;
                for Found { id, name, kind, driver } in found {
                    if self.workers.contains_key(&id) {
                        continue;
                    }
                    self.devices.push(Device { id: id.clone(), name, kind, zones: driver.zones() });
                    self.workers.insert(id.clone(), Worker::start(id, driver, self.sender.clone()));
                }
                self.publish();
                self.status(|s| {
                    s.scanning = false;
                    s.problems = problems;
                    s.bridged = bridged;
                });
                if std::mem::take(&mut self.again) {
                    self.scan();
                }
            }
            Message::Lost(id) => {
                self.remove(&id);
                let sender = self.sender.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(4));
                    let _ = sender.send(Message::Changed);
                });
            }
            Message::Report(source, report) => {
                let wanted = match source {
                    Source::Valve => self.config.games.counter_strike || self.config.games.dota,
                    Source::League => self.config.games.league,
                };
                self.stories[source as usize].tell(report.filter(|_| wanted));
            }
        }
        true
    }

    fn show(&mut self, time: f64) {
        let mut flash = self.shared.flash.lock().unwrap();
        if flash.as_ref().is_some_and(|(_, until)| time > *until) {
            *flash = None;
        }
        let blink = flash.as_ref().map(|(key, until)| (key.clone(), signal(*until, time)));
        drop(flash);
        let resting = self.shared.status.lock().unwrap().resting;
        let mut frames: Vec<Vec<Vec<Rgb>>> = self.devices.iter().map(|d| vec![vec![]; d.zones.len()]).collect();
        let mut colors = vec![];
        for target in &self.targets {
            let device = &self.devices[target.device];
            target.paint(time, &self.senses, &mut colors);
            if let Some((_, color)) = blink.as_ref().filter(|(key, _)| *key == target.key) {
                colors.fill(*color);
            }
            let level = if self.config.on && !resting && !self.config.off.contains(&target.key) { self.config.brightness } else { 0. };
            let order = if device.zones[target.zone].header { target.part.and_then(|p| p.order).unwrap_or_else(|| header(&self.config, &zone_key(device, target.zone)).order) } else { Default::default() };
            let zone = &mut frames[target.device][target.zone];
            zone.resize(target.start, Rgb::BLACK);
            let tune = self.config.tunes.get(&device.id).copied().unwrap_or_default();
            zone.extend((0..colors.len()).map(|led| tune.apply(colors[target.wire(led)].scale(level)).ordered(order)));
        }
        for (device, mut frame) in self.devices.iter().zip(frames) {
            if self.config.hidden.contains(&device.id) {
                continue;
            }
            for (z, (zone, colors)) in device.zones.iter().zip(&mut frame).enumerate() {
                if zone.header {
                    realign(colors, header(&self.config, &zone_key(device, z)).shift);
                } else {
                    colors.resize(zone.leds, Rgb::BLACK);
                }
            }
            if let Some(worker) = self.workers.get(&device.id) {
                worker.post(Order::Show(frame));
            }
        }
    }

    fn run(mut self, begun: Instant) {
        let mut last = Instant::now();
        let mut watched = last - Duration::from_secs(1);
        let mut sampled = watched;
        self.connect();
        self.scan();
        loop {
            while let Ok(message) = self.receiver.try_recv() {
                if !self.take(message, begun.elapsed().as_secs_f64()) {
                    let dark = self.dark || !self.config.on;
                    for worker in self.workers.values() {
                        worker.post(Order::Stop { dark });
                    }
                    for (_, worker) in self.workers.drain() {
                        let _ = worker.thread.join();
                    }
                    return;
                }
            }
            if self.dark {
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            let now = Instant::now();
            let gap = now - last;
            last = now;
            if gap > Duration::from_secs(8) {
                self.workers.values().for_each(|w| w.post(Order::Renew));
                self.scan();
            }
            if now - watched > Duration::from_millis(500) {
                watched = now;
                self.observe();
            }
            if now - sampled > Duration::from_millis(250) {
                sampled = now;
                self.load.sample();
                self.senses.memory = system::memory();
                let (minutes, seconds) = system::clock();
                self.senses.hour = minutes as f32 / 60. + seconds as f32 / 3600.;
            }
            let dt = gap.as_secs_f32().min(0.2);
            self.senses.load += (self.load.value - self.senses.load) * (dt * 4.).min(1.);
            self.sensors.feel(&mut self.senses, &self.config.sync, dt);
            let game = self.stories.iter().find_map(Story::now);
            if game.is_some() != self.senses.game.is_some() {
                let game = game.clone();
                self.status(|s| s.game = game);
            }
            self.senses.game = game;
            self.shared.senses.lock().unwrap().clone_from(&self.senses);
            self.show(begun.elapsed().as_secs_f64());
            let moving = self.senses.game.is_some() || self.config.on && self.targets.iter().any(|t| t.look.effect.moving());
            let rate = if moving { self.config.rate.max(10) } else { 20 };
            std::thread::sleep(Duration::from_secs_f64(1. / rate as f64).saturating_sub(now.elapsed()));
        }
    }
}

unsafe extern "system" fn changed(_: HCMNOTIFICATION, context: *const core::ffi::c_void, action: CM_NOTIFY_ACTION, _: *const CM_NOTIFY_EVENT_DATA, _: u32) -> u32 {
    if action == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL {
        let sender = (*context.cast::<Sender<Message>>()).clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            let _ = sender.send(Message::Changed);
        });
    }
    0
}

fn notify(sender: &Sender<Message>) -> Option<isize> {
    let mut filter = CM_NOTIFY_FILTER { cbSize: size_of::<CM_NOTIFY_FILTER>() as u32, FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, ..Default::default() };
    filter.u.DeviceInterface.ClassGuid = windows::core::GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
    let context = Box::into_raw(Box::new(sender.clone()));
    let mut handle = HCMNOTIFICATION::default();
    unsafe {
        if CM_Register_Notification(&filter, Some(context.cast()), Some(changed), &mut handle) == CR_SUCCESS {
            Some(handle.0 as isize)
        } else {
            drop(Box::from_raw(context));
            None
        }
    }
}

fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..2).map(|_| format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish())).collect()
}

impl Engine {
    pub fn start(config: Config, wake: impl Fn() + Send + std::marker::Sync + 'static) -> Self {
        let (sender, receiver) = channel();
        let begun = Instant::now();
        let profile = config.active;
        let shared = Arc::new(Shared {
            senses: Default::default(),
            devices: Default::default(),
            status: Mutex::new(Status { scanning: true, active: profile, ..Default::default() }),
            flash: Default::default(),
            wake: Box::new(wake),
        });
        let token = token();
        let (reports, valve) = channel();
        games::receive(token.clone(), reports);
        let relay = sender.clone();
        std::thread::spawn(move || valve.into_iter().all(|report| relay.send(Message::Report(Source::Valve, report)).is_ok()));
        let league = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (running, relay) = (league.clone(), sender.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(250));
            if running.load(std::sync::atomic::Ordering::Relaxed) && relay.send(Message::Report(Source::League, games::poll_league())).is_err() {
                return;
            }
        });
        let runtime = Runtime {
            config,
            token,
            devices: vec![],
            workers: HashMap::new(),
            targets: vec![],
            shared: shared.clone(),
            sender: sender.clone(),
            receiver,
            sensors: Sensors::start(),
            senses: Senses::default(),
            load: Load::default(),
            stories: Default::default(),
            profile,
            program: String::new(),
            process: None,
            scanning: false,
            again: false,
            gauge: false,
            dark: false,
            league,
        };
        let watch = notify(&sender);
        let thread = std::thread::spawn(move || runtime.run(begun));
        Self { sender, shared, begun, thread: Mutex::new(Some(thread)), watch: Mutex::new(watch) }
    }

    pub fn set(&self, config: &Config) {
        let _ = self.sender.send(Message::Config(Box::new(config.clone())));
    }

    pub fn rescan(&self) {
        let _ = self.sender.send(Message::Changed);
    }

    pub fn rest(&self, on: bool) {
        let _ = self.sender.send(Message::Rest(on));
    }

    pub fn dark(&self, on: bool) {
        let (done, wait) = channel();
        let _ = self.sender.send(Message::Dark(on, done));
        let _ = wait.recv_timeout(BLACKOUT);
    }

    pub fn gauge(&self, on: bool) {
        let _ = self.sender.send(Message::Gauge(on));
    }

    pub fn flash(&self, key: &str) {
        let _ = self.sender.send(Message::Flash(key.into()));
    }

    pub fn flashing(&self) -> Option<(String, Rgb)> {
        self.shared.flash.lock().unwrap().as_ref().map(|(key, until)| (key.clone(), signal(*until, self.time())))
    }

    pub fn time(&self) -> f64 {
        self.begun.elapsed().as_secs_f64()
    }

    pub fn senses(&self) -> Senses {
        self.shared.senses.lock().unwrap().clone()
    }

    pub fn devices(&self) -> Arc<Vec<Device>> {
        self.shared.devices.lock().unwrap().clone()
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn stop(&self) {
        if let Some(handle) = self.watch.lock().unwrap().take() {
            unsafe {
                let _ = CM_Unregister_Notification(HCMNOTIFICATION(handle as _));
            }
        }
        let _ = self.sender.send(Message::Quit);
        let thread = self.thread.lock().unwrap().take();
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Outcome, Shape};

    #[derive(Default)]
    struct Log {
        frames: Vec<Vec<Vec<Rgb>>>,
        released: bool,
        broken: bool,
    }

    struct Fake(Arc<Mutex<Log>>);

    impl Driver for Fake {
        fn zones(&self) -> Vec<Zone> {
            vec![Zone::fixed("Lights", 4, Shape::Line)]
        }
        fn write(&mut self, colors: &[Vec<Rgb>]) -> Outcome {
            let mut log = self.0.lock().unwrap();
            if log.broken {
                return Err("gone".into());
            }
            log.frames.push(colors.to_vec());
            Ok(())
        }
        fn release(&mut self) {
            self.0.lock().unwrap().released = true;
        }
    }

    #[test]
    fn a_worker_skips_repeats_and_lets_go_at_the_end() {
        let log = Arc::new(Mutex::new(Log::default()));
        let (sender, _keep) = channel();
        let worker = Worker::start("x".into(), Box::new(Fake(log.clone())), sender);
        for color in [Rgb::WHITE, Rgb::WHITE, Rgb::BLACK] {
            worker.post(Order::Show(vec![vec![color; 4]]));
            std::thread::sleep(Duration::from_millis(60));
        }
        worker.post(Order::Stop { dark: false });
        worker.thread.join().unwrap();
        let log = log.lock().unwrap();
        assert_eq!((log.frames.len(), log.released), (2, true));
    }

    #[test]
    fn going_dark_wins_over_colors_and_never_hands_back() {
        let log = Arc::new(Mutex::new(Log::default()));
        let (sender, _keep) = channel();
        let worker = Worker::start("x".into(), Box::new(Fake(log.clone())), sender);
        worker.post(Order::Show(vec![vec![Rgb::WHITE; 4]]));
        std::thread::sleep(Duration::from_millis(60));
        let (done, wait) = channel::<()>();
        worker.post(Order::Dark(done));
        worker.post(Order::Show(vec![vec![Rgb::WHITE; 4]]));
        assert_eq!(wait.recv_timeout(Duration::from_secs(2)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
        worker.post(Order::Stop { dark: true });
        worker.thread.join().unwrap();
        let log = log.lock().unwrap();
        assert_eq!(log.frames.last().unwrap()[0], [Rgb::BLACK; 4]);
        assert!(!log.released);
    }

    #[test]
    fn leds_past_the_configured_count_are_cleared() {
        let log = Arc::new(Mutex::new(Log::default()));
        let (sender, _keep) = channel();
        let worker = Worker::start("x".into(), Box::new(Fake(log.clone())), sender);
        for (color, count) in [(Rgb::WHITE, 2), (Rgb(9, 9, 9), 2), (Rgb::WHITE, 1)] {
            worker.post(Order::Show(vec![vec![color; count]]));
            std::thread::sleep(Duration::from_millis(60));
        }
        worker.post(Order::Stop { dark: false });
        worker.thread.join().unwrap();
        let sizes: Vec<usize> = log.lock().unwrap().frames.iter().map(|f| f[0].len()).collect();
        assert_eq!(sizes, [4, 2, 4]);
        assert_eq!(log.lock().unwrap().frames[2][0], [Rgb::WHITE, Rgb::BLACK, Rgb::BLACK, Rgb::BLACK]);
    }

    #[test]
    fn a_worker_reports_a_lost_device() {
        let log = Arc::new(Mutex::new(Log { broken: true, ..Default::default() }));
        let (sender, receiver) = channel();
        let worker = Worker::start("x".into(), Box::new(Fake(log)), sender);
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(3) {
            worker.post(Order::Show(vec![vec![Rgb::WHITE; 4]]));
            if let Ok(Message::Lost(id)) = receiver.try_recv() {
                return assert_eq!(id, "x");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never reported");
    }
}
