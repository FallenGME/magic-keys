//! Globale Eingabe: Helligkeits-Tasten, Tasten-Umbelegung (Remap), deaktivierte Tasten, Kombinationen und Makros.
//! Ein Low-Level-Hook (kein Polling): der Thread schlaeft in GetMessage, der Rueckruf schlaegt nur den Tastencode in einer
//! kleinen Tabelle nach. Es wird nichts aufgezeichnet. Eigene (eingespeiste) Eingaben werden nie erneut verarbeitet.
//! Hinweis: Programme/Spiele mit Anti-Cheat koennen eingespeiste Eingaben blockieren; das wird hier nicht umgangen.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;

#[repr(C)]
struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt: [i32; 2] }
#[repr(C)]
struct Kbd { vk: u32, scan: u32, flags: u32, time: u32, extra: usize }
#[repr(C)]
struct Input { typ: u32, p0: u32, wvk: u16, wscan: u16, flags: u32, time: u32, p1: u32, extra: usize, p2: [u8; 8] } // INPUT (x64, 40 Byte) mit KEYBDINPUT

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, hmod: isize, tid: u32) -> isize;
    fn CallNextHookEx(hook: isize, code: i32, w: usize, l: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn SendInput(n: u32, inputs: *const Input, size: i32) -> u32;
}

const MARK: usize = 0x4D4B_4559; // "MKEY" in dwExtraInfo: unsere eigenen Eingaben

#[derive(Clone, Debug)]
pub enum MStep { Keys(Vec<u32>), Delay(u32) }

#[derive(Clone, Debug)]
pub enum Act { Swallow, Remap(u32), Run(Vec<MStep>) } // Kombination = Makro mit einem Schritt

#[allow(dead_code)]
pub const DOWN: usize = 0; // Helligkeit: dunkler
pub const UP: usize = 1;   // heller
static BOUND: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static HOOK: AtomicIsize = AtomicIsize::new(0);
static EVENTS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static TABLE: Mutex<Option<HashMap<u32, Act>>> = Mutex::new(None);
static PAUSED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn bind(which: usize, vk: u32) { BOUND[which].store(vk, Relaxed); }
pub fn set_table(t: Vec<(u32, Act)>) { *TABLE.lock().unwrap() = Some(t.into_iter().collect()); }
pub fn set_paused(p: bool) { PAUSED.store(p, Relaxed); }
pub fn drain() -> Vec<usize> { std::mem::take(&mut *EVENTS.lock().unwrap()) }

fn extended(vk: u32) -> bool { matches!(vk, 0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x5B | 0x5C | 0x5D | 0x6F | 0x90 | 0xA3 | 0xA5) }

fn send(vk: u32, down: bool) {
    let i = Input { typ: 1, p0: 0, wvk: vk as u16, wscan: 0, flags: (if down { 0 } else { 2 }) | if extended(vk) { 1 } else { 0 }, time: 0, p1: 0, extra: MARK, p2: [0; 8] };
    unsafe { SendInput(1, &i, std::mem::size_of::<Input>() as i32); }
}

/// Makro/Kombination in eigenem Thread ausfuehren (nie im Hook blockieren).
pub fn run(steps: Vec<MStep>) {
    if RUNNING.swap(true, Relaxed) { return; }
    std::thread::spawn(move || {
        for s in steps.iter().take(300) {
            match s {
                MStep::Keys(k) => { for &v in k { send(v, true); } std::thread::sleep(Duration::from_millis(12)); for &v in k.iter().rev() { send(v, false); } std::thread::sleep(Duration::from_millis(12)); }
                MStep::Delay(ms) => std::thread::sleep(Duration::from_millis((*ms).min(10_000) as u64)),
            }
        }
        RUNNING.store(false, Relaxed);
    });
}

unsafe extern "system" fn proc_(code: i32, w: usize, l: isize) -> isize {
    if code == 0 {
        let k = &*(l as *const Kbd);
        let down = w == 0x100 || w == 0x104;
        let up = w == 0x101 || w == 0x105;
        if (down || up) && k.extra != MARK && k.flags & 0x10 == 0 {
            if down { for i in 0..2 { if k.vk != 0 && BOUND[i].load(Relaxed) == k.vk { EVENTS.lock().unwrap().push(i); } } }
            if !PAUSED.load(Relaxed) {
                let act = TABLE.lock().ok().and_then(|t| t.as_ref().and_then(|m| m.get(&k.vk).cloned()));
                match act {
                    Some(Act::Swallow) => return 1,
                    Some(Act::Remap(t)) => { send(t, down); return 1; }
                    Some(Act::Run(s)) => { if down { run(s); } return 1; }
                    None => {}
                }
            }
        }
    }
    CallNextHookEx(HOOK.load(Relaxed), code, w, l)
}

pub fn start() {
    std::thread::spawn(|| unsafe {
        let h = SetWindowsHookExW(13, proc_, 0, 0); // WH_KEYBOARD_LL
        if h == 0 { return; }
        HOOK.store(h, Relaxed);
        let mut m = Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: [0, 0] };
        while GetMessageW(&mut m, 0, 0, 0) > 0 {}
    });
}
