use std::f64::consts::TAU;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const RATE: usize = 44100;

pub fn wave(start: f64, volume: f64) -> Vec<u8> {
    let count = RATE / 5;
    let peak = (volume * 0.09).max(0.0002);
    let size = (count * 2) as u32;
    let mut out = Vec::with_capacity(44 + count * 2);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    let mut phase = 0.;
    for index in 0..count {
        let t = index as f64 / RATE as f64;
        let pitch = if t < 0.11 { start * (150. / start).powf(t / 0.11) } else { 150. };
        phase += TAU * pitch / RATE as f64;
        let gain = match t {
            t if t < 0.018 => 0.0001 * (peak / 0.0001).powf(t / 0.018),
            t if t < 0.18 => peak * (0.0001 / peak).powf((t - 0.018) / 0.162),
            _ => 0.,
        };
        out.extend(((phase.sin() * gain * i16::MAX as f64) as i16).to_le_bytes());
    }
    out
}

static LEVEL: AtomicUsize = AtomicUsize::new(0);

pub fn level(volume: f64) {
    LEVEL.store((volume.clamp(0., 1.) * 20.).round() as usize, Ordering::Relaxed);
}

pub fn click() {
    static LEVELS: [OnceLock<Vec<u8>>; 21] = [const { OnceLock::new() }; 21];
    let level = LEVEL.load(Ordering::Relaxed);
    if level > 0 {
        let data = LEVELS[level].get_or_init(|| wave(240., level as f64 / 20.));
        unsafe {
            let _ = PlaySoundW(PCWSTR(data.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }
}

#[test]
fn the_click_is_a_short_quiet_wave() {
    let data = wave(240., 1.);
    assert_eq!(data.len(), 44 + RATE / 5 * 2);
    let peak = data[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap();
    assert!((1500..3000).contains(&peak), "{peak}");
}
