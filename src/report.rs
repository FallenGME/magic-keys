//! „Gerät melden“: ein Textbericht ueber alle angeschlossenen HID-Geraete (Namen, USB-Kennungen, Schnittstellen,
//! Beschreibungen der Reports), den Nutzer kopieren und einsenden koennen, damit neue Modelle eingebaut werden koennen.
//! Es wird nur gelesen (Geraeteliste und Report-Beschreibung); nichts wird gesendet, keine Seriennummern, keine Gerätepfade,
//! keine Tastendruecke. Der Bericht bleibt auf dem Rechner, bis der Nutzer ihn selbst weitergibt.
use super::*;
use hidapi::HidApi;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

/// Lesbare Kurzfassung der Report-Beschreibung: welche Report-IDs vorkommen (Global-Item 0x85).
fn report_ids(desc: &[u8]) -> Vec<u8> {
    let (mut i, mut ids) = (0, vec![]);
    while i < desc.len() {
        let b = desc[i];
        if b == 0xFE { i += 3 + *desc.get(i + 1).unwrap_or(&0) as usize; continue; } // langes Item
        let size = match b & 3 { 3 => 4, n => n as usize };
        if b & 0xFC == 0x84 && size == 1 { if let Some(&id) = desc.get(i + 1) { if !ids.contains(&id) { ids.push(id); } } }
        i += 1 + size;
    }
    ids
}

