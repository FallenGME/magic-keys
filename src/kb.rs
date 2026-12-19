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
pub enum Proto { Sino, Razer, Mouse, Logitech, LogiTkl } // LogiTkl: Logitech per HID++ (G515 TKL), ohne Ziffernblock

/// Faehigkeiten je Protokoll: (Funktion, Status, Hinweis). Status: Unterstützt / Teilweise unterstützt / Nicht unterstützt / Noch nicht getestet.
impl Proto {
    /// Nutzt das Voll-Layout (ISO-DE/UK/ANSI) der Razer-Tastaturen.
    pub fn full_layout(self) -> bool { matches!(self, Proto::Razer | Proto::Logitech | Proto::LogiTkl) }
    /// LED-Index = USB-HID-Tastencode (Logitech).
    pub fn logi(self) -> bool { matches!(self, Proto::Logitech | Proto::LogiTkl) }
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
    pub hidpp: Option<Hidpp>,   // Logitech HID++: Geraete-Index und Feature-Indizes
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
    if proto.logi() { let _ = dev; return Ok((0, false, "(Logitech: keine Abfrage; Geraet laesst sich oeffnen)".into(), 0)); }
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
pub fn scan() -> (Vec<Candidate>, Vec<crate::generic::GDev>, String) {
    let mut rep = String::from("== HID-Scan ==\n");
    let mut cands = Vec::new();
    let api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => return (cands, vec![], format!("HID-Fehler: {e}")),
    };
    let mut kbs: Vec<((u16, u16), String)> = Vec::new();
    let mut mice: Vec<((u16, u16), String, CString)> = Vec::new();
    let is_kb: Vec<(u16, u16)> = api.device_list().filter(|d| d.usage_page() == 1 && d.usage() == 6).map(|d| (d.vendor_id(), d.product_id())).collect();
    let mut logi: Vec<(u16, u16, CString)> = Vec::new(); // (pid, usage, path) der Logitech-Steuerschnittstellen
    for d in api.device_list() {
        let (vid, pid) = (d.vendor_id(), d.product_id());
        if vid == LOGITECH && LOGI_KB.iter().any(|k| k.0 == pid) && d.usage_page() == 0xFF43 {
            let _ = writeln!(rep, "{:04x}:{:04x} Logitech-Steuerschnittstelle usage={:04x}/{:04x}\n    {}", vid, pid, d.usage_page(), d.usage(), d.path().to_string_lossy());
            logi.push((pid, d.usage(), d.path().to_owned()));
            continue;
        }
        // Logitech HID++ 2.0 (z. B. G515 LIGHTSPEED TKL, per Kabel oder Empfaenger): nur abfragen, ob Per-Key-Beleuchtung da ist
        if vid == LOGITECH && d.usage_page() == 0xFF00 && d.usage() == 0x0002 && !LOGI_KB.iter().any(|k| k.0 == pid) {
            let found = api.open_path(d.path()).ok().and_then(|h| hidpp_probe(&h));
            let _ = writeln!(rep, "{:04x}:{:04x} Logitech HID++ usage=ff00/0002 {}\n    -> {}", vid, pid, d.path().to_string_lossy(),
                found.as_ref().map_or("keine Per-Key-Beleuchtung (0x8081) gefunden".to_string(), |(h, n)| format!("{n}: Geraet 0x{:02X}, 0x8081 an Index {}, 0x8071 an Index {} (ungetestet)", h.idx, h.perkey, h.rgb)));
            // nur TKL-Modelle: das Layout hat dann keinen Ziffernblock (Vollformat-Modelle per HID++ sind noch nicht eingebaut)
            if let Some((h, n)) = found.filter(|(_, n)| n.contains("TKL") || pid == 0xC355) {
                let name = if n.is_empty() { "Logitech G515 TKL".to_string() } else if n.starts_with("Logitech") { n } else { format!("Logitech {n}") };
                cands.push(Candidate { path: d.path().to_owned(), name, proto: Proto::LogiTkl, model: Some(0), strict: true, known: true, key: (vid, pid),
                    status: "Noch nicht getestet", tid: 0, rows: 6, cols: 22, path2: None, hidpp: Some(h) });
            }
            continue;
        }
        let nice = |fallback: &str| {
            let n = format!("{} {}", d.manufacturer_string().unwrap_or("").trim(), d.product_string().unwrap_or("").trim()).trim().to_string();
            // viele Geraete melden den Hersteller schon im Produktnamen
            let n = match (d.manufacturer_string(), d.product_string()) { (Some(m), Some(p)) if !m.is_empty() && p.starts_with(m) => p.trim().to_string(), _ => n };
            if n.is_empty() { format!("{fallback} {:04X}:{:04X}", vid, pid) } else { n }
        };
        if d.usage_page() == 1 && d.usage() == 6 && !kbs.iter().any(|k| k.0 == (vid, pid)) { kbs.push(((vid, pid), nice("Tastatur"))); }
        if d.usage_page() == 1 && d.usage() == 2 && !mice.iter().any(|k| k.0 == (vid, pid)) { mice.push(((vid, pid), nice("Maus"), d.path().to_owned())); }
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
        cands.push(Candidate { path: d.path().to_owned(), name, proto, model: m, strict: st, known: known.is_some() || rz.is_some(), key: (vid, pid), status, tid, rows, cols, path2: None, hidpp: None });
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
            status: "Noch nicht getestet", tid: 0, rows: 6, cols: 22, path2: ctl.map(|c| c.2.clone()), hidpp: None });
    }
    if !cands.iter().any(|c| c.model.is_some()) {
        rep.push_str("\nKeine unterstuetzte Tastatur gefunden.\n");
    }
    // pro Geraet nur das beste Interface (exakt antwortend zuerst)
    cands.sort_by_key(|c| std::cmp::Reverse((c.model.is_some(), c.strict)));
    let mut seen = Vec::new();
    cands.retain(|c| { let new = !seen.contains(&c.key); seen.push(c.key); new });
    let skip: Vec<(u16, u16)> = cands.iter().map(|c| c.key).collect();
    let others = crate::generic::collect(&api, &kbs, &mice, &skip);
    for o in &others { let _ = writeln!(rep, "Ohne Lichtsteuerung: {} ({:04x}:{:04x}) {:?}{}", o.name, o.key.0, o.key.1, o.kind, if o.kind == crate::generic::GKind::Mouse { format!(", {} Tasten, Rad {}", o.buttons, o.wheel) } else { String::new() }); }
    (cands, others, rep)
}

