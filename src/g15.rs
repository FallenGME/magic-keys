//! Logitech G15 (alt, mit Display), G15 v2 und G11: KEIN RGB. Steuerbar sind nur
//! Tasten-Beleuchtung (3 Stufen), Display-Beleuchtung (3 Stufen, nicht G11) und die LEDs M1/M2/M3/MR.
//! Protokoll wie im Linux-Treiber hid-lg-g15.c: Feature-Report 0x02, 4 Byte.
//!   setzen: [0x02, 1, Stufe, 0] Tasten · [0x02, 2, Stufe << 4, 0] Display · [0x02, 4, !Maske, 0] M-LEDs (aktiv-low)
//!   lesen:  [0x02, Tasten, Display, M-LEDs (aktiv-low)]
use super::*;
use hidapi::{HidApi, HidDevice};
use std::fmt::Write as _;

const LOGITECH: u16 = 0x046D;
const MODELS: &[(u16, &str, bool)] = &[(0xC222, "Logitech G15", true), (0xC227, "Logitech G15 v2", true), (0xC225, "Logitech G11", false)];
pub const LEVELS: [&str; 3] = ["Aus", "Schwach", "Hell"];
pub const MKEYS: [&str; 4] = ["M1", "M2", "M3", "MR"];

pub struct G15 {
    dev: Option<HidDevice>, // None = Vorschau ohne Geraet (Debug-Argument g15), sendet nichts
    pub name: &'static str,
    pub pid: u16,
    pub lcd: bool, // hat ein Display (G11 nicht)
    pub state: [u8; 3], // Tasten-Stufe, Display-Stufe, M-LED-Maske (Bit 0..3 = M1, M2, M3, MR; 1 = an)
    pub dead: bool,
    last_read: Instant,
}

fn report(cmd: u8, val: u8) -> [u8; 4] { [0x02, cmd, val, 0] }

fn read(dev: &HidDevice) -> Option<[u8; 3]> {
    let mut b = [0u8; 4];
    b[0] = 0x02;
    let n = dev.get_feature_report(&mut b).ok()?;
    (n >= 4).then(|| [b[1].min(2), (b[2] >> 4).min(2), !b[3] & 0x0F])
}

/// Sucht eine G15/G11. Gesendet wird dabei nichts, nur der Zustand gelesen (Feature-Report 0x02).
pub fn find() -> (Option<G15>, String) {
    let mut rep = String::from("\n== Logitech G15/G11 ==\n");
    let Ok(api) = HidApi::new() else { return (None, rep) };
    // Herstellerseite (0xFF00) zuerst probieren, danach die uebrigen Schnittstellen desselben Geraets
    let mut devs: Vec<_> = api.device_list().filter(|d| d.vendor_id() == LOGITECH && MODELS.iter().any(|m| m.0 == d.product_id())).collect();
    devs.sort_by_key(|d| d.usage_page() != 0xFF00);
    for d in devs {
        let m = MODELS.iter().find(|m| m.0 == d.product_id()).unwrap();
        let _ = write!(rep, "{:04x}:{:04x} usage={:04x}/{:04x} {}\n    ", LOGITECH, m.0, d.usage_page(), d.usage(), d.path().to_string_lossy());
        let Ok(dev) = api.open_path(d.path()) else { rep.push_str("-> nicht oeffenbar\n"); continue };
        match read(&dev) {
            Some(s) => {
                let _ = writeln!(rep, "-> {}: Zustand gelesen {s:?} (ungetestet)", m.1);
                return (Some(G15 { dev: Some(dev), name: m.1, pid: m.0, lcd: m.2, state: s, dead: false, last_read: Instant::now() }), rep);
            }
            None => rep.push_str("-> keine Antwort auf Report 0x02\n"),
        }
    }
    (None, rep)
}

impl G15 {
    /// Vorschau fuer Screenshots: keine Verbindung, es wird nichts gesendet.
    pub fn demo() -> G15 { G15 { dev: None, name: "Logitech G15", pid: 0xC222, lcd: true, state: [2, 1, 0b0101], dead: false, last_read: Instant::now() } }

    fn send(&mut self, cmd: u8, val: u8) {
        if let Some(d) = &self.dev { if d.send_feature_report(&report(cmd, val)).is_err() { self.dead = true; } }
        self.last_read = Instant::now();
    }
    pub fn set_kbd(&mut self, lvl: u8) { self.state[0] = lvl.min(2); self.send(1, self.state[0]); }
    pub fn set_lcd(&mut self, lvl: u8) { self.state[1] = lvl.min(2); self.send(2, self.state[1] << 4); }
    pub fn toggle_m(&mut self, i: usize) { self.state[2] ^= 1 << i; self.send(4, !self.state[2] & 0x0F); }

    /// Liest den Zustand alle 2 s neu, damit der Beleuchtungsknopf an der Tastatur hier sichtbar wird. true = geaendert.
    pub fn poll(&mut self) -> bool {
        if self.last_read.elapsed() < Duration::from_secs(2) { return false; }
        self.last_read = Instant::now();
        let Some(d) = &self.dev else { return false };
        match read(d) {
            Some(s) if s != self.state => { self.state = s; true }
            Some(_) => false,
            None => { self.dead = true; true }
        }
    }