/// Bericht erzeugen (dauert ein bis zwei Sekunden, deshalb im Hintergrund aufrufen). `detected`: was Magic Keys selbst erkannt hat.
pub fn build(detected: Vec<String>) -> String {
    let mut r = String::new();
    let _ = writeln!(r, "== Magic Keys Geräte-Bericht ==");
    let _ = writeln!(r, "Version {} · Tastaturlayout in Windows: {}", updater::VERSION, layout::kind_name(layout::kind()));
    let _ = writeln!(r, "Enthalten: Namen, USB-Kennungen (VID:PID), Schnittstellen, Report-Beschreibungen. Nicht enthalten: Seriennummern, Gerätepfade, Tastatureingaben.\n");
    let _ = writeln!(r, "-- Von Magic Keys erkannt --");
    if detected.is_empty() { let _ = writeln!(r, "(nichts)"); }
    for d in &detected { let _ = writeln!(r, "{d}"); }
    let _ = writeln!(r, "\n-- Alle HID-Schnittstellen --");
    let api = match HidApi::new() { Ok(a) => a, Err(e) => { let _ = writeln!(r, "HID-Fehler: {e}"); return r; } };
    let mut devs: Vec<_> = api.device_list().collect();
    devs.sort_by_key(|d| (d.vendor_id(), d.product_id(), d.interface_number(), d.usage_page(), d.usage()));
    let mut last = (0u16, 0u16);
    for d in devs {
        let key = (d.vendor_id(), d.product_id());
        if key != last {
            last = key;
            let _ = writeln!(r, "\n{:04X}:{:04X}  {} {}  (Version {:04X})", key.0, key.1, d.manufacturer_string().unwrap_or("").trim(), d.product_string().unwrap_or("").trim(), d.release_number());
        }
        let _ = write!(r, "  Schnittstelle {:>2}  Seite {:04X}/{:04X}", d.interface_number(), d.usage_page(), d.usage());
        // Report-Beschreibung nur von Steuer-/Hersteller-Schnittstellen und Tastaturen/Maeusen/Verbrauchertasten
        match api.open_path(d.path()) {
            Ok(h) => {
                let mut b = [0u8; 4096];
                match h.get_report_descriptor(&mut b) {
                    Ok(n) => {
                        let ids = report_ids(&b[..n]);
                        let _ = writeln!(r, "  Report-IDs: {}  Beschreibung {n} Byte", if ids.is_empty() { "–".to_string() } else { ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") });
                        for (i, ch) in b[..n.min(1024)].chunks(16).enumerate() {
                            let _ = writeln!(r, "      {:04X}: {}", i * 16, ch.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" "));
                        }
                    }
                    Err(e) => { let _ = writeln!(r, "  Beschreibung nicht lesbar ({e})"); }
                }
            }
            Err(_) => { let _ = writeln!(r, "  (von Windows reserviert, Beschreibung nicht lesbar)"); }
        }
    }
    r
}

impl Studio {
    /// Zeilen fuer den Abschnitt „Von Magic Keys erkannt“.
    fn report_detected(&self) -> Vec<String> {
        let mut v: Vec<String> = self.cands.iter().map(|c| format!("{} ({:04X}:{:04X}) · Protokoll {:?} · {} · {}", c.name, c.key.0, c.key.1, c.proto, c.status,
            if c.model.is_some() { if c.strict { "antwortet wie erwartet" } else { "antwortet abweichend" } } else { "antwortet nicht" })).collect();
        for o in &self.others {
            v.push(format!("{} ({:04X}:{:04X}) · ohne Lichtsteuerung · {}{}", o.name, o.key.0, o.key.1,
                if o.kind == generic::GKind::Mouse { "Maus" } else { "Tastatur" },
                if o.kind == generic::GKind::Mouse { format!(" · {} Tasten, Rad {}", o.buttons, if o.wheel { "ja" } else { "nein" }) } else { String::new() }));
        }
        v
    }

    pub fn report_start(&mut self) {
        if self.rep_busy { return; }
        self.rep_busy = true;
        let (det, out) = (self.report_detected(), self.rep_shared.clone());
        std::thread::spawn(move || { let t = build(det); *out.lock().unwrap() = Some(t); });
    }

    /// Im Takt aufrufen: fertigen Bericht uebernehmen.
    pub fn report_tick(&mut self) -> bool {
        if !self.rep_busy { return false; }
        let Some(t) = self.rep_shared.lock().unwrap().take() else { return false };
        self.rep_busy = false; self.rep_text = t;
        true
    }

    pub fn report_page(&self, cx: &mut Context<Self>) -> Div {
        let mut lines = div().id("repbox").flex().flex_col().max_h(sp(430.)).overflow_y_scroll().p_3().rounded_md().bg(rgb(BG)).font_family("Consolas");
        if self.rep_text.is_empty() {
            lines = lines.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(if self.rep_busy { "Bericht wird erstellt …" } else { "Noch kein Bericht. Mit „Bericht erstellen“ lesen wir die angeschlossenen Geräte aus." }));
        }
        for l in self.rep_text.lines() { lines = lines.child(div().text_size(sp(11.)).whitespace_nowrap().child(if l.is_empty() { " ".to_string() } else { l.to_string() })); }
        let have = !self.rep_text.is_empty();
        div().flex_1().min_w_0().p_5().flex().flex_col().gap_4()
            .child(ui_card()
                .child(div().text_size(sp(18.)).font_weight(FontWeight::SEMIBOLD).child("Gerät melden"))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Damit neue Tastaturen und Mäuse eingebaut werden können, braucht man ihre technischen Angaben. Der Bericht listet alle angeschlossenen Eingabegeräte mit Namen, USB-Kennung und Schnittstellen. Er enthält keine Seriennummern, keine Gerätepfade und keine Tastatureingaben und wird nirgendwohin gesendet – du kopierst ihn selbst und gibst ihn weiter."))
                .child(div().flex().gap_2()
                    .child(self.btn("repmake", if self.rep_busy { "Wird erstellt …" } else { "Bericht erstellen" }, !have).on_click(cx.listener(|t, _, _, cx| { t.report_start(); cx.notify(); })))
                    .when(have, |d| d.child(self.btn("repcopy", "Kopieren", true).on_click(cx.listener(|t, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(t.rep_text.clone()));
                        t.status = "Bericht in die Zwischenablage kopiert".into(); cx.notify();
                    }))))
                    .when(have, |d| d.child(self.btn("repsave", "Als Datei speichern", false).on_click(cx.listener(|t, _, _, cx| {
                        let p = data_path("geraetebericht.txt");
                        t.status = match std::fs::write(&p, &t.rep_text) { Ok(_) => format!("Gespeichert: {p}"), Err(e) => format!("Speichern fehlgeschlagen: {e}") };
                        cx.notify();
                    })))))
                .child(lines))
    }
}

#[allow(dead_code)]
pub type Shared = Arc<Mutex<Option<String>>>;

#[cfg(test)]
mod tests {
    use super::report_ids;

    /// Echter Bericht auf diesem Rechner: cargo test --release -- --ignored bericht_ausgeben --nocapture
    #[test]
    #[ignore]
    fn bericht_ausgeben() { println!("{}", super::build(vec!["Beispiel".into()])); }

    #[test]
    fn report_ids_aus_beschreibung() {
        // Usage Page (Vendor FF00), Usage 1, Collection, Report ID 4, ..., Report ID 5
        let d = [0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x04, 0x75, 0x08, 0x95, 0x10, 0x85, 0x05, 0xC0];
        assert_eq!(report_ids(&d), vec![4, 5]);
        assert!(report_ids(&[0x05, 0x01, 0x09, 0x06]).is_empty());
    }
}