// ---------- Diagnose (Debug-Tab) ----------
/// Ergebnis einer Diagnose-Abfrage. Es werden nur dokumentierte, lesende Befehle gesendet (keine Firmware-Aenderung).
pub enum Comm { Ok(f32, String), Fail(String), WriteOnly }
pub struct DiagOut { pub comm: Comm, pub fw: Vec<(String, String)>, pub log: Vec<String> }

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ") }

fn run_diag(dev: &HidDevice, proto: Proto, tid: u8, hidpp: Option<&Hidpp>) -> DiagOut {
    let (mut fw, mut log) = (vec![], vec![]);
    let t0 = std::time::Instant::now();
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f32() * 1000.;
    let comm = match (proto, hidpp) {
        (Proto::Razer, _) => { // OpenRazer: Firmware-Version (Klasse 0x00, Befehl 0x81) und Seriennummer (0x82) lesen
            log.push(format!("Razer: Firmware-Abfrage gesendet (Klasse 0x00, Befehl 0x81, Transaction-ID 0x{tid:02X})"));
            match razer_send(dev, &razer_report(tid, 0x00, 0x81, &[0, 0])) {
                Ok(r) => {
                    let t = ms(t0);
                    log.push(format!("Razer: Antwort Status 0x{:02X}: {}", r[1], hex(&r[..12])));
                    if r[1] == 0x02 && r[8] == 0x81 {
                        fw.push(("Firmware-Version".into(), format!("{}.{}", r[9], r[10])));
                        if let Ok(s) = razer_send(dev, &razer_report(tid, 0x00, 0x82, &[0; 22])) {
                            let serial: String = s[9..31].iter().take_while(|&&c| c != 0).filter(|c| c.is_ascii_graphic()).map(|&c| c as char).collect();
                            if s[1] == 0x02 && !serial.is_empty() { fw.push(("Seriennummer (Gerät)".into(), serial)); }
                        }
                        Comm::Ok(t, "Firmware-Abfrage beantwortet".into())
                    } else { Comm::Fail(format!("Antwort mit Status 0x{:02X} statt 0x02 (Erfolg)", r[1])) }
                }
                Err(e) => Comm::Fail(e),
            }
        }
        (Proto::Sino, _) => { // dieselbe harmlose Abfrage wie beim Scan (Report 6)
            log.push("Sinowealth: Abfrage Report 6 gesendet".into());
            let mut q = [0u8; SIZE];
            q[..8].copy_from_slice(&QUERY);
            match dev.send_feature_report(&q).and_then(|_| { let mut r = [0u8; SIZE]; r[0] = 0x06; dev.get_feature_report(&mut r).map(|n| (n, r)) }) {
                Ok((n, r)) => {
                    log.push(format!("Sinowealth: Antwort {n} Byte: {}", hex(&r[..n.min(16)])));
                    if n >= 14 && r[..8] == QUERY { Comm::Ok(ms(t0), "Abfrage exakt wie erwartet beantwortet".into()) }
                    else { Comm::Fail(format!("abweichende Antwort ({n} Byte)")) }
                }
                Err(e) => Comm::Fail(e.to_string()),
            }
        }
        (Proto::LogiTkl, Some(h)) => { // HID++ 2.0: Root-Ping (Protokollversion), Firmware ueber Feature 0x0003
            log.push(format!("HID++: Ping an Gerät 0x{:02X} gesendet", h.idx));
            match hpp(dev, h.idx, 0, 1, &[0, 0, 0x5A], 300) {
                Ok(r) => {
                    let t = ms(t0);
                    log.push(format!("HID++: Antwort {}", hex(&r[..8])));
                    fw.push(("Protokoll".into(), format!("HID++ {}.{}", r[4], r[5])));
                    if let Some(f) = hpp_feature(dev, h.idx, 0x0003, 200) {
                        let n = hpp(dev, h.idx, f, 0, &[], 200).map_or(0, |r| r[4]);
                        for e in 0..n.min(8) {
                            let Ok(r) = hpp(dev, h.idx, f, 1, &[e], 200) else { continue };
                            let kind = match r[4] & 0x0F { 0 => "Firmware", 1 => "Bootloader", 2 => "Hardware", _ => "Sonstiges" };
                            let prefix: String = r[5..8].iter().filter(|c| c.is_ascii_graphic()).map(|&c| c as char).collect();
                            fw.push((format!("{kind} ({})", e), format!("{prefix} {:02X}.{:02X} Build {:04X}", r[8], r[9], u16::from_be_bytes([r[10], r[11]]))));
                        }
                    } else { log.push("HID++: Feature 0x0003 (Firmware-Info) nicht vorhanden".into()); }
                    Comm::Ok(t, format!("Ping beantwortet (Gerät 0x{:02X})", h.idx))
                }
                Err(e) => Comm::Fail(if e == 0 { "keine Antwort (Zeitüberschreitung) – Tastatur im Ruhezustand?".into() } else { format!("Fehlercode 0x{e:02X}") }),
            }
        }
        _ => Comm::WriteOnly, // ROCCAT-Maus, Logitech G810-Protokoll: nur Schreiben, keine dokumentierte Abfrage
    };
    DiagOut { comm, fw, log }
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
    pub key: (u16, u16),
    pub wireless: bool, // HID++ ueber LIGHTSPEED-Empfaenger
    diag: Arc<Mutex<Option<std::sync::mpsc::Sender<DiagOut>>>>,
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

// ---------- Logitech HID++ 2.0 (G515 LIGHTSPEED TKL) ----------
// Quelle: Solaar (offenes Linux-Tool). Lange Reports 0x11 (20 Byte): [0x11, Geraet, Feature-Index, Funktion<<4 | SWID, Daten...].
// Geraet 0xFF = per Kabel, 1..6 = Platz am LIGHTSPEED-Empfaenger. Feature-Indizes fragt man ueber Root (Index 0) ab.
const SWID: u8 = 0x0D;
const F_NAME: u16 = 0x0005;
const F_RGB: u16 = 0x8071; // RGB-Effekte: Software-Kontrolle an/aus
const F_PERKEY: u16 = 0x8081; // Per-Key-Beleuchtung v2
const F_PROFILES: u16 = 0x8100;
const F_PROFILE_MGMT: u16 = 0x8101;
const IO_ERR: u8 = 0xFE;

/// Ein HID++-Geraet: Index, gefundene Feature-Indizes und welche Tasten-Zonen es gibt (Bitmaske, Bit i = Zone i).
#[derive(Clone, Copy)]
pub struct Hidpp { idx: u8, perkey: u8, rgb: u8, prof: Option<(u8, bool)>, zones: [u8; 42] }

fn hpp(dev: &HidDevice, idx: u8, feat: u8, func: u8, args: &[u8], wait_ms: u64) -> Result<[u8; 20], u8> {
    let mut b = [0u8; 20];
    b[..4].copy_from_slice(&[0x11, idx, feat, func << 4 | SWID]);
    b[4..4 + args.len()].copy_from_slice(args);
    'retry: for attempt in 0..4u64 {
        dev.write(&b).map_err(|_| IO_ERR)?;
        let t0 = std::time::Instant::now();
        loop {
            let left = wait_ms.saturating_sub(t0.elapsed().as_millis() as u64);
            if left == 0 { return Err(0); }
            let mut r = [0u8; 20];
            let n = dev.read_timeout(&mut r, left as i32).map_err(|_| IO_ERR)?;
            if n == 0 { return Err(0); }
            if r[1] != idx { continue; }
            if r[2] == feat && r[3] == b[3] { return Ok(r); }
            if r[2] == 0xFF && r[3] == feat && r[4] == b[3] { // HID++-2.0-Fehler; 0x08 = beschaeftigt -> kurz warten
                if r[5] == 0x08 && attempt < 3 { thread::sleep(Duration::from_millis(30 * (attempt + 1))); continue 'retry; }
                return Err(r[5]);
            }
        }
    }
    Err(0)
}

fn hpp_feature(dev: &HidDevice, idx: u8, id: u16, wait_ms: u64) -> Option<u8> {
    hpp(dev, idx, 0, 0, &[(id >> 8) as u8, id as u8], wait_ms).ok().map(|r| r[4]).filter(|&i| i != 0)
}

fn hpp_name(dev: &HidDevice, idx: u8) -> Option<String> {
    let f = hpp_feature(dev, idx, F_NAME, 150)?;
    let len = hpp(dev, idx, f, 0, &[], 150).ok()?[4] as usize;
    let mut name = Vec::new();
    while name.len() < len.min(64) {
        let r = hpp(dev, idx, f, 1, &[name.len() as u8], 150).ok()?;
        let part: Vec<u8> = r[4..].iter().copied().take_while(|&c| c != 0).collect();
        if part.is_empty() { break; }
        name.extend(part);
    }
    Some(String::from_utf8_lossy(&name[..name.len().min(len)]).trim().to_string())
}

/// Harmlos: fragt nur Feature-Indizes, Namen und Tasten-Zonen ab (keine Farben, keine Einstellungen).
fn hidpp_probe(dev: &HidDevice) -> Option<(Hidpp, String)> {
    for idx in [0xFFu8, 1, 2, 3, 4, 5, 6] {
        let Some(perkey) = hpp_feature(dev, idx, F_PERKEY, 120) else { continue };
        let rgb = hpp_feature(dev, idx, F_RGB, 150)?;
        let prof = hpp_feature(dev, idx, F_PROFILE_MGMT, 150).map(|i| (i, true)).or_else(|| hpp_feature(dev, idx, F_PROFILES, 150).map(|i| (i, false)));
        let mut zones = [0u8; 42];
        for page in 0..3u8 {
            if let Ok(r) = hpp(dev, idx, perkey, 0, &[0, 0, page], 150) { zones[page as usize * 14..page as usize * 14 + 14].copy_from_slice(&r[6..20]); }
        }
        return Some((Hidpp { idx, perkey, rgb, prof, zones }, hpp_name(dev, idx).unwrap_or_default()));
    }
    None
}

impl Hidpp {
    fn has(&self, z: u8) -> bool { self.zones.iter().all(|&b| b == 0) || (self.zones[z as usize / 8] >> (z % 8)) & 1 == 1 }
    /// Software-Kontrolle uebernehmen (wie Solaar): Onboard-Profile in den Host-Modus, dann 0x8071 SetSWControl(3, 4).
    fn claim(&self, dev: &HidDevice) -> Result<(), String> {
        match self.prof { Some((i, true)) => { let _ = hpp(dev, self.idx, i, 6, &[0x05], 300); } Some((i, false)) => { let _ = hpp(dev, self.idx, i, 1, &[0x02], 300); } None => {} }
        hpp(dev, self.idx, self.rgb, 5, &[0x01, 0x03, 0x04], 300).map(|_| ()).map_err(|e| format!("Logitech: Software-Kontrolle abgelehnt (Fehler 0x{e:02X})"))
    }
    /// Kontrolle zurueckgeben: Tastatur zeigt wieder ihre eigene Beleuchtung.
    fn release(&self, dev: &HidDevice) {
        let _ = hpp(dev, self.idx, self.rgb, 5, &[0x01, 0x00, 0x00], 300);
        match self.prof { Some((i, true)) => { let _ = hpp(dev, self.idx, i, 6, &[0x03], 300); } Some((i, false)) => { let _ = hpp(dev, self.idx, i, 1, &[0x01], 300); } None => {} }
    }
}

/// LED-Index (USB-HID-Tastencode) -> HID++-Zone: Buchstaben bis Menue = Code - 3, Strg/Shift/Alt/Win = Code - 0x78.
fn hidpp_zone(usage: u8) -> Option<u8> {
    match usage { 0x04..=0x65 => Some(usage - 3), 0xE0..=0xE7 => Some(usage - 0x78), _ => None }
}

/// Pakete fuer einen Frame: nur geaenderte Tasten; gleiche Farben (ab 4 Tasten) gebuendelt mit Funktion 6 (13 Zonen je Paket),
/// der Rest mit Funktion 1 (4 Tasten je Paket). Danach Funktion 7 = Frame anzeigen.
fn hidpp_packets(h: &Hidpp, prev: Option<&[Rgb]>, colors: &[Rgb]) -> Vec<(u8, Vec<u8>)> {
    let mut groups: Vec<(Rgb, Vec<u8>)> = vec![];
    for (a, b) in LOGI_USAGES {
        for u in a..=b {
            let c = colors.get(u as usize).copied().unwrap_or([0; 3]);
            if prev.is_some_and(|p| p.get(u as usize) == Some(&c)) { continue; }
            let Some(mut z) = hidpp_zone(u) else { continue };
            if u == 0x48 && !h.has(z) && h.has(155) { z = 155; } // Pause liegt je nach Modell auf Zone 69 oder 155
            if !h.has(z) { continue; }
            match groups.iter_mut().find(|g| g.0 == c) { Some(g) => g.1.push(z), None => groups.push((c, vec![z])) }
        }
    }
    let (mut out, mut single) = (vec![], vec![]);
    for (c, zs) in groups {
        if zs.len() > 3 { for ch in zs.chunks(13) { let mut p = c.to_vec(); p.extend_from_slice(ch); out.push((6, p)); } }
        else { for z in zs { single.extend_from_slice(&[z, c[0], c[1], c[2]]); } }
    }
    for ch in single.chunks(16) { out.push((1, ch.to_vec())); }
    out.push((7, vec![0]));
    out
}

/// false = Verbindung weg. Fehler einzelner Pakete (z. B. Tastatur schlaeft) erzwingen beim naechsten Frame ein volles Neusenden.
fn hidpp_frame(dev: &HidDevice, h: &Hidpp, prev: &mut Option<Vec<Rgb>>, colors: &[Rgb]) -> bool {
    let mut ok = true;
    for (func, args) in hidpp_packets(h, prev.as_deref(), colors) {
        match hpp(dev, h.idx, h.perkey, func, &args, 200) { Ok(_) => {} Err(IO_ERR) => return false, Err(_) => ok = false }
    }
    *prev = ok.then(|| colors.to_vec());
    true
}

fn send(dev: &HidDevice, dev2: Option<&HidDevice>, proto: Proto, geo: (u8, u8, u8), colors: &[Rgb]) -> bool {
    match proto {
        Proto::LogiTkl => true, // eigener Weg im Sende-Thread (braucht den vorigen Frame)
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
        let hidpp = match &c.hidpp { Some(h) => { h.claim(&dev)?; Some(*h) } None => None };
        let geo = (c.tid, c.rows, c.cols); // Razer: Transaction-ID und Matrixgroesse
        let frame = Arc::new(Mutex::new(Frame { colors: vec![[0; 3]; NLED], gen: 0 }));
        let diag: Arc<Mutex<Option<std::sync::mpsc::Sender<DiagOut>>>> = Arc::new(Mutex::new(None));
        let (run, dead) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let th = {
            let (frame, run, dead, diag) = (frame.clone(), run.clone(), dead.clone(), diag.clone());
            thread::spawn(move || {
                let (mut sent, mut last) = (u64::MAX, std::time::Instant::now());
                let mut prev: Option<Vec<Rgb>> = None; // HID++: zuletzt gesendeter Frame (nur Aenderungen senden)
                while run.load(Relaxed) {
                    // Diagnose laeuft hier im Sende-Thread: so kommt sie nie den Farb-Frames in die Quere
                    let req = diag.lock().unwrap().take();
                    if let Some(tx) = req { let _ = tx.send(run_diag(&dev, proto, geo.0, hidpp.as_ref())); }
                    thread::sleep(Duration::from_millis(8));
                    let (colors, gen) = { let g = frame.lock().unwrap(); (g.colors.clone(), g.gen) };
                    let keepalive = !matches!(proto, Proto::Razer | Proto::Logitech | Proto::LogiTkl) && last.elapsed() > Duration::from_millis(500);
                    if gen != sent || keepalive {
                        let ok = match &hidpp { Some(h) => hidpp_frame(&dev, h, &mut prev, &colors), None => send(&dev, dev2.as_ref(), proto, geo, &colors) };
                        if !ok { dead.store(true, Relaxed); return; }
                        sent = gen;
                        last = std::time::Instant::now();
                    }
                }
                // Razer bleibt sonst im letzten Frame: zurueck auf Spektrum-Effekt (Sino/Maus: Geraet schliessen reicht)
                if proto == Proto::Razer { let _ = razer_send(&dev, &razer_report(geo.0, 0x0F, 0x02, &[0x01, 0x05, 0x03, 0, 0, 0])); }
                if let Some(h) = &hidpp { h.release(&dev); } // G515: zurueck zur eigenen Beleuchtung
            })
        };
        let nled = match proto { Proto::Sino => SINO_NLED, Proto::Razer | Proto::Logitech | Proto::LogiTkl => NLED, Proto::Mouse => 2 };
        let wireless = c.hidpp.is_some_and(|h| h.idx != 0xFF);
        Ok(Kb { frame, run, dead, th: Some(th), name: c.name.clone(), proto, nled, status: c.status, key: c.key, wireless, diag })
    }

    /// Diagnose anfordern; das Ergebnis kommt ueber den Kanal (die UI blockiert nicht).
    pub fn diag(&self) -> std::sync::mpsc::Receiver<DiagOut> {
        let (tx, rx) = std::sync::mpsc::channel();
        *self.diag.lock().unwrap() = Some(tx);
        rx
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
    fn hidpp_pakete_wie_solaar() {
        let h = super::Hidpp { idx: 0xFF, perkey: 0x0A, rgb: 0x09, prof: None, zones: [0; 42] }; // leere Maske = alle Zonen
        let mut colors = vec![[0u8; 3]; super::NLED];
        colors[0x04] = [1, 2, 3]; // A -> Zone 1
        colors[0xE0] = [4, 5, 6]; // linke Strg -> Zone 104
        let p = super::hidpp_packets(&h, None, &colors);
        assert!(p.iter().any(|(f, a)| *f == 1 && a.windows(4).any(|w| w == [1, 1, 2, 3])), "A einzeln mit Funktion 1");
        assert!(p.iter().any(|(f, a)| *f == 1 && a.windows(4).any(|w| w == [104, 4, 5, 6])), "Strg = Code - 0x78");
        assert!(p.iter().filter(|(f, _)| *f == 6).all(|(_, a)| a.len() <= 16 && a[..3] == [0, 0, 0]), "schwarze Tasten gebuendelt, max. 13 Zonen");
        assert_eq!(p.last().unwrap(), &(7, vec![0]), "zum Schluss Frame anzeigen");
        // naechster Frame: nur die geaenderte Taste
        let mut next = colors.clone();
        next[0x05] = [9, 9, 9];
        let q = super::hidpp_packets(&h, Some(&colors), &next);
        assert_eq!(q, vec![(1, vec![2, 9, 9, 9]), (7, vec![0])]);
    }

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