    /// Diagnose: Zustand lesen (Feature-Report 0x02) und Antwortzeit messen.
    pub fn diag(&mut self) -> crate::kb::DiagOut {
        use crate::kb::{Comm, DiagOut};
        let mut log = vec!["G15: Zustand gelesen (Feature-Report 0x02)".to_string()];
        let Some(d) = &self.dev else { return DiagOut { comm: Comm::Fail("Vorschau ohne Gerät".into()), fw: vec![], log } };
        let t0 = Instant::now();
        let comm = match read(d) {
            Some(s) => { log.push(format!("G15: Antwort Tasten {} · Display {} · M-LEDs {:04b}", s[0], s[1], s[2])); self.state = s; Comm::Ok(t0.elapsed().as_secs_f32() * 1000., "Zustand gelesen".into()) }
            None => Comm::Fail("keine Antwort auf Report 0x02".into()),
        };
        DiagOut { comm, fw: vec![], log }
    }

    pub fn caps(&self) -> Vec<(&'static str, &'static str, &'static str)> {
        let mut v = vec![
            ("Farben pro Taste", "Nicht unterstützt", "die G15 hat keine RGB-LEDs, nur eine einfarbige Beleuchtung"),
            ("Tasten-Beleuchtung", "Noch nicht getestet", "3 Stufen: aus, schwach, hell"),
        ];
        if self.lcd { v.push(("Display-Beleuchtung", "Noch nicht getestet", "3 Stufen: aus, schwach, hell")); }
        v.push(("M-Tasten-LEDs", "Noch nicht getestet", "M1, M2, M3 und MR einzeln an/aus"));
        if self.lcd { v.push(("Display-Inhalt", "Nicht unterstützt", "Magic Keys zeigt nichts auf dem Display an")); }
        v.push(("G-Tasten", "Nicht unterstützt", "werden nicht ausgelesen"));
        v
    }
}

impl Studio {
    pub fn g15_page(&self, cx: &mut Context<Self>) -> Div {
        let Some(g) = &self.g15 else { return div() };
        let card = |title: &str, sub: &str| div().flex().flex_col().gap_3().p_4().bg(rgb(PANEL))
            .child(div().flex().flex_col().gap_1()
                .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(sub.to_string())));
        let levels = |which: usize, cx: &mut Context<Self>| {
            let mut row = div().flex().gap_2();
            for (i, name) in LEVELS.iter().enumerate() {
                let on = g.state[which] == i as u8;
                row = row.child(self.btn(("g15l", which * 10 + i), name, on).on_click(cx.listener(move |t, _, _, cx| {
                    if let Some(g) = t.g15.as_mut() { if which == 0 { g.set_kbd(i as u8) } else { g.set_lcd(i as u8) } }
                    cx.notify();
                })));
            }
            row
        };
        let mut mrow = div().flex().gap_2();
        for (i, name) in MKEYS.iter().enumerate() {
            let on = g.state[2] & (1 << i) != 0;
            mrow = mrow.child(self.btn(("g15m", i), name, on).on_click(cx.listener(move |t, _, _, cx| {
                if let Some(g) = t.g15.as_mut() { g.toggle_m(i); }
                cx.notify();
            })));
        }
        let mut caps = card("Fähigkeiten", "Ehrliche Übersicht – auf einer echten G15 noch nicht getestet.");
        for (f, st, note) in g.caps() {
            let col = match st { "Unterstützt" => OK, "Nicht unterstützt" => WARN, _ => MUTED };
            caps = caps.child(div().flex().items_center().gap_3().text_size(sp(12.))
                .child(div().w(sp(170.)).child(f)).child(div().w(sp(140.)).text_color(rgb(col)).child(st)).child(div().flex_1().text_color(rgb(MUTED)).child(note)));
        }
        let mut out = div().flex().flex_col().gap_4().max_w(sp(760.))
            .child(card("Tasten-Beleuchtung", "Einfarbig (G15: blau, G15 v2: orange). Der Beleuchtungsknopf an der Tastatur ändert das auch – die Anzeige hier folgt.").child(levels(0, cx)));
        if g.lcd { out = out.child(card("Display-Beleuchtung", "Hintergrundlicht des Displays.").child(levels(1, cx))); }
        out.child(card("M-Tasten-LEDs", "Die kleinen Lampen über den Tasten M1, M2, M3 und MR.").child(mrow))
            .child(caps)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_wie_im_linux_treiber() {
        let mut g = super::G15::demo();
        assert_eq!(super::report(1, 2), [0x02, 1, 2, 0]);
        g.set_lcd(2); assert_eq!(g.state[1] << 4, 0x20); // Display: Stufe im oberen Halbbyte
        g.state[2] = 0; g.toggle_m(0); g.toggle_m(3);
        assert_eq!(!g.state[2] & 0x0F, 0b0110, "M1 und MR an = Bits 0 und 3 auf 0 (aktiv-low)");
        g.set_kbd(7); assert_eq!(g.state[0], 2, "hoechstens Stufe 2");
    }
}
