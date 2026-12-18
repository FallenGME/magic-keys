//! HID-Zugriff: Scan, Probe, Senden. Zwei Protokolle:
//!  - Sinowealth (ISY IGK-6500): Report 6 (RAM-Direktmodus) + Keepalive. Report 5 wird nie angefasst.
//!  - Razer Chroma (Ornata V2): 90-Byte-Reports, "extended matrix" (Quelle: OpenRazer), 6 Zeilen x 22 Spalten.
use hidapi::{HidApi, HidDevice};
use std::ffi::CString;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const NLED: usize = 232; // Razer: 22 Spalten x 6 Zeilen, LED-Index = Spalte * 6 + Zeile; Logitech: LED-Index = USB-HID-Tastencode (bis 0xE7)
const SINO_NLED: usize = 126;
const SIZE: usize = 520;
const QUERY: [u8; 8] = [0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00];
const SINOWEALTH: u16 = 0x258A;
const RAZER: u16 = 0x1532;
const LOGITECH: u16 = 0x046D;
/// Logitech-Tastaturen mit dem G810-Protokoll (Quelle: g810-led): Per-Key-RGB ueber HID-Reports 0x11/0x12 auf Seite 0xFF43.
const LOGI_KB: &[(u16, &str)] = &[(0xC330, "Logitech G410"), (0xC342, "Logitech G512"), (0xC33C, "Logitech G513"), (0xC333, "Logitech G610"),
    (0xC338, "Logitech G610"), (0xC331, "Logitech G810"), (0xC337, "Logitech G810"), (0xC339, "Logitech G PRO")];
