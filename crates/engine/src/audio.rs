use crate::effects::BANDS;
use std::collections::VecDeque;
use std::f32::consts::TAU;
use windows::core::Result;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

const SIZE: usize = 2048;

pub struct Sound {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    rate: f32,
    bytes: usize,
    float: bool,
    samples: VecDeque<f32>,
    window: Vec<f32>,
    peak: f32,
    low: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Hearing {
    pub bands: [f32; BANDS],
    pub level: f32,
    pub bass: f32,
}

fn transform(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut span = 2;
    while span <= n {
        let (step_im, step_re) = (-TAU / span as f32).sin_cos();
        for start in (0..n).step_by(span) {
            let (mut wr, mut wi) = (1., 0.);
            for a in start..start + span / 2 {
                let b = a + span / 2;
                let (tr, ti) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                re[a] += tr;
                im[a] += ti;
                (wr, wi) = (wr * step_re - wi * step_im, wr * step_im + wi * step_re);
            }
        }
        span *= 2;
    }
}

fn strengths(samples: &[f32], window: &[f32], rate: f32) -> [f32; BANDS] {
    let mut re: Vec<f32> = samples.iter().zip(window).map(|(s, w)| s * w).collect();
    let mut im = vec![0.; re.len()];
    transform(&mut re, &mut im);
    let edge = |band: usize| 40. * (12_000f32 / 40.).powf(band as f32 / BANDS as f32) * samples.len() as f32 / rate;
    std::array::from_fn(|band| {
        let from = (edge(band) as usize).max(1);
        let to = (edge(band + 1) as usize).clamp(from + 1, samples.len() / 2);
        let peak = (from..to).map(|i| re[i].hypot(im[i])).fold(0., f32::max);
        peak * 4. / samples.len() as f32 * (1. + band as f32 / BANDS as f32 * 3.)
    })
}

impl Sound {
    pub fn open() -> Result<Self> {
        unsafe {
            let started = CoInitializeEx(None, COINIT_MULTITHREADED);
            if started != RPC_E_CHANGED_MODE {
                started.ok()?;
            }
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let shape = format.read_unaligned();
            let opened = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, format, None);
            CoTaskMemFree(Some(format.cast()));
            opened?;
            let capture = client.GetService()?;
            client.Start()?;
            let bytes = shape.wBitsPerSample as usize / 8;
            Ok(Self {
                client,
                capture,
                channels: (shape.nChannels as usize).max(1),
                rate: shape.nSamplesPerSec as f32,
                bytes,
                float: bytes == 4,
                samples: std::iter::repeat_n(0., SIZE).collect(),
                window: (0..SIZE).map(|i| 0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos()).collect(),
                peak: 0.05,
                low: 0.,
            })
        }
    }

    unsafe fn sample(&self, data: *const u8, at: usize) -> f32 {
        let place = data.add(at * self.bytes);
        match (self.bytes, self.float) {
            (4, true) => place.cast::<f32>().read_unaligned(),
            (2, _) => place.cast::<i16>().read_unaligned() as f32 / 32768.,
            (3, _) => i32::from_le_bytes([0, *place, *place.add(1), *place.add(2)]) as f32 / 2147483648.,
            _ => 0.,
        }
    }

    pub fn listen(&mut self, gain: f32) -> Result<Hearing> {
        unsafe {
            let mut heard = 0;
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                for frame in 0..frames as usize {
                    let sum: f32 = if silent { 0. } else { (0..self.channels).map(|c| self.sample(data, frame * self.channels + c)).sum() };
                    self.samples.push_back(sum / self.channels as f32);
                }
                self.capture.ReleaseBuffer(frames)?;
                heard += frames;
            }
            if heard == 0 {
                self.samples.extend(std::iter::repeat_n(0., SIZE / 4));
            }
            while self.samples.len() > SIZE {
                self.samples.pop_front();
            }
        }
        let raw = strengths(self.samples.make_contiguous(), &self.window, self.rate);
        let loudest = raw.iter().copied().fold(0., f32::max);
        self.peak = (self.peak * 0.998).max(loudest).max(0.012);
        let bands = raw.map(|v| (v / self.peak * gain).clamp(0., 1.).powf(0.8));
        let low = bands[..4].iter().sum::<f32>() / 4.;
        self.low += (low - self.low) * 0.03;
        let bass = ((low - self.low * 0.7) * 1.6).clamp(0., 1.);
        let level = (bands.iter().sum::<f32>() / BANDS as f32 * 1.8).min(1.);
        Ok(Hearing { bands, level, bass })
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

#[test]
fn a_tone_lands_in_its_band() {
    let window: Vec<f32> = (0..SIZE).map(|i| 0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos()).collect();
    for tone in [100., 1000., 6000.] {
        let samples: Vec<f32> = (0..SIZE).map(|i| (TAU * tone * i as f32 / 48000.).sin()).collect();
        let bands = strengths(&samples, &window, 48000.);
        let best = (0..BANDS).max_by(|a, b| bands[*a].total_cmp(&bands[*b])).unwrap();
        let wanted = ((tone / 40f32).ln() / 300f32.ln() * BANDS as f32) as usize;
        assert!(best.abs_diff(wanted) <= 1, "{tone} {best} {wanted}");
    }
}
