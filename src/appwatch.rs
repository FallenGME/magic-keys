//! Aktive Anwendung erkennen, ohne Polling: SetWinEventHook(EVENT_SYSTEM_FOREGROUND) meldet nur echte Fenster-Wechsel.
//! Zusaetzlich: Liste laufender Programme mit sichtbarem Fenster (zum Hinzufuegen von Regeln).
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

#[repr(C)]
struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt: [i32; 2] }

#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(min: u32, max: u32, hmod: isize, f: unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32), pid: u32, tid: u32, flags: u32) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn GetForegroundWindow() -> isize;
    fn EnumWindows(f: unsafe extern "system" fn(isize, isize) -> i32, l: isize) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn GetWindowTextLengthW(hwnd: isize) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn CloseHandle(h: isize) -> i32;
    fn QueryFullProcessImageNameW(h: isize, flags: u32, buf: *mut u16, len: *mut u32) -> i32;
}

static CURRENT: Mutex<String> = Mutex::new(String::new());
static CHANGED: AtomicBool = AtomicBool::new(false);

fn exe_of(hwnd: isize) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 { return None; }
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if h == 0 { return None; }
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 { return None; }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(|s| s.to_lowercase())
    }
}

unsafe extern "system" fn on_event(_h: isize, _ev: u32, hwnd: isize, _o: i32, _c: i32, _t: u32, _ms: u32) {
    if let Some(e) = exe_of(hwnd) {
        let mut c = CURRENT.lock().unwrap();
        if *c != e { *c = e; CHANGED.store(true, Relaxed); }
    }
}

pub fn start() {
    std::thread::spawn(|| unsafe {
        if let Some(e) = exe_of(GetForegroundWindow()) { *CURRENT.lock().unwrap() = e; CHANGED.store(true, Relaxed); }
        if SetWinEventHook(3, 3, 0, on_event, 0, 0, 0) == 0 { return; } // EVENT_SYSTEM_FOREGROUND, ausserhalb des Prozesses
        let mut m = Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: [0, 0] };
        while GetMessageW(&mut m, 0, 0, 0) > 0 {}
    });
}

/// Neuer Vordergrund-Prozess seit dem letzten Aufruf (Dateiname in Kleinbuchstaben).
pub fn changed() -> Option<String> {
    if CHANGED.swap(false, Relaxed) { Some(CURRENT.lock().unwrap().clone()) } else { None }
}

unsafe extern "system" fn enum_cb(hwnd: isize, l: isize) -> i32 {
    if IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
        if let Some(e) = exe_of(hwnd) { (*(l as *mut Vec<String>)).push(e); }
    }
    1
}

pub fn running() -> Vec<String> {
    let mut v: Vec<String> = vec![];
    unsafe { EnumWindows(enum_cb, &mut v as *mut Vec<String> as isize); }
    v.sort(); v.dedup();
    v.retain(|e| !matches!(e.as_str(), "textinputhost.exe" | "applicationframehost.exe" | "systemsettings.exe" | "searchhost.exe" | "startmenuexperiencehost.exe" | "rgb-studio.exe"));
    v
}
