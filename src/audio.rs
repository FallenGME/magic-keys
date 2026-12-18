//! Echter Audio-Pegel fuer das Audio-Meter: WASAPI-Loopback (das, was Windows gerade abspielt) ueber cpal.
//! Startet erst, wenn ein Skript `audio.*` benutzt, und endet mit dem Skript. Kein Mikrofon, nichts wird gespeichert.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

const N: usize = 1024; // FFT-Laenge
pub const BANDS: usize = 32;

pub struct Audio {
    _stream: cpal::Stream,
    buf: Arc<Mutex<Vec<f32>>>, // letzte N Mono-Samples (Ringpuffer, `pos` = naechster Schreibindex)
    pos: Arc<Mutex<usize>>,
    rate: f32,
    smooth: [f32; BANDS],
    peak: f32,
}

impl Audio {
    /// Loopback des Standard-Ausgabegeraets starten.
    pub fn start() -> Result<Audio, String> {
        let host = cpal::default_host();
        let dev = host.default_output_device().ok_or("kein Ausgabegerät gefunden")?;
        let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
        let ch = cfg.channels().max(1) as usize;
        let rate = cfg.sample_rate().0 as f32;
        let buf = Arc::new(Mutex::new(vec![0f32; N]));
        let pos = Arc::new(Mutex::new(0usize));
        let (b, p) = (buf.clone(), pos.clone());
        let push = move |mono: &mut dyn Iterator<Item = f32>| {
            let (Ok(mut b), Ok(mut p)) = (b.lock(), p.lock()) else { return };
            for s in mono { b[*p] = s; *p = (*p + 1) % N; }
        };
        let err = |e| eprintln!("Audio: {e}");
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => dev.build_input_stream(&cfg.into(), move |d: &[f32], _: &_| {
                push(&mut d.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32)) }, err, None),
            cpal::SampleFormat::I16 => dev.build_input_stream(&cfg.into(), move |d: &[i16], _: &_| {
                push(&mut d.chunks(ch).map(|f| f.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / ch as f32)) }, err, None),
            f => return Err(format!("Sample-Format {f:?} nicht unterstützt")),
        }.map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Audio { _stream: stream, buf, pos, rate, smooth: [0.0; BANDS], peak: 0.05 })
    }

    /// Gesamtpegel (0..1) und BANDS Frequenzbaender (0..1, tief -> hoch, logarithmisch 40 Hz .. 16 kHz).
    pub fn analyze(&mut self, dt: f32) -> (f32, [f32; BANDS]) {
        let mut re = [0f32; N];
        {
            let (Ok(b), Ok(p)) = (self.buf.lock(), self.pos.lock()) else { return (0.0, [0.0; BANDS]) };
            for i in 0..N {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos(); // Hann-Fenster
                re[i] = b[(*p + i) % N] * w;
            }
        }
        let mut im = [0f32; N];
        fft(&mut re, &mut im);
        let mut raw = [0f32; BANDS];
        let bin_hz = self.rate / N as f32;
        for (k, r) in raw.iter_mut().enumerate() {
            let f0 = 40.0 * (16000.0f32 / 40.0).powf(k as f32 / BANDS as f32);
            let f1 = 40.0 * (16000.0f32 / 40.0).powf((k + 1) as f32 / BANDS as f32);
            let (a, z) = ((f0 / bin_hz) as usize, ((f1 / bin_hz) as usize).max((f0 / bin_hz) as usize + 1).min(N / 2));
            let m = (a.max(1)..z).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).fold(0f32, f32::max);
            *r = m;
        }
        // Automatische Verstaerkung: lauteste Stelle der letzten Sekunden = voll
        let top = raw.iter().cloned().fold(0f32, f32::max);
        self.peak = (self.peak * (1.0 - 0.3 * dt).max(0.0)).max(top).max(0.02);
        let mut out = [0f32; BANDS];
        for k in 0..BANDS {
            let v = (raw[k] / self.peak).clamp(0.0, 1.0).sqrt();
            // schnell hoch, langsam runter (wie ein Pegelmesser)
            self.smooth[k] = if v > self.smooth[k] { v } else { self.smooth[k] + (v - self.smooth[k]) * (dt * 6.0).min(1.0) };
            out[k] = self.smooth[k];
        }
        let level = out.iter().sum::<f32>() / BANDS as f32;
        if top < 1e-4 { return (0.0, [0.0; BANDS]); } // Stille
        (level, out)
    }
}

/// Iterative Radix-2-FFT (N = Zweierpotenz), in place.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f32).cos(), (ang * k as f32).sin());
                let (a, b) = (s + k, s + k + len / 2);
                let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - xr; im[b] = im[a] - xi;
                re[a] += xr; im[a] += xi;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    /// Echter Loopback auf diesem Rechner: cargo test --release -- --ignored loopback --nocapture
    #[test]
    #[ignore]
    fn loopback_startet() {
        let mut a = super::Audio::start().expect("Loopback startet nicht");
        for _ in 0..10 { std::thread::sleep(std::time::Duration::from_millis(100)); let (l, b) = a.analyze(0.1); println!("Pegel {l:.2}  Baender {:?}", &b.iter().map(|v| (v * 9.0) as u8).collect::<Vec<_>>()); }
    }

    #[test]
    fn fft_findet_sinus() {
        let n = super::N;
        let mut re: Vec<f32> = (0..n).map(|i| (std::f32::consts::TAU * 64.0 * i as f32 / n as f32).sin()).collect();
        let mut im = vec![0f32; n];
        super::fft(&mut re, &mut im);
        let mag: Vec<f32> = (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).collect();
        let max = mag.iter().cloned().enumerate().fold((0, 0f32), |a, (i, v)| if v > a.1 { (i, v) } else { a });
        assert_eq!(max.0, 64);
    }
}
