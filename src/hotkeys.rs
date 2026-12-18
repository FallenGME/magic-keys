//! Globale Helligkeits-Tasten: der Nutzer waehlt im Diagramm je eine Taste fuer heller/dunkler.
//! Umsetzung per Low-Level-Hook (kein Polling): Der Hook-Thread schlaeft in GetMessage; der Rueckruf vergleicht nur den Tastencode
//! mit den beiden gewaehlten Tasten. Es wird nichts aufgezeichnet, und die Taste wird unveraendert weitergereicht.
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

#[repr(C)]
struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt: [i32; 2] }
#[repr(C)]
struct Kbd { vk: u32, scan: u32, flags: u32, time: u32, extra: usize }

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, hmod: isize, tid: u32) -> isize;
    fn CallNextHookEx(hook: isize, code: i32, w: usize, l: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
}

#[allow(dead_code)]
pub const DOWN: usize = 0; // dunkler
pub const UP: usize = 1;   // heller
static BOUND: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static HOOK: AtomicIsize = AtomicIsize::new(0);
static EVENTS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

pub fn bind(which: usize, vk: u32) { BOUND[which].store(vk, Relaxed); }

/// Seit dem letzten Aufruf gedrueckte Helligkeits-Tasten (DOWN/UP).
pub fn drain() -> Vec<usize> { std::mem::take(&mut *EVENTS.lock().unwrap()) }

unsafe extern "system" fn proc_(code: i32, w: usize, l: isize) -> isize {
    if code == 0 && (w == 0x100 || w == 0x104) { // WM_KEYDOWN / WM_SYSKEYDOWN
        let vk = (*(l as *const Kbd)).vk;
        for i in 0..2 { if vk != 0 && BOUND[i].load(Relaxed) == vk { EVENTS.lock().unwrap().push(i); } }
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
