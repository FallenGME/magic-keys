//! Debug-Tab: Geraete-Diagnose. Liest nur, was das Geraet ueber dokumentierte Befehle preisgibt (nichts wird erfunden,
//! keine Firmware wird veraendert). Tasten werden nur waehrend eines ausdruecklich gestarteten Tests erfasst; im Protokoll
//! landen dabei nur die abgefragten Testtasten, nie andere Eingaben.
use super::*;
use std::collections::HashSet;
use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, PartialEq)]
pub enum Cat { Geraet, Schnittstelle, Firmware, Funktion, Taste, Rgb, Helligkeit, Kommunikation, Test }
pub const CATS: [Cat; 9] = [Cat::Geraet, Cat::Schnittstelle, Cat::Firmware, Cat::Funktion, Cat::Taste, Cat::Rgb, Cat::Helligkeit, Cat::Kommunikation, Cat::Test];
impl Cat {
    pub fn name(self) -> &'static str {
        match self { Cat::Geraet => "Gerät", Cat::Schnittstelle => "Schnittstelle", Cat::Firmware => "Firmware", Cat::Funktion => "Funktion", Cat::Taste => "Taste",
            Cat::Rgb => "RGB", Cat::Helligkeit => "Helligkeit", Cat::Kommunikation => "Kommunikation", Cat::Test => "Test" }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum St { Passed, Failed, Warning, Unsupported, Skipped, Manual, Running }
impl St {
    fn label(self) -> &'static str {
        match self { St::Passed => "Bestanden", St::Failed => "Fehlgeschlagen", St::Warning => "Warnung", St::Unsupported => "Nicht unterstützt", St::Skipped => "Übersprungen", St::Manual => "Bestätigung nötig", St::Running => "Läuft …" }
    }
    fn id(self) -> &'static str {
        match self { St::Passed => "passed", St::Failed => "failed", St::Warning => "warning", St::Unsupported => "unsupported", St::Skipped => "skipped", St::Manual => "manual_confirmation", St::Running => "running" }
    }
    fn color(self) -> u32 { match self { St::Passed => OK, St::Failed => 0xe5534b, St::Warning => WARN, St::Manual => 0x6ea8ff, _ => MUTED } }
}

pub struct TestRes { pub id: &'static str, pub name: &'static str, pub st: St, pub found: String, pub next: String }

#[derive(Clone, Copy, PartialEq)]
pub enum Dev { Kb, Mouse, G15, Gen }

