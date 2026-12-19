//! Systemwerte fuer Zustandsanzeigen: CPU-Last (GetSystemTimes) und Hauptlautstaerke des Standard-Ausgabegeraets
//! (Windows Core Audio, IAudioEndpointVolume; Schnittstellen und GUIDs aus der Microsoft-Dokumentation).
//! Ein Hintergrund-Thread laeuft nur, solange ein Skript `sys.*` benutzt, und endet mit dem Skript. Nichts wird gespeichert.
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTime { lo: u32, hi: u32 }
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[link(name = "kernel32")]
extern "system" { fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32; }
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
    fn CoUninitialize();
}

const CLSID_MMDEVICE_ENUMERATOR: Guid = Guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
const IID_IMMDEVICE_ENUMERATOR: Guid = Guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
const IID_IAUDIO_ENDPOINT_VOLUME: Guid = Guid(0x5CDF2C82, 0x841E, 0x4546, [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A]);
const CLSCTX_ALL: u32 = 23;
const NONE: u32 = u32::MAX;

fn ticks(f: FileTime) -> u64 { ((f.hi as u64) << 32) | f.lo as u64 }

/// Eintrag `i` der Funktionstabelle (vtable) eines COM-Objekts.
unsafe fn vt<T: Copy>(obj: *mut c_void, i: usize) -> T {
    let table = *(obj as *const *const usize);
    std::mem::transmute_copy::<usize, T>(&*table.add(i))
}
unsafe fn release(obj: *mut c_void) {
    if !obj.is_null() { let f: unsafe extern "system" fn(*mut c_void) -> u32 = vt(obj, 2); f(obj); }
}

/// Lautstaerke 0..1 des Standard-Ausgabegeraets; stumm = 0. None = nicht lesbar.
unsafe fn read_volume(enumerator: *mut c_void) -> Option<f32> {
    let mut dev = null_mut();
    let get_default: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32 = vt(enumerator, 4); // GetDefaultAudioEndpoint
    if get_default(enumerator, 0, 0, &mut dev) < 0 || dev.is_null() { return None; } // eRender, eConsole
    let activate: unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> i32 = vt(dev, 3); // IMMDevice::Activate
    let mut ep = null_mut();
    let r = activate(dev, &IID_IAUDIO_ENDPOINT_VOLUME, CLSCTX_ALL, null_mut(), &mut ep);
    release(dev);
    if r < 0 || ep.is_null() { return None; }
    let get_scalar: unsafe extern "system" fn(*mut c_void, *mut f32) -> i32 = vt(ep, 9); // GetMasterVolumeLevelScalar
    let get_mute: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32 = vt(ep, 15); // GetMute
    let (mut v, mut m) = (0f32, 0i32);
    let ok = get_scalar(ep, &mut v) >= 0;
    let _ = get_mute(ep, &mut m);
    release(ep);
    ok.then(|| if m != 0 { 0.0 } else { v.clamp(0.0, 1.0) })
}

pub struct SysMon {
    stop: Arc<AtomicBool>,
    cpu: Arc<AtomicU32>, // Promille, NONE = noch kein Wert
    vol: Arc<AtomicU32>, // Promille, NONE = nicht lesbar
}

impl SysMon {
    pub fn start() -> SysMon {
        let (stop, cpu, vol) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(NONE)), Arc::new(AtomicU32::new(NONE)));
        let (s, c, v) = (stop.clone(), cpu.clone(), vol.clone());
        std::thread::spawn(move || unsafe {
            let com = CoInitializeEx(null_mut(), 0) >= 0; // multithreaded; S_FALSE = schon initialisiert, auch ok
            let mut enumerator = null_mut();
            if com && CoCreateInstance(&CLSID_MMDEVICE_ENUMERATOR, null_mut(), CLSCTX_ALL, &IID_IMMDEVICE_ENUMERATOR, &mut enumerator) < 0 { enumerator = null_mut(); }
            let mut prev: Option<(u64, u64)> = None; // (leer, gesamt)
            while !s.load(Relaxed) {
                let (mut idle, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default());
                if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
                    let (i, total) = (ticks(idle), ticks(kernel) + ticks(user)); // Kernelzeit enthaelt die Leerlaufzeit
                    if let Some((pi, pt)) = prev {
                        let dt = total.saturating_sub(pt);
                        if dt > 0 { c.store((1000 - (i.saturating_sub(pi) * 1000 / dt).min(1000)) as u32, Relaxed); }
                    }
                    prev = Some((i, total));
                }
                let vol = if enumerator.is_null() { None } else { read_volume(enumerator) };
                v.store(vol.map_or(NONE, |x| (x * 1000.0) as u32), Relaxed);
                std::thread::sleep(Duration::from_millis(300));
            }
            release(enumerator);
            if com { CoUninitialize(); }
        });
        SysMon { stop, cpu, vol }
    }
    /// CPU-Last 0..1 (None, bis der erste Messabstand vorbei ist)
    pub fn cpu(&self) -> Option<f32> { let v = self.cpu.load(Relaxed); (v != NONE).then(|| v as f32 / 1000.0) }
    /// Lautstaerke 0..1, stumm = 0 (None = nicht lesbar)
    pub fn volume(&self) -> Option<f32> { let v = self.vol.load(Relaxed); (v != NONE).then(|| v as f32 / 1000.0) }
}

impl Drop for SysMon { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

#[cfg(test)]
mod tests {
    /// Echte Messung auf diesem Rechner: cargo test --release -- --ignored sysmon_liest --nocapture
    #[test]
    #[ignore]
    fn sysmon_liest() {
        let m = super::SysMon::start();
        std::thread::sleep(std::time::Duration::from_millis(1200));
        println!("CPU {:?}  Lautstaerke {:?}", m.cpu(), m.volume());
        assert!(m.cpu().is_some());
    }
}