const ROCCAT: u16 = 0x1E7D; // Kone Pro Air: Direktmodus, 2 LEDs (Protokoll wie in OpenRGB beschrieben)
/// Bekannte Razer-Chroma-Tastaturen: (PID, Name, Zeilen, Spalten). Weitere Razer-Tastaturen werden automatisch erkannt (6x22 angenommen).
/// Ornata V2 und ISY IGK-6500 wurden auf echter Hardware geprueft; alle anderen gelten als "Noch nicht getestet".
const RAZER_KB: &[(u16, &str, u8, u8)] = &[
    (0x0203, "Razer BlackWidow Chroma", 6, 22), (0x0214, "Razer BlackWidow Ultimate 2016", 6, 22), (0x0221, "Razer BlackWidow Chroma V2", 6, 22),
    (0x0228, "Razer BlackWidow Elite", 6, 22), (0x0241, "Razer BlackWidow 2019", 6, 22), (0x024E, "Razer BlackWidow V3", 6, 22),
    (0x0258, "Razer BlackWidow V3 Mini", 5, 15), (0x0204, "Razer DeathStalker Chroma", 6, 22),
    (0x0226, "Razer Huntsman Elite", 6, 22), (0x0227, "Razer Huntsman", 6, 22), (0x0243, "Razer Huntsman Tournament Edition", 6, 22),
    (0x0257, "Razer Huntsman Mini", 5, 15), (0x0266, "Razer Huntsman V2 Analog", 6, 22),
    (0x021F, "Razer Ornata Chroma", 6, 22), (0x022A, "Razer Cynosa Chroma", 6, 22), (0x025E, "Razer Cynosa V2", 6, 22),
];
const TRANSACTION_IDS: [u8; 9] = [0x1F, 0x3F, 0xFF, 0x9F, 0x2F, 0x4F, 0x6F, 0x7F, 0x08]; // je nach Modell verschieden: beim Scan durchprobiert
const KNOWN: &[(u16, u16, &str, Proto)] = &[
    (0x258A, 0x017E, "ISY IGK-6500", Proto::Sino),
    (0x1532, 0x025D, "Razer Ornata V2", Proto::Razer),
    (0x1E7D, 0x2C8E, "ROCCAT Kone Pro Air (Dongle)", Proto::Mouse),
    (0x1E7D, 0x2C92, "ROCCAT Kone Pro Air (Kabel)", Proto::Mouse),
];
pub type Rgb = [u8; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Proto { Sino, Razer, Mouse, Logitech }

/// Faehigkeiten je Protokoll: (Funktion, Status, Hinweis). Status: Unterstützt / Teilweise unterstützt / Nicht unterstützt / Noch nicht getestet.
impl Proto {
    /// Nutzt das Voll-Layout (ISO-DE/UK/ANSI) der Razer-Tastaturen.
    pub fn full_layout(self) -> bool { matches!(self, Proto::Razer | Proto::Logitech) }
    pub fn caps(self, tested: &'static str) -> Vec<(&'static str, &'static str, &'static str)> {
        let mut v = match self {
            Proto::Mouse => vec![("Farben", tested, "2 Zonen: Mausrad und Logo")],
            _ => vec![("Farben pro Taste", tested, "direkte LED-Steuerung per USB")],
        };
        if self == Proto::Sino && tested == "Unterstützt" {
            // auf der ISY getestet: Farben pro Taste, Effekte und Helligkeit funktionieren (beides per Software, s. Hinweis)
            v.push(("Helligkeit", "Unterstützt", "auf der ISY getestet – Magic Keys rechnet sie in die Farben ein (keine Geräte-Einstellung)"));
            v.push(("Effekte", "Unterstützt", "auf der ISY getestet – laufen als Software-Effekt, solange Magic Keys läuft"));
        } else {
            v.push(("Hardware-Helligkeit", "Nicht unterstützt", "Software-Helligkeit statt Geräte-Einstellung"));
            v.push(("Hardware-Effekte", "Nicht unterstützt", "Effekte laufen als Software-Effekt in Magic Keys"));
        }
        if self != Proto::Mouse { v.push(("Umbelegung & Makros", "Unterstützt", "per Windows-Eingabe, solange Magic Keys läuft")); }
        v
    }
}

pub struct Candidate {
    pub path: CString,
    pub name: String,
    pub proto: Proto,
    pub model: Option<u8>, // Some = Geraet nimmt Reports an
    pub strict: bool,      // Antwort exakt wie erwartet
    pub known: bool,
    pub key: (u16, u16),
    pub status: &'static str, // ehrliche Einstufung: Unterstützt / Teilweise getestet / Noch nicht getestet
    pub tid: u8,              // Razer: Transaction-ID, die das Geraet beantwortet
    pub rows: u8,
    pub cols: u8,
    pub path2: Option<CString>, // Logitech: zweite Schnittstelle (Reports 0x11), falls getrennt
}

// ---------- Razer ----------
fn razer_report(tid: u8, class: u8, cmd: u8, args: &[u8]) -> [u8; 91] {
    let mut b = [0u8; 91]; // [0] = Report-ID 0, danach die 90 Byte des Razer-Reports
    b[2] = tid; // transaction id (Ornata V2: 0x1F)
    b[6] = args.len() as u8;
    b[7] = class;
    b[8] = cmd;
    b[9..9 + args.len()].copy_from_slice(args);
    b[89] = b[3..89].iter().fold(0, |a, x| a ^ x); // CRC = XOR der Bytes 2..87 des Reports
    b
}

fn razer_send(dev: &HidDevice, rep: &[u8; 91]) -> Result<[u8; 91], String> {
    dev.send_feature_report(rep).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(2));
    let mut r = [0u8; 91];
    dev.get_feature_report(&mut r).map_err(|e| e.to_string())?;
    Ok(r)
}

fn razer_frame(dev: &HidDevice, tid: u8, rows: u8, cols: u8, colors: &[Rgb]) -> Result<(), String> {
    for row in 0..rows as usize {
        let mut a = vec![0u8, 0, row as u8, 0, cols - 1];
        for col in 0..cols as usize { a.extend_from_slice(&colors.get(col * 6 + row).copied().unwrap_or([0; 3])); }
        a.resize(0x47, 0);
        razer_send(dev, &razer_report(tid, 0x0F, 0x03, &a))?;
    }
    razer_send(dev, &razer_report(tid, 0x0F, 0x02, &[0, 0, 0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0]))?; // Custom-Effekt anzeigen
    Ok(())
}

// ---------- Probe / Scan ----------
/// Ok((Modell-ID, strikt, Rohantwort)): strikt = Antwort entspricht exakt dem bekannten Protokoll,
/// sonst "lenient" = Geraet nimmt Feature-Reports an, antwortet aber anders (andere Firmware-Revision).
fn probe(dev: &HidDevice, proto: Proto) -> Result<(u8, bool, String), String> {
    probe_tid(dev, proto).map(|(m, st, raw, _)| (m, st, raw))
}