pub struct KeyTest { multi: bool, poller: keys::Poller, down: HashSet<String>, seen_down: HashSet<String>, seen_up: HashSet<String>, targets: Vec<&'static str>, idx: usize, max_simul: usize, others: usize, last: Instant }
pub enum Manual { Keys(KeyTest), Rgb { step: usize, ok: Vec<bool> }, Bright { step: usize, g15_old: Option<u8> } }

const RGB_STEPS: [(&str, Rgb); 4] = [("Rot", [255, 0, 0]), ("Grün", [0, 255, 0]), ("Blau", [0, 0, 255]), ("Weiß", [255, 255, 255])];
const COMBOS: [(&str, &[&str]); 2] = [("W, A, S und D gleichzeitig halten", &["w", "a", "s", "d"]), ("Strg links + Shift links + K gleichzeitig", &["lctrl", "lshift", "k"])];

#[derive(Default)]
pub struct Dbg {
    pub log: Vec<(String, Cat, String)>,
    pub filter: Option<Cat>,
    pub results: Vec<TestRes>,
    pub info: Vec<(String, String)>,
    pub fw: Vec<(String, String)>,
    pub fw_note: String,
    pub dev: Option<Dev>,
    pending: Option<(Receiver<kb::DiagOut>, Instant, bool)>, // (Antwortkanal, Start, volle Diagnose?)
    pub manual: Option<Manual>,
    pub msg: String,
    pub when: String,
}

#[repr(C)]
#[derive(Default)]
struct SystemTime { y: u16, mo: u16, dow: u16, d: u16, h: u16, mi: u16, s: u16, ms: u16 }
#[link(name = "kernel32")]
extern "system" { fn GetLocalTime(t: *mut SystemTime); }
fn local() -> SystemTime { let mut t = SystemTime::default(); unsafe { GetLocalTime(&mut t) }; t }
fn clock() -> String { let t = local(); format!("{:02}:{:02}:{:02}.{:03}", t.h, t.mi, t.s, t.ms) }
fn stamp() -> String { let t = local(); format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s) }
fn file_stamp() -> String { let t = local(); format!("{}{:02}{:02}_{:02}{:02}{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s) }

impl Studio {
    pub fn dlog(&mut self, cat: Cat, msg: impl Into<String>) {
        self.dbg.log.push((clock(), cat, msg.into()));
        if self.dbg.log.len() > 400 { self.dbg.log.drain(..100); }
    }

    fn dbg_target(&self) -> Dev { match self.page { 2 => Dev::Mouse, 3 => Dev::G15, 4 => Dev::Gen, _ => Dev::Kb } }
    /// Maus (gesteuert oder ohne Lichtsteuerung): keine Tastatur-Tasten.
    fn is_mouse(&self, d: Dev) -> bool { d == Dev::Mouse || (d == Dev::Gen && self.gen_cur().is_some_and(|g| g.kind == crate::generic::GKind::Mouse)) }
    fn dev_name(&self, d: Dev) -> Option<String> {
        match d { Dev::Kb => self.kb.as_ref().map(|k| k.name.clone()), Dev::Mouse => self.mouse.as_ref().map(|k| k.name.clone()), Dev::G15 => self.g15.as_ref().map(|g| g.name.to_string()), Dev::Gen => self.gen_cur().map(|g| g.name.clone()) }
    }
    fn dev_caps(&self, d: Dev) -> Vec<(&'static str, &'static str, &'static str)> {
        match d { Dev::Kb => self.kb.as_ref().map(|k| k.proto.caps(k.status)), Dev::Mouse => self.mouse.as_ref().map(|k| k.proto.caps(k.status)), Dev::G15 => self.g15.as_ref().map(|g| g.caps()), Dev::Gen => self.gen_cur().map(|g| Self::gen_caps(g, self.gen_model(g).is_some())) }.unwrap_or_default()
    }
    fn has_rgb(&self, d: Dev) -> bool { d != Dev::G15 && d != Dev::Gen }

    /// Geraeteinformationen aus der Windows-Geraeteliste (es wird dabei nichts an das Geraet gesendet).
    fn dbg_info(&mut self, d: Dev) {
        let (key, proto, wireless, status) = match d {
            Dev::Kb => self.kb.as_ref().map(|k| (k.key, format!("{:?}", k.proto), k.wireless, k.status)),
            Dev::Mouse => self.mouse.as_ref().map(|k| (k.key, format!("{:?}", k.proto), false, k.status)),
            Dev::G15 => self.g15.as_ref().map(|g| ((0x046D, g.pid), "G15".to_string(), false, "Noch nicht getestet")),
            Dev::Gen => self.gen_cur().map(|g| (g.key, "Gen".to_string(), false, "Ohne Lichtsteuerung")),
        }.unwrap_or(((0, 0), String::new(), false, ""));
        let proto_name = match proto.as_str() {
            "Razer" => "Razer Chroma (90-Byte-Feature-Reports, Quelle OpenRazer)", "Sino" => "Sinowealth Report 6 (RAM-Direktmodus)",
            "Mouse" => "ROCCAT Direktmodus (nur Schreiben)", "Logitech" => "Logitech G810-Protokoll (Reports 0x11/0x12, nur Schreiben)",
            "LogiTkl" => "Logitech HID++ 2.0 (Per-Key 0x8081)", "G15" => "Logitech G15 Feature-Report 0x02", "Gen" => "Kein Lichtprotokoll bekannt (nur Windows-Eingabe, es wird nichts gesendet)", _ => "Nicht verfügbar" };
        let na = || "Nicht verfügbar".to_string();
        let mut info = vec![("Modell".to_string(), self.dev_name(d).unwrap_or_else(na))];
        let mut ifs = vec![];
        let (mut manu, mut prod, mut serial, mut rel, mut bus) = (None, None, None, None, None);
        if let Ok(api) = hidapi::HidApi::new() {
            for x in api.device_list().filter(|x| (x.vendor_id(), x.product_id()) == key) {
                manu = manu.or(x.manufacturer_string().filter(|s| !s.is_empty()).map(String::from));
                prod = prod.or(x.product_string().filter(|s| !s.is_empty()).map(String::from));
                serial = serial.or(x.serial_number().filter(|s| !s.is_empty()).map(String::from));
                rel = rel.or(Some(x.release_number()));
                bus = bus.or(Some(format!("{:?}", x.bus_type())));
                ifs.push(format!("Interface {} · Usage {:04X}/{:04X}", x.interface_number(), x.usage_page(), x.usage()));
            }
        }
        info.push(("Hersteller".into(), manu.unwrap_or_else(na)));
        info.push(("USB-Produktname".into(), prod.unwrap_or_else(na)));
        info.push(("Vendor ID (VID)".into(), format!("0x{:04X}", key.0)));
        info.push(("Product ID (PID)".into(), format!("0x{:04X}", key.1)));
        info.push(("Geräte-ID".into(), format!("{:04X}:{:04X}", key.0, key.1)));
        info.push(("Seriennummer (USB)".into(), serial.unwrap_or_else(na)));
        info.push(("USB-Geräteversion (bcdDevice)".into(), rel.map_or_else(na, |r| format!("{:X}.{:02X}", r >> 8, r & 0xFF))));
        info.push(("Verbindung".into(), if wireless { "Funk über LIGHTSPEED-Empfänger".into() } else { bus.map_or_else(na, |b| if b == "Usb" { "USB".into() } else { b }) }));
        info.push(("Protokoll".into(), proto_name.into()));
        info.push(("Einstufung".into(), status.into()));
        info.push(("Status".into(), if self.dev_name(d).is_some() { "Verbunden".into() } else { "Getrennt".into() }));
        info.push((format!("HID-Schnittstellen ({})", ifs.len()), if ifs.is_empty() { na() } else { ifs.join("\n") }));
        self.dlog(Cat::Schnittstelle, format!("{} HID-Schnittstelle(n) für {:04X}:{:04X} erkannt", ifs.len(), key.0, key.1));
        self.dbg.info = info;
    }

    /// Diagnose an das Geraet schicken (laeuft im Sende-Thread bzw. bei der G15 direkt; kurz).
    fn dbg_request(&mut self, d: Dev, full: bool) {
        let rx = match d {
            Dev::Kb => self.kb.as_ref().map(|k| k.diag()),
            Dev::Mouse => self.mouse.as_ref().map(|k| k.diag()),
            Dev::G15 => self.g15.as_mut().map(|g| { let (tx, rx) = std::sync::mpsc::channel(); let _ = tx.send(g.diag()); rx }),
            Dev::Gen => {
                if full {
                    self.res("comm", "Kommunikation testen", St::Unsupported, "Kein Lichtprotokoll bekannt – an das Gerät wird nichts gesendet", "");
                    self.res("fw", "Firmwareinformationen abfragen", St::Unsupported, "Ohne bekanntes Protokoll nicht abfragbar", "");
                }
                self.dbg.fw_note = "Ohne bekanntes Protokoll liest Magic Keys keine Firmware aus.".into();
                None
            }
        };
        if let Some(rx) = rx { self.dbg.pending = Some((rx, Instant::now(), full)); self.dlog(Cat::Kommunikation, "Diagnose-Abfrage an das Gerät gesendet"); }
    }

    /// Beim Oeffnen des Debug-Tabs: Geraeteinformationen und Firmware lesen.
    pub fn dbg_open(&mut self) {
        let d = self.dbg_target();
        if self.dbg.dev == Some(d) && !self.dbg.info.is_empty() { return; }
        self.dbg = Dbg { log: std::mem::take(&mut self.dbg.log), filter: self.dbg.filter, ..Default::default() };
        self.dbg.dev = Some(d);
        if self.dev_name(d).is_none() { return; }
        self.dbg_info(d);
        self.dbg_request(d, false);
    }

    fn res(&mut self, id: &'static str, name: &'static str, st: St, found: impl Into<String>, next: impl Into<String>) {
        let r = TestRes { id, name, st, found: found.into(), next: next.into() };
        self.dlog(Cat::Test, format!("{}: {}", r.name, r.st.label()));
        match self.dbg.results.iter_mut().find(|x| x.id == id) { Some(x) => *x = r, None => self.dbg.results.push(r) }
    }

    pub fn dbg_run(&mut self) {
        let d = self.dbg_target();
        self.dbg_stop_manual();
        self.dbg.results.clear();
        self.dbg.when = stamp();
        self.dlog(Cat::Test, "Komplette Diagnose gestartet");
        let Some(name) = self.dev_name(d) else {
            self.res("detect", "Gerät erkennen", St::Failed, "Kein Gerät auf dieser Seite verbunden", "Gerät anschließen und oben „Scannen“ klicken");
            return;
        };
        self.dbg.dev = Some(d);
        self.res("detect", "Gerät erkennen", St::Passed, name.clone(), "");
        let dead = match d { Dev::Kb => self.kb.as_ref().is_some_and(|k| k.dead.load(std::sync::atomic::Ordering::Relaxed)), Dev::Mouse => self.mouse.as_ref().is_some_and(|k| k.dead.load(std::sync::atomic::Ordering::Relaxed)), Dev::G15 => self.g15.as_ref().is_some_and(|g| g.dead), Dev::Gen => false };
        if dead { self.res("link", "Verbindung überprüfen", St::Failed, "Letztes Senden ist fehlgeschlagen", "USB-Kabel prüfen, dann „Scannen“"); }
        else { self.res("link", "Verbindung überprüfen", St::Passed, "Gerät geöffnet, letztes Senden erfolgreich", ""); }
        self.dbg_info(d);
        let n = self.dbg.info.iter().filter(|x| x.1 != "Nicht verfügbar").count();
        self.res("info", "Geräteinformationen auslesen", St::Passed, format!("{n} von {} Angaben verfügbar", self.dbg.info.len()), "");
        let nif = self.dbg.info.last().filter(|x| x.1 != "Nicht verfügbar").map_or(0, |x| x.1.lines().count());
        self.res("hid", "HID-Schnittstellen prüfen", if nif > 0 { St::Passed } else { St::Warning }, format!("{nif} Schnittstelle(n) in der Windows-Geräteliste"), if nif > 0 { "" } else { "Gerät neu anstecken" });
        let caps = self.dev_caps(d);
        let no = caps.iter().filter(|c| c.1 == "Nicht unterstützt").count();
        self.res("caps", "Unterstützte Funktionen ermitteln", St::Passed, format!("{} von {} Funktionen nutzbar, {no} nicht unterstützt (siehe Funktionsanalyse)", caps.len() - no, caps.len()), "");
        for c in &caps { let line = format!("{}: {} – {}", c.0, c.1, c.2); self.dlog(Cat::Funktion, line); }
        self.res("fw", "Firmwareinformationen abfragen", St::Running, "Warte auf Antwort …", "");
        self.res("comm", "Kommunikation testen", St::Running, "Warte auf Antwort …", "");
        self.dbg_request(d, true);
        if self.is_mouse(d) { self.res("keys", "Tastensignale", St::Unsupported, "Maus: keine Tastatur-Tasten", ""); }
        else if d == Dev::G15 { self.res("keys", "Tastensignale", St::Manual, "Halbautomatischer Test", "„Tastentest“ starten (Tasten laufen über die normale Windows-Eingabe)"); }
        else { self.res("keys", "Tastensignale", St::Manual, "Halbautomatischer Test", "„Tastentest“ und „Mehrtasten-Test“ starten"); }
        if self.has_rgb(d) { self.res("rgb", "RGB-Kommunikation", St::Manual, "Testfarben werden erst nach Klick gesendet", "„RGB-Test“ starten und Farben bestätigen"); }
        else { self.res("rgb", "RGB-Kommunikation", St::Unsupported, "Gerät hat keine RGB-LEDs", ""); }
        if d == Dev::Gen { self.res("bright", "LED-Helligkeit", St::Unsupported, "Ohne Lichtsteuerung", ""); return; }
        self.res("bright", "LED-Helligkeit", St::Manual, if d == Dev::G15 { "Hardware-Stufen" } else { "Software-Helligkeit (keine Geräte-Einstellung)" }, "„Helligkeitstest“ starten");
    }

    /// Wird im Takt aufgerufen: Antworten abholen, Tastentest auswerten. true = neu zeichnen.
    pub fn dbg_tick(&mut self) -> bool {
        let mut dirty = false;
        if self.dbg.manual.is_some() && (self.sect != 6 || self.dbg.dev != Some(self.dbg_target())) { self.dbg_stop_manual(); dirty = true; }
        if let Some((rx, t0, full)) = &self.dbg.pending {
            let full = *full;
            match rx.try_recv() {
                Ok(out) => { self.dbg.pending = None; self.dbg_apply(out, full); dirty = true; }
                Err(std::sync::mpsc::TryRecvError::Empty) if t0.elapsed() < Duration::from_secs(4) => {}
                _ => {
                    self.dbg.pending = None;
                    self.dlog(Cat::Kommunikation, "Zeitüberschreitung: keine Diagnose-Antwort");
                    if full {
                        self.res("comm", "Kommunikation testen", St::Failed, "Zeitüberschreitung (4 s)", "Gerät neu anstecken, andere Software (Synapse, G HUB) schließen");
                        self.res("fw", "Firmwareinformationen abfragen", St::Failed, "keine Antwort", "");
                    }
                    dirty = true;
                }
            }
        }
        let mut done = None;
        let mut logs = vec![];
        if let Some(Manual::Keys(kt)) = &mut self.dbg.manual {
            for (id, down) in kt.poller.drain() {
                if !self.layout.keys.iter().any(|k| k.id == id) { continue; }
                kt.last = Instant::now();
                if down { kt.down.insert(id.clone()); kt.seen_down.insert(id.clone()); } else { kt.down.remove(&id); if kt.seen_down.contains(&id) { kt.seen_up.insert(id.clone()); } }
                kt.max_simul = kt.max_simul.max(kt.down.len());
                let is_target = kt.targets.contains(&id.as_str());
                if !is_target && down { kt.others += 1; } // andere Tasten: nur zaehlen, nie protokollieren
                dirty = true;
                if kt.multi {
                    if let Some((label, keys)) = COMBOS.get(kt.idx) {
                        if keys.iter().all(|k| kt.down.contains(*k)) { logs.push((Cat::Taste, format!("Kombination erkannt: {label}"))); kt.idx += 1; }
                    }
                    if kt.idx >= COMBOS.len() { done = Some(true); }
                } else if let Some(t) = kt.targets.get(kt.idx) {
                    if is_target && id == *t && !down && kt.seen_down.contains(*t) {
                        logs.push((Cat::Taste, format!("Testtaste erkannt: {} (gedrückt + losgelassen)", self.layout.keys.iter().find(|k| k.id == *t).map_or(*t, |k| k.label))));
                        kt.idx += 1;
                        if kt.idx >= kt.targets.len() { done = Some(false); }
                    }
                }
            }
            if done.is_none() && kt.last.elapsed() > Duration::from_secs(60) { logs.push((Cat::Test, "Tastentest nach 60 s ohne Eingabe beendet".into())); done = Some(kt.multi); }
        }
        for (c, m) in logs { self.dlog(c, m); }
        if let Some(multi) = done { self.dbg_finish_keys(multi); dirty = true; }
        dirty
    }

    fn dbg_apply(&mut self, out: kb::DiagOut, full: bool) {
        for l in &out.log { let l = l.clone(); self.dlog(Cat::Kommunikation, l); }
        self.dbg.fw = out.fw;
        for (k, v) in self.dbg.fw.clone() { self.dlog(Cat::Firmware, format!("{k}: {v}")); }
        self.dbg.fw_note = if self.dbg.fw.is_empty() { "Dieses Gerät stellt über seine bekannte Schnittstelle keine Firmwareinformationen bereit.".into() } else { String::new() };
        if !full { return; }
        let fw_st = if self.dbg.fw.is_empty() { St::Unsupported } else { St::Passed };
        let fw_found = if self.dbg.fw.is_empty() { "Nicht verfügbar".to_string() } else { self.dbg.fw.iter().map(|x| format!("{}: {}", x.0, x.1)).collect::<Vec<_>>().join(" · ") };
        self.res("fw", "Firmwareinformationen abfragen", fw_st, fw_found, "");
        match out.comm {
            kb::Comm::Ok(ms, what) => self.res("comm", "Kommunikation testen", if ms > 200. { St::Warning } else { St::Passed }, format!("{what} in {ms:.1} ms"), if ms > 200. { "Antwort sehr langsam – USB-Anschluss direkt am PC probieren" } else { "" }),
            kb::Comm::Fail(e) => self.res("comm", "Kommunikation testen", St::Failed, e, "Gerät neu anstecken, andere RGB-Software schließen, dann „Scannen“"),
            kb::Comm::WriteOnly => self.res("comm", "Kommunikation testen", St::Unsupported, "Das Protokoll kennt keine Abfrage – das Gerät nimmt nur Befehle an", "Mit dem RGB-Test prüfen, ob Befehle ankommen"),
        }
        self.dlog(Cat::Test, "Automatische Tests abgeschlossen – halbautomatische Tests unten starten");
        if std::env::args().any(|a| a == "dbgexport") { let _ = self.dbg_write(); } // Debug-Argument: Bericht ohne Explorer speichern
    }

    // ---------- halbautomatische Tests ----------
    pub fn dbg_start_keys(&mut self, multi: bool) {
        self.dbg_stop_manual();
        let want: &[&str] = &["escape", "f1", "1", "q", "a", "space", "enter", "lshift", "rshift", "lctrl", "left", "up"];
        let targets: Vec<&'static str> = if multi { COMBOS.iter().flat_map(|c| c.1.iter().copied()).collect() }
            else { want.iter().filter_map(|w| self.layout.keys.iter().find(|k| k.id == *w).map(|k| k.id)).collect() };
        self.dbg.manual = Some(Manual::Keys(KeyTest { multi, poller: keys::Poller::start(), down: HashSet::new(), seen_down: HashSet::new(), seen_up: HashSet::new(), targets, idx: 0, max_simul: 0, others: 0, last: Instant::now() }));
        self.dlog(Cat::Test, if multi { "Mehrtasten-Test gestartet" } else { "Tastentest gestartet (Tasten werden nur jetzt erfasst)" });
    }

    fn dbg_finish_keys(&mut self, multi: bool) {
        let Some(Manual::Keys(kt)) = self.dbg.manual.take() else { return };
        if multi {
            let ok = kt.idx >= COMBOS.len();
            self.res("multi", "Mehrtasten-Test", if ok { St::Passed } else if kt.idx > 0 { St::Warning } else { St::Skipped },
                format!("{} von {} Kombinationen erkannt · bis zu {} Tasten gleichzeitig", kt.idx, COMBOS.len(), kt.max_simul),
                if ok { "" } else { "Manche Tastaturen erkennen nur begrenzt viele Tasten gleichzeitig (Rollover)" });
        } else {
            let n = kt.targets.len();
            let ok = kt.idx >= n;
            let stuck = kt.seen_down.iter().filter(|k| !kt.seen_up.contains(*k)).count();
            self.res("keys", "Tastenerkennung", if ok { St::Passed } else if kt.idx > 0 { St::Warning } else { St::Skipped },
                format!("{} von {n} Testtasten erkannt · {} weitere Taste(n) gedrückt", kt.idx.min(n), kt.others), if ok { "" } else { "Test wiederholen; fehlende Tasten im LED-Check prüfen" });
            self.res("release", "Loslassen erkennen", if kt.seen_down.is_empty() { St::Skipped } else if stuck == 0 { St::Passed } else { St::Warning },
                format!("{} Tasten gedrückt, {} losgelassen", kt.seen_down.len(), kt.seen_up.len()), if stuck == 0 { "" } else { "Eine Taste wurde nicht losgelassen erkannt – Taste prüfen" });
        }
    }

    pub fn dbg_start_rgb(&mut self) {
        self.dbg_stop_manual();
        self.dbg.manual = Some(Manual::Rgb { step: 0, ok: vec![] });
        self.dlog(Cat::Rgb, format!("RGB-Befehl gesendet: {} auf alle LEDs", RGB_STEPS[0].0));
        self.push();
    }

    pub fn dbg_start_bright(&mut self) {
        self.dbg_stop_manual();
        let d = self.dbg_target();
        let g15_old = if d == Dev::G15 { self.g15.as_mut().map(|g| { let old = g.state[0]; g.set_kbd(2); old }) } else { None };
        self.dbg.manual = Some(Manual::Bright { step: 0, g15_old });
        self.dlog(Cat::Helligkeit, if d == Dev::G15 { "Hardware-Stufe „Hell“ gesendet" } else { "Weiß mit 100 % gesendet" });
        self.push();
    }

    /// Antwort des Nutzers in RGB-/Helligkeitstest: Some(true) = stimmt, Some(false) = stimmt nicht, None = ueberspringen.
    pub fn dbg_answer(&mut self, yes: Option<bool>) {
        let d = self.dbg_target();
        match self.dbg.manual.take() {
            Some(Manual::Rgb { step, mut ok }) => {
                let Some(y) = yes else { self.res("rgb", "RGB-Test", St::Skipped, "übersprungen", ""); self.push(); return; };
                ok.push(y);
                self.dlog(Cat::Rgb, format!("{}: {}", RGB_STEPS[step].0, if y { "vom Nutzer bestätigt" } else { "vom Nutzer abgelehnt" }));
                if step + 1 < RGB_STEPS.len() {
                    self.dbg.manual = Some(Manual::Rgb { step: step + 1, ok });
                    self.dlog(Cat::Rgb, format!("RGB-Befehl gesendet: {} auf alle LEDs", RGB_STEPS[step + 1].0));
                } else {
                    let bad: Vec<&str> = RGB_STEPS.iter().zip(&ok).filter(|(_, o)| !**o).map(|(s, _)| s.0).collect();
                    if bad.is_empty() { self.res("rgb", "RGB-Test", St::Passed, "Rot, Grün, Blau und Weiß richtig angezeigt", ""); }
                    else { self.res("rgb", "RGB-Test", St::Failed, format!("Falsch angezeigt: {}", bad.join(", ")), "LED-Positionen prüfen; bei falschen Farben bitte melden (Farbreihenfolge des Geräts)"); }
                }
            }
            Some(Manual::Bright { step, g15_old }) => {
                if step == 0 && yes.is_some() {
                    if d == Dev::G15 { if let Some(g) = self.g15.as_mut() { g.set_kbd(1); } }
                    self.dbg.manual = Some(Manual::Bright { step: 1, g15_old });
                    self.dlog(Cat::Helligkeit, if d == Dev::G15 { "Hardware-Stufe „Schwach“ gesendet" } else { "Weiß mit 20 % gesendet" });
                } else {
                    if let (Some(old), Some(g)) = (g15_old, self.g15.as_mut()) { g.set_kbd(old); }
                    let kind = if d == Dev::G15 { "Hardware-Helligkeit" } else { "Software-Helligkeit" };
                    match yes {
                        Some(true) => self.res("bright", "Helligkeitstest", St::Passed, format!("{kind}: sichtbar dunkler geworden"), ""),
                        Some(false) => self.res("bright", "Helligkeitstest", St::Failed, format!("{kind}: keine sichtbare Änderung"), "Bitte melden – mit exportiertem Diagnosebericht"),
                        None => self.res("bright", "Helligkeitstest", St::Skipped, "übersprungen", ""),
                    }
                }
            }
            other => self.dbg.manual = other,
        }
        self.push();
    }

    pub fn dbg_stop_manual(&mut self) {
        match self.dbg.manual.take() {
            Some(Manual::Bright { g15_old: Some(old), .. }) => { if let Some(g) = self.g15.as_mut() { g.set_kbd(old); } }
            Some(Manual::Keys(_)) => self.dlog(Cat::Test, "Tastentest abgebrochen"),
            _ => {}
        }
        self.push();
    }

    pub fn dbg_cancel(&mut self) {
        self.dbg_stop_manual();
        if self.dbg.pending.take().is_some() { self.dlog(Cat::Test, "Diagnose abgebrochen"); }
        for r in self.dbg.results.iter_mut().filter(|r| matches!(r.st, St::Manual | St::Running)) { r.st = St::Skipped; r.found = "abgebrochen".into(); }
    }

    /// Testfarbe, die gerade statt der normalen Farben gezeigt wird (RGB-/Helligkeitstest).
    pub fn dbg_color(&self) -> Option<Rgb> {
        match &self.dbg.manual { Some(Manual::Rgb { step, .. }) => Some(RGB_STEPS[*step].1), Some(Manual::Bright { .. }) if self.dbg.dev != Some(Dev::G15) => Some([255; 3]), _ => None }
    }
    pub fn dbg_bright(&self) -> Option<u32> {
        match &self.dbg.manual { Some(Manual::Bright { step, .. }) if self.dbg.dev != Some(Dev::G15) => Some(if *step == 0 { 100 } else { 20 }), Some(Manual::Rgb { .. }) => Some(100), _ => None }
    }

    // ---------- Bericht ----------
    fn functions(&self, d: Dev) -> Vec<(String, String, String)> {
        let mut v: Vec<(String, String, String)> = self.dev_caps(d).into_iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
        let r = |id: &str| self.dbg.results.iter().find(|x| x.id == id);
        if !self.is_mouse(d) {
            v.insert(0, ("Tastenerkennung".into(), r("keys").map_or("Noch nicht getestet".into(), |x| x.st.label().to_string()), "über die normale Windows-Eingabe".into()));
        }
        v.push(("Firmwareinformationen".into(), if self.dbg.fw.is_empty() { "Nicht verfügbar".into() } else if self.dbg.fw.len() > 1 { "Verfügbar".into() } else { "Teilweise verfügbar".into() },
            self.dbg.fw.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(", ")));
        v
    }

    fn report(&self) -> (String, serde_json::Value) {
        let d = self.dbg.dev.unwrap_or(self.dbg_target());
        let mut t = format!("Magic Keys – Diagnosebericht\nErstellt: {} · Magic Keys v{}\nDiagnose gestartet: {}\n\n== Geräteinformationen ==\n", stamp(), updater::VERSION, if self.dbg.when.is_empty() { "-" } else { &self.dbg.when });
        for (k, v) in &self.dbg.info { t += &format!("{k}: {}\n", v.replace('\n', "\n    ")); }
        t += "\n== Firmware ==\n";
        if self.dbg.fw.is_empty() { t += "Nicht verfügbar\n"; }
        for (k, v) in &self.dbg.fw { t += &format!("{k}: {v}\n"); }
        t += "\n== Funktionen ==\n";
        let funcs = self.functions(d);
        for (a, b, c) in &funcs { t += &format!("{a}: {b}{}\n", if c.is_empty() { String::new() } else { format!(" ({c})") }); }
        t += "\n== Testergebnisse ==\n";
        for r in &self.dbg.results { t += &format!("[{}] {}: {}{}\n", r.st.label(), r.name, r.found, if r.next.is_empty() { String::new() } else { format!(" → {}", r.next) }); }
        t += "\n== Protokoll ==\n";
        for (time, c, m) in &self.dbg.log { t += &format!("{time} [{}] {m}\n", c.name()); }
        let j = serde_json::json!({
            "erstellt": stamp(), "version": updater::VERSION, "diagnose_start": self.dbg.when,
            "geraet": self.dbg.info.iter().map(|(k, v)| (k.clone(), serde_json::Value::from(v.clone()))).collect::<serde_json::Map<_, _>>(),
            "firmware": self.dbg.fw.iter().map(|(k, v)| (k.clone(), serde_json::Value::from(v.clone()))).collect::<serde_json::Map<_, _>>(),
            "funktionen": funcs.iter().map(|(a, b, c)| serde_json::json!({ "funktion": a, "status": b, "hinweis": c })).collect::<Vec<_>>(),
            "tests": self.dbg.results.iter().map(|r| serde_json::json!({ "test": r.name, "status": r.st.id(), "erkannt": r.found, "naechster_schritt": r.next })).collect::<Vec<_>>(),
            "protokoll": self.dbg.log.iter().map(|(time, c, m)| serde_json::json!({ "zeit": time, "kategorie": c.name(), "eintrag": m })).collect::<Vec<_>>(),
        });
        (t, j)
    }

    /// Schreibt den Bericht als TXT und JSON; Rueckgabe: Pfad ohne Endung.
    fn dbg_write(&self) -> Option<PathBuf> {
        let dir = PathBuf::from(data_path("diagnose"));
        let _ = std::fs::create_dir_all(&dir);
        let base = dir.join(format!("diagnose_{}", file_stamp()));
        let (txt, json) = self.report();
        (std::fs::write(base.with_extension("txt"), txt).is_ok() && std::fs::write(base.with_extension("json"), serde_json::to_string_pretty(&json).unwrap_or_default()).is_ok()).then_some(base)
    }

    pub fn dbg_export(&mut self) {
        let base = self.dbg_write();
        if let Some(base) = base {
            self.dbg.msg = format!("Bericht gespeichert: {}.txt und .json", base.display());
            self.dlog(Cat::Test, "Diagnosebericht exportiert (TXT + JSON)");
            spawn_hidden("explorer.exe", &[&format!("/select,{}", base.with_extension("txt").display())]);
        } else { self.dbg.msg = "Bericht konnte nicht gespeichert werden".into(); }
    }

    // ---------- Oberflaeche ----------
    fn dbg_card(&self, title: &str, sub: &str) -> Div {
        ui_card()
            .child(div().flex().flex_col().gap_1()
                .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                .when(!sub.is_empty(), |d| d.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(sub.to_string()))))
    }

    fn kv(k: &str, v: &str, kw: f32) -> Div {
        div().flex().gap_3().text_size(sp(12.)).child(div().w(sp(kw)).flex_none().text_color(rgb(MUTED)).child(k.to_string()))
            .child(div().flex_1().min_w_0().flex().flex_col().children(v.lines().map(|l| div().child(l.to_string()))))
    }

    fn dbg_keyboard(&self, kt: &KeyTest) -> Div {
        let u = (760. / self.layout.w).min(36.);
        let target = if kt.multi { COMBOS.get(kt.idx).map(|c| c.1.to_vec()).unwrap_or_default() } else { kt.targets.get(kt.idx).map(|t| vec![*t]).unwrap_or_default() };
        let mut d = div().relative().w(sp(self.layout.w * u)).h(sp(self.layout.h * u));
        for k in &self.layout.keys {
            let (bg, fg) = if kt.down.contains(k.id) { (0xffffff, 0x111111) } else if kt.seen_up.contains(k.id) { (0x2f7d57, 0xffffff) } else { (0x2b2b2b, MUTED) };
            let tgt = target.contains(&k.id);
            d = d.child(div().absolute().left(sp(k.x * u)).top(sp(k.y * u)).w(sp(k.w * u - 3.)).h(sp(k.h * u - 3.)).rounded(sp(3.)).bg(rgb(bg))
                .border_2().border_color(rgb(if tgt { 0x6ea8ff } else { bg })).flex().items_center().justify_center()
                .text_size(sp(10.)).text_color(rgb(fg)).child(if k.join == 2 { "" } else { k.label }));
        }
        d
    }

    fn dbg_manual_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let d = self.dbg_target();
        let box_ = || div().flex().flex_col().gap_3().p_3().rounded_md().border_1().border_color(rgb(0x6ea8ff)).bg(rgb(PANEL2));
        let answers = |cx: &mut Context<Self>, q: &str| div().flex().items_center().gap_2().child(div().text_size(sp(13.)).child(q.to_string()))
            .child(self.btn("dbgyes", "Ja", true).on_click(cx.listener(|t, _, _, cx| { t.dbg_answer(Some(true)); cx.notify(); })))
            .child(self.btn("dbgno", "Nein", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_answer(Some(false)); cx.notify(); })))
            .child(self.btn("dbgskip", "Überspringen", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_answer(None); cx.notify(); })));
        Some(match self.dbg.manual.as_ref()? {
            Manual::Keys(kt) => {
                let prompt = if kt.multi { COMBOS.get(kt.idx).map_or("Fertig".to_string(), |c| format!("Kombination {} von {}: {}", kt.idx + 1, COMBOS.len(), c.0)) }
                    else { kt.targets.get(kt.idx).map_or("Fertig".to_string(), |t| format!("Taste {} von {}: „{}“ drücken und loslassen", kt.idx + 1, kt.targets.len(), self.key_label(t))) };
                box_().child(div().text_size(sp(15.)).font_weight(FontWeight::SEMIBOLD).child(prompt))
                    .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("Blau umrandet = gesucht · Weiß = gerade gedrückt · Grün = gedrückt und losgelassen erkannt · bis jetzt {} Tasten gleichzeitig. Tasten werden nur während dieses Tests erfasst und nicht gespeichert.", kt.max_simul)))
                    .child(div().flex().justify_center().child(self.dbg_keyboard(kt)))
                    .child(div().flex().gap_2()
                        .child(self.btn("dbgnext", if kt.multi { "Kombination überspringen" } else { "Taste überspringen" }, false).on_click(cx.listener(|t, _, _, cx| {
                            let mut fin = None;
                            if let Some(Manual::Keys(kt)) = &mut t.dbg.manual { kt.idx += 1; if kt.idx >= if kt.multi { COMBOS.len() } else { kt.targets.len() } { fin = Some(kt.multi); } }
                            if let Some(m) = fin { t.dbg_finish_keys(m); }
                            cx.notify();
                        })))
                        .child(self.btn("dbgfin", "Test beenden", false).on_click(cx.listener(|t, _, _, cx| { let m = matches!(&t.dbg.manual, Some(Manual::Keys(k)) if k.multi); t.dbg_finish_keys(m); cx.notify(); }))))
            }
            Manual::Rgb { step, .. } => {
                let (name, c) = RGB_STEPS[*step];
                box_().child(div().flex().items_center().gap_3()
                        .child(div().size(sp(28.)).rounded_md().bg(fill(c)).border_1().border_color(rgb(LINE)))
                        .child(div().text_size(sp(15.)).font_weight(FontWeight::SEMIBOLD).child(format!("Farbe {} von {}: {name}", step + 1, RGB_STEPS.len()))))
                    .child(answers(cx, &format!("Leuchtet {} jetzt komplett {name}?", if d == Dev::Mouse { "die Maus" } else { "die Tastatur" })))
            }
            Manual::Bright { step, .. } => {
                let q = match (*step, d == Dev::G15) {
                    (0, true) => "Die Tasten-Beleuchtung steht auf „Hell“. Leuchtet die Tastatur?", (_, true) => "Jetzt „Schwach“. Ist die Beleuchtung sichtbar dunkler geworden?",
                    (0, false) => "Alle LEDs leuchten weiß mit 100 %. Siehst du das?", _ => "Jetzt 20 %. Ist es sichtbar dunkler geworden?" };
                box_().child(div().text_size(sp(15.)).font_weight(FontWeight::SEMIBOLD).child(format!("Helligkeitstest, Schritt {} von 2", step + 1)))
                    .child(answers(cx, q))
            }
        })
    }

    pub fn debug_page(&self, cx: &mut Context<Self>) -> Div {
        let d = self.dbg_target();
        let Some(name) = self.dev_name(d) else { return self.dbg_card("Diagnose", "Kein Gerät verbunden. Gerät anschließen und oben „Scannen“ klicken.") };
        let running = self.dbg.pending.is_some() || self.dbg.manual.is_some();
        // Kopf: Diagnose starten / abbrechen / exportieren
        let head = self.dbg_card(&format!("Diagnose – {name}"), "Liest aus, was das Gerät über seine bekannte Schnittstelle preisgibt, und prüft es mit automatischen und halbautomatischen Tests. Es wird nichts an der Firmware verändert.")
            .child(div().flex().flex_wrap().items_center().gap_2()
                .child(self.btn("dbgrun", "Run Full Diagnostic", true).on_click(cx.listener(|t, _, _, cx| { t.dbg_run(); cx.notify(); })))
                .when(running, |r| r.child(self.btn("dbgcancel", "Abbrechen", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_cancel(); cx.notify(); }))))
                .child(self.btn("dbgexp", "Bericht exportieren (TXT + JSON)", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_export(); cx.notify(); })))
                .when(self.dbg.pending.is_some(), |r| r.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Warte auf Antwort des Geräts …"))))
            .when(!self.dbg.msg.is_empty(), |c| c.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(self.dbg.msg.clone())));

        let mut overview = self.dbg_card("Geräteübersicht", "");
        if self.dbg.info.is_empty() { overview = overview.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Wird beim Öffnen gelesen …")); }
        for (k, v) in &self.dbg.info { overview = overview.child(Self::kv(k, v, 180.)); }
        let mut fw = self.dbg_card("Firmware", "Nur was das Gerät selbst meldet – nichts wird geschätzt.");
        if self.dbg.fw.is_empty() { fw = fw.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(if self.dbg.fw_note.is_empty() { "Noch keine Antwort …".to_string() } else { self.dbg.fw_note.clone() })); }
        for (k, v) in &self.dbg.fw { fw = fw.child(Self::kv(k, v, 150.)); }
        let usb = self.dbg.info.iter().find(|x| x.0.starts_with("USB-Geräteversion")).map(|x| x.1.clone()).unwrap_or_default();
        if !usb.is_empty() && usb != "Nicht verfügbar" { fw = fw.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("Hinweis: Die USB-Geräteversion ({usb}) ist oft, aber nicht immer die Firmware-Revision."))); }
        fw = fw.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Bootloader- und Hardware-Revision werden nur angezeigt, wenn das Gerät sie meldet. Ein Firmware-Abbild wird nie ausgelesen oder geschrieben."));

        let mut funcs = self.dbg_card("Funktionsanalyse", "Hardware-Funktionen des Geräts und Funktionen, die Magic Keys per Software ergänzt, getrennt ausgewiesen.");
        for (f, st, note) in self.functions(d) {
            let col = match st.as_str() { "Unterstützt" | "Bestanden" | "Verfügbar" => OK, "Nicht unterstützt" | "Fehlgeschlagen" => WARN, _ => MUTED };
            funcs = funcs.child(div().flex().items_center().gap_3().text_size(sp(12.))
                .child(div().w(sp(180.)).flex_none().child(f)).child(div().w(sp(140.)).flex_none().text_color(rgb(col)).child(st)).child(div().flex_1().min_w_0().text_color(rgb(MUTED)).child(note)));
        }

        let kb_dev = !self.is_mouse(d);
        let tests = self.dbg_card("Signal- und manuelle Tests", "Jeder Test hat eine Anleitung und lässt sich überspringen. Testfarben ersetzen kurz die aktuelle Beleuchtung.")
            .child(div().flex().flex_wrap().gap_2()
                .when(kb_dev, |r| r
                    .child(self.btn("dbgkeys", "Tastentest", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_start_keys(false); cx.notify(); })))
                    .child(self.btn("dbgmulti", "Mehrtasten-Test", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_start_keys(true); cx.notify(); }))))
                .when(self.has_rgb(d), |r| r.child(self.btn("dbgrgb", "RGB-Test", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_start_rgb(); cx.notify(); }))))
                .when(d != Dev::Gen, |r| r.child(self.btn("dbgbright", "Helligkeitstest", false).on_click(cx.listener(|t, _, _, cx| { t.dbg_start_bright(); cx.notify(); })))))
            .when(!self.has_rgb(d), |c| c.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(if d == Dev::Gen { "RGB- und Helligkeitstest: nicht verfügbar – das Lichtprotokoll dieses Geräts ist nicht bekannt." } else { "RGB-Test: nicht verfügbar – das Gerät hat keine RGB-LEDs." })))
            .children(self.dbg_manual_panel(cx));

        let mut results = self.dbg_card("Testergebnisse", if self.dbg.results.is_empty() { "Noch keine Tests gelaufen – „Run Full Diagnostic“ starten." } else { "" });
        for r in &self.dbg.results {
            results = results.child(div().flex().items_start().gap_3().text_size(sp(12.))
                .child(div().w(sp(130.)).flex_none().text_color(rgb(r.st.color())).child(r.st.label()))
                .child(div().w(sp(210.)).flex_none().child(r.name))
                .child(div().flex_1().min_w_0().flex().flex_col().child(div().text_color(rgb(MUTED)).child(r.found.clone()))
                    .when(!r.next.is_empty(), |c| c.child(div().text_color(rgb(TEXT)).child(format!("Nächster Schritt: {}", r.next))))));
        }

        let mut filt = div().flex().flex_wrap().gap_1()
            .child(self.btn("dlf_all", "Alle", self.dbg.filter.is_none()).on_click(cx.listener(|t, _, _, cx| { t.dbg.filter = None; cx.notify(); })));
        for (i, c) in CATS.iter().enumerate() {
            let c = *c;
            filt = filt.child(self.btn(("dlf", i), c.name(), self.dbg.filter == Some(c)).on_click(cx.listener(move |t, _, _, cx| { t.dbg.filter = Some(c); cx.notify(); })));
        }
        let rows: Vec<&(String, Cat, String)> = self.dbg.log.iter().filter(|e| self.dbg.filter.is_none_or(|f| f == e.1)).collect();
        let mut list = div().id("dbglog").flex().flex_col().gap_1().max_h(sp(260.)).overflow_y_scroll().p_2().rounded_md().bg(rgb(BG)).font_family("Consolas");
        if rows.is_empty() { list = list.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Noch keine Einträge")); }
        for (time, c, m) in rows.iter().rev().take(150) {
            list = list.child(div().flex().gap_2().text_size(sp(11.))
                .child(div().flex_none().text_color(rgb(MUTED)).child(time.clone()))
                .child(div().w(sp(100.)).flex_none().text_color(rgb(0x6ea8ff)).child(format!("[{}]", c.name())))
                .child(div().flex_1().min_w_0().child(m.clone())));
        }
        let console = self.dbg_card("Live-Konsole", "Neueste Einträge oben. Normale Tastatureingaben werden nie protokolliert.")
            .child(div().flex().flex_wrap().items_center().justify_between().gap_2().child(filt)
                .child(self.btn("dbgcopy", "Protokoll kopieren", false).on_click(cx.listener(|t, _, _, cx| {
                    let txt: String = t.dbg.log.iter().map(|(time, c, m)| format!("{time} [{}] {m}\n", c.name())).collect();
                    cx.write_to_clipboard(ClipboardItem::new_string(txt));
                    t.dbg.msg = "Protokoll in die Zwischenablage kopiert".into();
                    cx.notify();
                }))))
            .child(list);

        div().flex().flex_col().gap_4()
            .child(head)
            .child(div().flex().items_start().gap_4().child(overview.flex_1().min_w_0()).child(fw.flex_1().min_w_0()))
            .child(funcs)
            .child(tests)
            .child(results)
            .child(console)
    }
}
