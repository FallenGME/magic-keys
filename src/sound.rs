//! Tastaturgeraeusche: kurze, selbst erzeugte Klicks (keine Dateien), ausgegeben ueber cpal/WASAPI.
//! Ausgabe wahlweise ueber das Standardgeraet oder ein eigenes Ausgabegeraet. Die Standardausgabe von Windows wird nie veraendert.
//!
//! Zum Stream: Windows kennt keine Funktion, mit der eine App sich selbst aus der Audioaufnahme einer anderen App (Discord) ausnimmt –
//! der Aufnehmende entscheidet (Process-Loopback: nur dieses Fenster / alles ausser Discord). Zuverlaessig getrennt ist nur ein anderes
//! Ausgabegeraet als das, was gestreamt wird. Genau das macht die Einstellung: die Klicks laufen ueber das gewaehlte Geraet.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

struct Voice { t: u32, up: bool, seed: u32 }

pub struct Player {
    _stream: cpal::Stream,
    voices: Arc<Mutex<Vec<Voice>>>,
    vol: Arc<AtomicU32>,
    counter: AtomicU32,
}

/// Namen aller Ausgabegeraete und der Name des Standardgeraets.
pub fn devices() -> (Vec<String>, String) {
    let host = cpal::default_host();
    let def = host.default_output_device().and_then(|d| d.name().ok()).unwrap_or_default();
    let mut v: Vec<String> = host.output_devices().map(|it| it.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
    v.dedup();
    (v, def)
}

fn sample(v: &Voice, rate: f32) -> f32 {
    let t = v.t as f32 / rate;
    let (len, gain, pitch) = if v.up { (0.012, 0.35, 260.0) } else { (0.022, 0.8, 190.0) };
    if t > len * 4.0 { return 0.0; }
    let mut x = v.seed.wrapping_add(v.t.wrapping_mul(2654435761));
    x ^= x >> 15; x = x.wrapping_mul(2246822519); x ^= x >> 13;
    let noise = (x as f32 / u32::MAX as f32) * 2.0 - 1.0;
    let env = (-t / len * 2.2).exp();
    let thump = (std::f32::consts::TAU * pitch * t).sin() * (-t / (len * 2.0)).exp();
    gain * (0.55 * noise * env + 0.45 * thump)
}

impl Player {
    /// `device`: Name des Ausgabegeraets, None = Standardgeraet.
    pub fn start(device: Option<&str>, vol: u32) -> Result<Player, String> {
        let host = cpal::default_host();
        let dev = match device {
            Some(n) => host.output_devices().map_err(|e| e.to_string())?.find(|d| d.name().is_ok_and(|x| x == n)).ok_or_else(|| format!("Ausgabegerät „{n}“ nicht gefunden"))?,
            None => host.default_output_device().ok_or("kein Ausgabegerät gefunden")?,
        };
        let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
        let (ch, rate) = (cfg.channels().max(1) as usize, cfg.sample_rate().0 as f32);
        let voices: Arc<Mutex<Vec<Voice>>> = Arc::new(Mutex::new(Vec::new()));
        let volume = Arc::new(AtomicU32::new(vol.clamp(10, 100)));
        let (vs, vl) = (voices.clone(), volume.clone());
        let render = move |frames: usize, put: &mut dyn FnMut(usize, f32)| {
            let g = vl.load(Relaxed) as f32 / 100.0;
            let Ok(mut vs) = vs.lock() else { return };
            for f in 0..frames {
                let mut s = 0.0;
                for v in vs.iter_mut() { s += sample(v, rate); v.t += 1; }
                put(f, (s * g * 0.6).clamp(-1.0, 1.0));
            }
            vs.retain(|v| (v.t as f32 / rate) < 0.2);
        };
        let err = |e| eprintln!("Ton: {e}");
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => { let mut r = render; dev.build_output_stream(&cfg.into(), move |d: &mut [f32], _: &_| {
                let frames = d.len() / ch; r(frames, &mut |f, s| for c in 0..ch { d[f * ch + c] = s }) }, err, None) }
            cpal::SampleFormat::I16 => { let mut r = render; dev.build_output_stream(&cfg.into(), move |d: &mut [i16], _: &_| {
                let frames = d.len() / ch; r(frames, &mut |f, s| for c in 0..ch { d[f * ch + c] = (s * 32767.0) as i16 }) }, err, None) }
            f => return Err(format!("Sample-Format {f:?} nicht unterstützt")),
        }.map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Player { _stream: stream, voices, vol: volume, counter: AtomicU32::new(1) })
    }

    pub fn set_volume(&self, v: u32) { self.vol.store(v.clamp(10, 100), Relaxed); }

    /// Ein Klick: `up` = Taste losgelassen (leiser, heller).
    pub fn click(&self, up: bool) {
        let seed = self.counter.fetch_add(0x9E3779B9, Relaxed);
        if let Ok(mut v) = self.voices.lock() { if v.len() < 24 { v.push(Voice { t: 0, up, seed }); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klick_ist_hoerbar_und_endlich() {
        let rate = 48000.0;
        let peak = |up| (0..2400).map(|t| sample(&Voice { t, up, seed: 7 }, rate).abs()).fold(0.0f32, f32::max);
        assert!(peak(false) > 0.1 && peak(false) <= 1.0 && peak(true) > 0.03 && peak(true) < peak(false));
        assert_eq!(sample(&Voice { t: 48000, up: false, seed: 7 }, rate), 0.0, "Klick klingt nach kurzer Zeit komplett aus");
    }

    /// Echte Ausgabe auf diesem Rechner: cargo test --release -- --ignored ton_ausgabe --nocapture
    #[test]
    #[ignore]
    fn ton_ausgabe_startet_auf_allen_geraeten() {
        let (devs, def) = devices();
        println!("Standard: {def}; Geraete: {devs:?}");
        for d in std::iter::once(None).chain(devs.iter().map(|d| Some(d.as_str()))) {
            match Player::start(d, 50) {
                Ok(p) => { p.click(false); std::thread::sleep(std::time::Duration::from_millis(300)); println!("{d:?}: ok, Stimmen uebrig = {}", p.voices.lock().unwrap().len()); }
                Err(e) => println!("{d:?}: {e}"),
            }
        }
    }
}