/// Wie `probe`, liefert fuer Razer zusaetzlich die Transaction-ID, auf die das Geraet antwortet.
fn probe_tid(dev: &HidDevice, proto: Proto) -> Result<(u8, bool, String, u8), String> {
    if proto == Proto::Mouse { let _ = dev; return Ok((0, true, "(Maus: keine Abfrage, nur Direktmodus)".into(), 0)); }
    if proto == Proto::Logitech { let _ = dev; return Ok((0, false, "(Logitech: keine Abfrage; Geraet laesst sich oeffnen)".into(), 0)); }
    if proto == Proto::Razer { // harmlos: Firmware-Version lesen, dabei die passende Transaction-ID finden
        let mut first = None;
        for tid in TRANSACTION_IDS {
            let Ok(r) = razer_send(dev, &razer_report(tid, 0x00, 0x81, &[0, 0])) else { continue };
            let strict = r[1] == 0x02 && r[7] == 0x00 && r[8] == 0x81;
            if strict { return Ok((r[9], true, format!("tid 0x{tid:02X}: {:02x?}", &r[..24]), tid)); }
            if first.is_none() { first = Some((r[9], format!("{:02x?}", &r[..24]))); }
        }
        return match first { Some((m, raw)) => Ok((m, false, raw, TRANSACTION_IDS[0])), None => Err("keine Antwort auf Razer-Abfrage".into()) };
    }
    let mut q = [0u8; SIZE];
    q[..8].copy_from_slice(&QUERY);
    dev.send_feature_report(&q).map_err(|e| e.to_string())?;
    let mut r = [0u8; SIZE];
    r[0] = 0x06;
    let n = dev.get_feature_report(&mut r).map_err(|e| e.to_string())?;
    let strict = n >= 14 && r[..8] == QUERY;
    Ok((r[13], strict, format!("{} Byte: {:02x?}", n, &r[..n.min(24)]), 0))
}

