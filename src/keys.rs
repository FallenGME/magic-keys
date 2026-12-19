//! Globale Tastenzustaende (auch wenn das Fenster nicht aktiv ist) per GetAsyncKeyState-Polling.
//! Laeuft NUR, solange ein Skript aktiv ist; es werden keine Tasten aufgezeichnet, nur Zustaende (down/up) an das
//! Skript weitergereicht. Tastennamen entsprechen den Layout-Ids (deutsche Belegung).
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[link(name = "user32")]
extern "system" { fn GetAsyncKeyState(vk: i32) -> i16; fn GetKeyState(vk: i32) -> i16; }

fn table() -> Vec<(i32, String)> {
    let mut t: Vec<(i32, String)> = vec![];
    for c in b'A'..=b'Z' { t.push((c as i32, (c as char).to_ascii_lowercase().to_string())); }
    for c in b'0'..=b'9' { t.push((c as i32, (c as char).to_string())); t.push((0x60 + (c - b'0') as i32, format!("n{}", c as char))); }
    for i in 0..12 { t.push((0x70 + i, format!("f{}", i + 1))); }
    for (vk, id) in [(0x1B, "escape"), (0x0D, "enter"), (0x08, "backspace"), (0x09, "tab"), (0x20, "space"), (0x14, "capslock"),
        (0xA0, "lshift"), (0xA1, "rshift"), (0xA2, "lctrl"), (0xA3, "rctrl"), (0xA4, "lalt"), (0xA5, "ralt"), (0x5B, "lwin"), (0x5D, "menu"),
        (0x25, "left"), (0x26, "up"), (0x27, "right"), (0x28, "down"), (0x2D, "insert"), (0x2E, "delete"), (0x24, "home"), (0x23, "end"),
        (0x21, "pageup"), (0x22, "pagedown"), (0x2C, "printscreen"), (0x91, "scrolllock"), (0x13, "pause"), (0x90, "numlock"),
        (0x6A, "n*"), (0x6B, "n+"), (0x6D, "n-"), (0x6E, "n."), (0x6F, "n/"),
        (0xAD, "mmute"), (0xB0, "mnext"), (0xB1, "mprev"), (0xB3, "mplay")] {
        t.push((vk, id.to_string()));
    }
    let oem: &[(i32, &str)] = match crate::layout::kind() {
        crate::layout::Kind::IsoDe => &[(0xBA, "ü"), (0xBB, "+"), (0xBC, ","), (0xBD, "-"), (0xBE, "."), (0xBF, "#"), (0xC0, "ö"), (0xDB, "ß"), (0xDC, "^"), (0xDD, "´"), (0xDE, "ä"), (0xE2, "<")],
        crate::layout::Kind::IsoUk => &[(0xBA, ";"), (0xBB, "="), (0xBC, ","), (0xBD, "-"), (0xBE, "."), (0xBF, "/"), (0xC0, "'"), (0xDB, "["), (0xDD, "]"), (0xDE, "#"), (0xDF, "`"), (0xE2, "\\")],
        crate::layout::Kind::AnsiUs => &[(0xBA, ";"), (0xBB, "="), (0xBC, ","), (0xBD, "-"), (0xBE, "."), (0xBF, "/"), (0xC0, "`"), (0xDB, "["), (0xDC, "\\"), (0xDD, "]"), (0xDE, "'")],
    };
    for (vk, id) in oem { t.push((*vk, id.to_string())); }
    t
}

/// Ist die Taste (Windows-Tastencode) gerade gedrueckt? Gilt fuer alle Tastaturen und Maeuse gemeinsam.
pub fn down(vk: i32) -> bool { (unsafe { GetAsyncKeyState(vk) }) as u16 & 0x8000 != 0 }

/// Rasten die Feststelltaste und Num gerade ein? (Umschaltzustand, gilt fuer alle Tastaturen gemeinsam.)
pub fn locks() -> (bool, bool) { ((unsafe { GetKeyState(0x14) }) & 1 != 0, (unsafe { GetKeyState(0x90) }) & 1 != 0) }

/// Windows-Tastencode zu einer Layout-Id (None = Taste nicht erkennbar, z. B. Fn).
pub fn vk_of(id: &str) -> Option<u32> { table().into_iter().find(|(_, n)| n == id).map(|(vk, _)| vk as u32) }

pub struct Poller { stop: Arc<AtomicBool>, pub events: Arc<Mutex<Vec<(String, bool)>>> }

/// Namen der Maustasten im Poller (nur mit `start_with_mouse`).
pub const MOUSE_IDS: [&str; 2] = ["maus_links", "maus_rechts"];

impl Poller {
    pub fn start() -> Poller { Self::spawn(false) }
    /// Wie `start`, meldet zusaetzlich linke und rechte Maustaste (fuer Animationen).
    pub fn start_with_mouse() -> Poller { Self::spawn(true) }
    fn spawn(mouse: bool) -> Poller {
        let (stop, events) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
        let (s, ev) = (stop.clone(), events.clone());
        std::thread::spawn(move || {
            let mut keys = table();
            if mouse { keys.push((0x01, MOUSE_IDS[0].into())); keys.push((0x02, MOUSE_IDS[1].into())); }
            let mut was = vec![false; keys.len()];
            while !s.load(Relaxed) {
                for (i, (vk, id)) in keys.iter().enumerate() {
                    let down = unsafe { GetAsyncKeyState(*vk) } as u16 & 0x8000 != 0;
                    if down != was[i] { was[i] = down; ev.lock().unwrap().push((id.clone(), down)); }
                }
                std::thread::sleep(Duration::from_millis(6));
            }
        });
        Poller { stop, events }
    }
    pub fn drain(&self) -> Vec<(String, bool)> { std::mem::take(&mut *self.events.lock().unwrap()) }
}

impl Drop for Poller { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

