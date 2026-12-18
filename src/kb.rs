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

pub const NLED: usize = 132; // 22 Spalten x 6 Zeilen, LED-Index = Spalte * 6 + Zeile
const SINO_NLED: usize = 126;
const SIZE: usize = 520;
const QUERY: [u8; 8] = [0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00];
const SINOWEALTH: u16 = 0x258A;
const RAZER: u16 = 0x1532;
const ROCCAT: u16 = 0x1E7D; // Kone Pro Air: Direktmodus, 2 LEDs (Protokoll wie in OpenRGB beschrieben)
const KNOWN: &[(u16, u16, &str, Proto)] = &[
    (0x258A, 0x017E, "ISY IGK-6500", Proto::Sino),
    (0x1532, 0x025D, "Razer Ornata V2", Proto::Razer),
    (0x1E7D, 0x2C8E, "ROCCAT Kone Pro Air (Dongle)", Proto::Mouse),
    (0x1E7D, 0x2C92, "ROCCAT Kone Pro Air (Kabel)", Proto::Mouse),
];
pub type Rgb = [u8; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Proto { Sino, Razer, Mouse }

/// Faehigkeiten je Protokoll: (Funktion, Status, Hinweis). Status: Unterstützt / Teilweise unterstützt / Nicht unterstützt / Noch nicht getestet.
impl Proto {
    pub fn caps(self) -> Vec<(&'static str, &'static str, &'static str)> {
        let tested = self.support();
        let mut v = match self {
            Proto::Mouse => vec![("Farben", tested, "2 Zonen: Mausrad und Logo")],
            _ => vec![("Farben pro Taste", tested, "direkte LED-Steuerung per USB")],
        };
        v.push(("Hardware-Helligkeit", "Nicht unterstützt", "Software-Helligkeit statt Geräte-Einstellung"));
        v.push(("Hardware-Effekte", "Nicht unterstützt", "Effekte laufen als Software-Effekt in Magic Keys"));
        if self != Proto::Mouse { v.push(("Umbelegung & Makros", "Unterstützt", "per Windows-Eingabe, solange Magic Keys läuft")); }
        v
    }
}

/// Wie gut ein Geraet getestet ist (ehrliche Einstufung, keine Annahme).
impl Proto {
    pub fn support(self) -> &'static str {
        match self { Proto::Razer => "Unterstützt", Proto::Sino => "Noch nicht getestet", Proto::Mouse => "Teilweise getestet" }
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
}

// ---------- Razer ----------
fn razer_report(class: u8, cmd: u8, args: &[u8]) -> [u8; 91] {
    let mut b = [0u8; 91]; // [0] = Report-ID 0, danach die 90 Byte des Razer-Reports
    b[2] = 0x1F; // transaction id (Ornata V2)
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

fn razer_frame(dev: &HidDevice, colors: &[Rgb]) -> Result<(), String> {
    for row in 0..6 {
        let mut a = vec![0u8, 0, row as u8, 0, 21];
        for col in 0..22 { a.extend_from_slice(&colors.get(col * 6 + row).copied().unwrap_or([0; 3])); }
        a.resize(0x47, 0);
        razer_send(dev, &razer_report(0x0F, 0x03, &a))?;
    }
    razer_send(dev, &razer_report(0x0F, 0x02, &[0, 0, 0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0]))?; // Custom-Effekt anzeigen
    Ok(())
}

// ---------- Probe / Scan ----------
/// Ok((Modell-ID, strikt, Rohantwort)): strikt = Antwort entspricht exakt dem bekannten Protokoll,
/// sonst "lenient" = Geraet nimmt Feature-Reports an, antwortet aber anders (andere Firmware-Revision).
fn probe(dev: &HidDevice, proto: Proto) -> Result<(u8, bool, String), String> {
    if proto == Proto::Mouse { let _ = dev; return Ok((0, true, "(Maus: keine Abfrage, nur Direktmodus)".into())); }
    if proto == Proto::Razer { // harmlos: Firmware-Version lesen
        let r = razer_send(dev, &razer_report(0x00, 0x81, &[0, 0]))?;
        let strict = r[1] == 0x02 && r[7] == 0x00 && r[8] == 0x81;
        return Ok((r[9], strict, format!("{:02x?}", &r[..24])));
    }
    let mut q = [0u8; SIZE];
    q[..8].copy_from_slice(&QUERY);
    dev.send_feature_report(&q).map_err(|e| e.to_string())?;
    let mut r = [0u8; SIZE];
    r[0] = 0x06;
    let n = dev.get_feature_report(&mut r).map_err(|e| e.to_string())?;
    let strict = n >= 14 && r[..8] == QUERY;
    Ok((r[13], strict, format!("{} Byte: {:02x?}", n, &r[..n.min(24)])))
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
    for d in api.device_list() {
        let (vid, pid) = (d.vendor_id(), d.product_id());
        if d.usage_page() == 1 && d.usage() == 6 && !kbs.iter().any(|k| k.0 == (vid, pid)) {
            kbs.push(((vid, pid), format!("{} {} ({:04x}:{:04x})", d.manufacturer_string().unwrap_or(""), d.product_string().unwrap_or("Tastatur"), vid, pid)));
        }
        let path = d.path().to_string_lossy().to_string();
        let _ = writeln!(rep, "{:04x}:{:04x} if={} usage={:04x}/{:04x} {} {}\n    {}", vid, pid, d.interface_number(),
            d.usage_page(), d.usage(), d.manufacturer_string().unwrap_or(""), d.product_string().unwrap_or(""), path);
        let known = KNOWN.iter().find(|k| k.0 == vid && k.1 == pid);
        let proto = match (vid, known) {
            (SINOWEALTH, _) if path.to_lowercase().contains("col06") || d.usage_page() >= 0xff00 => Proto::Sino,
            (RAZER, Some(_)) if d.interface_number() == 2 => Proto::Razer, // Steuer-Interface (wie OpenRGB)
            (ROCCAT, Some(_)) if (pid == 0x2C8E && d.interface_number() == 2 && d.usage_page() == 0xFF00)
                || (pid == 0x2C92 && d.interface_number() == 1 && d.usage_page() == 0xFF13) => Proto::Mouse,
            _ => continue,
        };
        let name = known.map(|k| k.2.to_string())
            .unwrap_or_else(|| format!("{} ({:04x}:{:04x})", d.product_string().unwrap_or("Sinowealth"), vid, pid));
        let model = api.open_path(d.path()).map_err(|e| e.to_string()).and_then(|h| probe(&h, proto));
        let _ = match &model { // (Mausmodelle: keine Abfrage)
            Ok((m, st, raw)) => writeln!(rep, "    -> {name}: {} Modell-/FW-Byte 0x{m:02X}{}\n       Antwort: {raw}",
                if *st { "Protokoll antwortet exakt," } else { "antwortet ABWEICHEND (lenient-Modus)," },
                if known.is_some() { "" } else { "  (NEU - ungetestet!)" }),
            Err(e) => writeln!(rep, "    -> {name}: keine Antwort ({e})"),
        };
        let (m, st) = model.map_or((None, false), |(m, st, _)| (Some(m), st));
        cands.push(Candidate { path: d.path().to_owned(), name, proto, model: m, strict: st, known: known.is_some(), key: (vid, pid) });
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
}

fn sino_frame(colors: &[Rgb]) -> [u8; SIZE] {
    let mut b = [0u8; SIZE];
    b[0] = 0x06; b[1] = 0x08; b[4] = 0x01; b[6] = 0x7A; b[7] = 0x01;
    for (i, c) in colors.iter().take(SINO_NLED).enumerate() {
        b[8 + 3 * i..11 + 3 * i].copy_from_slice(&[c[1], c[0], c[2]]); // Reihenfolge G,R,B
    }
    b
}

fn send(dev: &HidDevice, proto: Proto, colors: &[Rgb]) -> bool {
    match proto {
        Proto::Sino => dev.send_feature_report(&sino_frame(colors)).is_ok(),
        Proto::Razer => razer_frame(dev, colors).is_ok(),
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
        let dev = HidApi::new().map_err(|e| e.to_string())?.open_path(&c.path).map_err(|e| e.to_string())?;
        probe(&dev, c.proto)?;
        let proto = c.proto;
        let frame = Arc::new(Mutex::new(Frame { colors: vec![[0; 3]; NLED], gen: 0 }));
        let (run, dead) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let th = {
            let (frame, run, dead) = (frame.clone(), run.clone(), dead.clone());
            thread::spawn(move || {
                let (mut sent, mut last) = (u64::MAX, std::time::Instant::now());
                while run.load(Relaxed) {
                    thread::sleep(Duration::from_millis(8));
                    let (colors, gen) = { let g = frame.lock().unwrap(); (g.colors.clone(), g.gen) };
                    let keepalive = proto != Proto::Razer && last.elapsed() > Duration::from_millis(500);
                    if gen != sent || keepalive {
                        if !send(&dev, proto, &colors) { dead.store(true, Relaxed); return; }
                        sent = gen;
                        last = std::time::Instant::now();
                    }
                }
                // Razer bleibt sonst im letzten Frame: zurueck auf Spektrum-Effekt (Sino/Maus: Geraet schliessen reicht)
                if proto == Proto::Razer { let _ = razer_send(&dev, &razer_report(0x0F, 0x02, &[0x01, 0x05, 0x03, 0, 0, 0])); }
            })
        };
        let nled = match proto { Proto::Sino => SINO_NLED, Proto::Razer => NLED, Proto::Mouse => 2 };
        Ok(Kb { frame, run, dead, th: Some(th), name: c.name.clone(), proto, nled })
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