/// Listet alle HID-Interfaces auf und prueft vorsichtig, welche ein unterstuetztes Protokoll sprechen.
/// Gesendet wird nur eine harmlose Abfrage - und nur an Sinowealth-/Razer-Geraete.
pub fn scan() -> (Vec<Candidate>, Vec<String>, String) {
    let mut rep = String::from("== HID-Scan ==\n");
    let mut cands = Vec::new();
    let api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => return (cands, vec![], format!("HID-Fehler: {e}")),
    };
    let mut kbs: Vec<((u16, u16), String)> = Vec::new();
    let is_kb: Vec<(u16, u16)> = api.device_list().filter(|d| d.usage_page() == 1 && d.usage() == 6).map(|d| (d.vendor_id(), d.product_id())).collect();
    let mut logi: Vec<(u16, u16, CString)> = Vec::new(); // (pid, usage, path) der Logitech-Steuerschnittstellen
    for d in api.device_list() {
        let (vid, pid) = (d.vendor_id(), d.product_id());
        if vid == LOGITECH && LOGI_KB.iter().any(|k| k.0 == pid) && d.usage_page() == 0xFF43 {
            let _ = writeln!(rep, "{:04x}:{:04x} Logitech-Steuerschnittstelle usage={:04x}/{:04x}\n    {}", vid, pid, d.usage_page(), d.usage(), d.path().to_string_lossy());
            logi.push((pid, d.usage(), d.path().to_owned()));
            continue;
        }
        if d.usage_page() == 1 && d.usage() == 6 && !kbs.iter().any(|k| k.0 == (vid, pid)) {
            kbs.push(((vid, pid), format!("{} {} ({:04x}:{:04x})", d.manufacturer_string().unwrap_or(""), d.product_string().unwrap_or("Tastatur"), vid, pid)));
        }
        let path = d.path().to_string_lossy().to_string();
        let _ = writeln!(rep, "{:04x}:{:04x} if={} usage={:04x}/{:04x} {} {}\n    {}", vid, pid, d.interface_number(),
            d.usage_page(), d.usage(), d.manufacturer_string().unwrap_or(""), d.product_string().unwrap_or(""), path);
        let known = KNOWN.iter().find(|k| k.0 == vid && k.1 == pid);
        let proto = match (vid, known) {
            (SINOWEALTH, _) if path.to_lowercase().contains("col06") || d.usage_page() >= 0xff00 => Proto::Sino,
            (RAZER, _) if d.interface_number() == 2 && (known.is_some() || RAZER_KB.iter().any(|k| k.0 == pid) || is_kb.contains(&(vid, pid))) => Proto::Razer, // Steuer-Interface (wie OpenRGB); jede Razer-Tastatur wird probiert
            (ROCCAT, Some(_)) if (pid == 0x2C8E && d.interface_number() == 2 && d.usage_page() == 0xFF00)
                || (pid == 0x2C92 && d.interface_number() == 1 && d.usage_page() == 0xFF13) => Proto::Mouse,
            _ => continue,
        };
        let rz = RAZER_KB.iter().find(|k| k.0 == pid).filter(|_| vid == RAZER);
        let name = known.map(|k| k.2.to_string()).or_else(|| rz.map(|k| k.1.to_string()))
            .unwrap_or_else(|| format!("{} ({:04x}:{:04x})", d.product_string().unwrap_or(if vid == RAZER { "Razer" } else { "Sinowealth" }), vid, pid));
        let model = api.open_path(d.path()).map_err(|e| e.to_string()).and_then(|h| probe_tid(&h, proto));
        let tid = model.as_ref().map_or(0x1F, |m| m.3);
        let model = model.map(|(m, st, raw, _)| (m, st, raw));
        let _ = match &model { // (Mausmodelle: keine Abfrage)
            Ok((m, st, raw)) => writeln!(rep, "    -> {name}: {} Modell-/FW-Byte 0x{m:02X}{}\n       Antwort: {raw}",
                if *st { "Protokoll antwortet exakt," } else { "antwortet ABWEICHEND (lenient-Modus)," },
                if known.is_some() || rz.is_some() { "" } else { "  (NEU - ungetestet!)" }),
            Err(e) => writeln!(rep, "    -> {name}: keine Antwort ({e})"),
        };
        let (m, st) = model.map_or((None, false), |(m, st, _)| (Some(m), st));
        let status = match (vid, pid) { (RAZER, 0x025D) | (0x258A, 0x017E) => "Unterstützt", (ROCCAT, _) => "Teilweise getestet", _ => "Noch nicht getestet" };
        let (rows, cols) = rz.map_or((6, 22), |k| (k.2, k.3));
        cands.push(Candidate { path: d.path().to_owned(), name, proto, model: m, strict: st, known: known.is_some() || rz.is_some(), key: (vid, pid), status, tid, rows, cols, path2: None });
    }
    for (pid, name) in LOGI_KB {
        let mine: Vec<&(u16, u16, CString)> = logi.iter().filter(|l| l.0 == *pid).collect();
        // 0x0604 = Reports 0x12 (Tasten), 0x0602 = Reports 0x11 (Commit); ist nur eine Schnittstelle da, geht beides darueber
        let keys = mine.iter().find(|l| l.1 == 0x0604).or(mine.first());
        let ctl = mine.iter().find(|l| l.1 == 0x0602).filter(|c| keys.is_some_and(|k| k.2 != c.2));
        let Some(k) = keys else { continue };
        let ok = api.open_path(&k.2).is_ok();
        let _ = writeln!(rep, "    -> {name}: {}", if ok { "Schnittstelle laesst sich oeffnen (Protokoll ungetestet)" } else { "Schnittstelle nicht oeffenbar" });
        cands.push(Candidate { path: k.2.clone(), name: name.to_string(), proto: Proto::Logitech, model: ok.then_some(0), strict: false, known: true, key: (LOGITECH, *pid),
            status: "Noch nicht getestet", tid: 0, rows: 6, cols: 22, path2: ctl.map(|c| c.2.clone()) });
    }
    if !cands.iter().any(|c| c.model.is_some()) {
        rep.push_str("\nKeine unterstuetzte Tastatur gefunden.\n");
    }
    // pro Geraet nur das beste Interface (exakt antwortend zuerst)
    cands.sort_by_key(|c| std::cmp::Reverse((c.model.is_some(), c.strict)));
    let mut seen = Vec::new();
    cands.retain(|c| { let new = !seen.contains(&c.key); seen.push(c.key); new });
    let others = kbs.into_iter().filter(|k| !cands.iter().any(|c| c.key == k.0)).map(|k| k.1).collect();
    (cands, others, rep)
}

// ---------- Geraet ----------
struct Frame { colors: Vec<Rgb>, gen: u64 }

/// Ein Geraet mit eigenem Sende-Thread: `set` legt nur den neuesten Frame ab (blockiert nie),
/// der Thread sendet ihn so schnell das Geraet mitkommt und wiederholt ihn als Keepalive (Sino/Maus).
pub struct Kb {
    frame: Arc<Mutex<Frame>>,
    run: Arc<AtomicBool>,
    pub dead: Arc<AtomicBool>,
    th: Option<JoinHandle<()>>,
    pub name: String,
    pub proto: Proto,
    pub nled: usize,
    pub status: &'static str,
}

fn sino_frame(colors: &[Rgb]) -> [u8; SIZE] {
    let mut b = [0u8; SIZE];
    b[0] = 0x06; b[1] = 0x08; b[4] = 0x01; b[6] = 0x7A; b[7] = 0x01;
    for (i, c) in colors.iter().take(SINO_NLED).enumerate() {
        b[8 + 3 * i..11 + 3 * i].copy_from_slice(&[c[1], c[0], c[2]]); // Reihenfolge G,R,B
    }
    b
}

/// Logitech (G810-Protokoll): Tasten in 64-Byte-Reports 0x12 (je 14 Tasten), danach Commit 0x11. USB-HID-Tastencodes als LED-Index.
const LOGI_USAGES: [(u8, u8); 2] = [(0x04, 0x65), (0xE0, 0xE7)];
fn logi_packets(colors: &[Rgb]) -> Vec<[u8; 64]> {
    let mut keys: Vec<u8> = vec![];
    for (a, b) in LOGI_USAGES { keys.extend(a..=b); }
    keys.chunks(14).map(|chunk| {
        let mut b = [0u8; 64];
        b[..8].copy_from_slice(&[0x12, 0xFF, 0x0C, 0x3A, 0x00, 0x01, 0x00, 0x0E]);
        for (i, k) in chunk.iter().enumerate() {
            let c = colors.get(*k as usize).copied().unwrap_or([0; 3]);
            b[8 + i * 4] = *k; b[9 + i * 4..12 + i * 4].copy_from_slice(&c);
        }
        b
    }).collect()
}

fn logi_frame(dev: &HidDevice, ctl: Option<&HidDevice>, colors: &[Rgb]) -> bool {
    let mut ok = true;
    for b in logi_packets(colors) { ok &= dev.write(&b).is_ok(); }
    let mut c = [0u8; 20];
    c[..4].copy_from_slice(&[0x11, 0xFF, 0x0C, 0x5A]);
    ok &= ctl.unwrap_or(dev).write(&c).is_ok();
    ok
}

fn send(dev: &HidDevice, dev2: Option<&HidDevice>, proto: Proto, geo: (u8, u8, u8), colors: &[Rgb]) -> bool {
    match proto {
        Proto::Logitech => logi_frame(dev, dev2, colors),
        Proto::Sino => dev.send_feature_report(&sino_frame(colors)).is_ok(),
        Proto::Razer => razer_frame(dev, geo.0, geo.1, geo.2, colors).is_ok(),
        Proto::Mouse => { // 16 Byte, Direktmodus: [1]=0x10 [2]=0x10 [3]=0x0B [5]=9 [6..8]=Helligkeit [9]=Speed [10..]=RGB je LED
            let mut b = [0u8; 16];
            b[1] = 0x10; b[2] = 0x10; b[3] = 0x0B; b[5] = 0x09; b[6] = 0x64; b[7] = 0x64; b[8] = 0x64; b[9] = 0x0B;
            for i in 0..2 { b[10 + 3 * i..13 + 3 * i].copy_from_slice(&colors.get(i).copied().unwrap_or([0; 3])); }
            dev.write(&b).is_ok()
        }
    }
}

impl Kb {
    pub fn open(c: &Candidate) -> Result<Kb, String> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let dev = api.open_path(&c.path).map_err(|e| e.to_string())?;
        let dev2 = match &c.path2 { Some(p) => Some(api.open_path(p).map_err(|e| e.to_string())?), None => None };
        probe(&dev, c.proto)?;
        let proto = c.proto;
        let geo = (c.tid, c.rows, c.cols); // Razer: Transaction-ID und Matrixgroesse
        let frame = Arc::new(Mutex::new(Frame { colors: vec![[0; 3]; NLED], gen: 0 }));
        let (run, dead) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let th = {
            let (frame, run, dead) = (frame.clone(), run.clone(), dead.clone());
            thread::spawn(move || {
                let (mut sent, mut last) = (u64::MAX, std::time::Instant::now());
                while run.load(Relaxed) {
                    thread::sleep(Duration::from_millis(8));
                    let (colors, gen) = { let g = frame.lock().unwrap(); (g.colors.clone(), g.gen) };
                    let keepalive = !matches!(proto, Proto::Razer | Proto::Logitech) && last.elapsed() > Duration::from_millis(500);
                    if gen != sent || keepalive {
                        if !send(&dev, dev2.as_ref(), proto, geo, &colors) { dead.store(true, Relaxed); return; }
                        sent = gen;
                        last = std::time::Instant::now();
                    }
                }
                // Razer bleibt sonst im letzten Frame: zurueck auf Spektrum-Effekt (Sino/Maus: Geraet schliessen reicht)
                if proto == Proto::Razer { let _ = razer_send(&dev, &razer_report(geo.0, 0x0F, 0x02, &[0x01, 0x05, 0x03, 0, 0, 0])); }
            })
        };
        let nled = match proto { Proto::Sino => SINO_NLED, Proto::Razer | Proto::Logitech => NLED, Proto::Mouse => 2 };
        Ok(Kb { frame, run, dead, th: Some(th), name: c.name.clone(), proto, nled, status: c.status })
    }

    pub fn set(&self, colors: &[Rgb]) {
        let mut g = self.frame.lock().unwrap();
        g.colors.clear();
        g.colors.extend_from_slice(colors);
        g.colors.resize(NLED, [0; 3]);
        g.gen += 1;
    }
}

impl Drop for Kb {
    fn drop(&mut self) {
        self.run.store(false, Relaxed);
        if let Some(t) = self.th.take() { let _ = t.join(); }
    }
}

/// Billige Pruefsumme der angeschlossenen HID-Geraete (ohne etwas zu senden) - zum automatischen Erkennen von Ein-/Ausstecken.
pub fn fingerprint() -> u64 {
    let Ok(api) = HidApi::new() else { return 0 };
    let mut v: Vec<(u16, u16, i32, u16)> = api.device_list().map(|d| (d.vendor_id(), d.product_id(), d.interface_number(), d.usage_page())).collect();
    v.sort();
    v.iter().fold(1469598103934665603u64, |h, x| (h ^ ((x.0 as u64) << 32 | (x.1 as u64) << 16 | (x.2 as u64 & 0xFF) << 8 | (x.3 as u64 & 0xFF))).wrapping_mul(1099511628211))
}

#[cfg(test)]
mod tests {
    #[test]
    fn logitech_pakete_entsprechen_g810_protokoll() {
        let mut colors = vec![[0u8; 3]; super::NLED];
        colors[0x04] = [1, 2, 3]; // A
        colors[0xE7] = [9, 8, 7]; // rechte Win
        let p = super::logi_packets(&colors);
        assert_eq!(p.len(), 8, "102 Tasten in 14er-Paketen");
        assert_eq!(&p[0][..12], &[0x12, 0xFF, 0x0C, 0x3A, 0x00, 0x01, 0x00, 0x0E, 0x04, 1, 2, 3]);
        let last = p.last().unwrap();
        assert!(last.windows(4).any(|w| w == [0xE7, 9, 8, 7]));
        assert!(p.iter().all(|b| b[0] == 0x12 && b.len() == 64));
    }

    #[test]
    fn scan_findet_angeschlossene_geraete() { // laeuft ohne Fenster; mit Hardware zeigt --nocapture die Erkennung
        let (c, _, rep) = super::scan();
        for x in &c { println!("{} | {} | model={:?} strict={} tid=0x{:02X} {}x{}", x.name, x.status, x.model, x.strict, x.tid, x.rows, x.cols); }
        assert!(rep.starts_with("== HID-Scan"));
        let _ = super::fingerprint();
    }
}
