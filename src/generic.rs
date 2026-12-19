//! Tastaturen und Maeuse ohne bekanntes Lichtprotokoll: automatisch erkannt, mit Modell und den Funktionen,
//! die ueber die normale Windows-Eingabe gehen (Tasten & Makros, Tastentest, Tastenanzeige).
//! Tastatur-Modell: kurzer Einscan-Assistent (ein paar Tasten druecken). Maus-Modell: Tastenzahl aus der HID-Beschreibung.
//! An diese Geraete wird nie etwas gesendet.
use super::*;
use crate::layout::{Kind, Layout};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GKind { Kb, Mouse }

#[derive(Clone, Debug)]
pub struct GDev { pub key: (u16, u16), pub name: String, pub kind: GKind, pub buttons: u8, pub wheel: bool }

impl GDev {
    pub fn id(&self) -> String { format!("{:04x}:{:04x}", self.key.0, self.key.1) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GModel { pub numpad: bool, pub frow: bool, pub arrows: bool, pub iso: bool }

impl GModel {
    pub fn size_name(&self) -> &'static str {
        if self.numpad { "Vollformat" } else if self.frow { "TKL (ohne Ziffernblock)" } else if self.arrows { "65 % (kompakt mit Pfeiltasten)" } else { "60 %" }
    }
}

const MOUSE_WORDS: [&str; 12] = ["mouse", "maus", "kone", "deathadder", "viper", "basilisk", "g502", "g305", "g703", "g903", "model o", "pulsefire"];

/// Aus den Tastatur-/Maus-Schnittstellen des Scans die Geraete ohne Lichtsteuerung bilden.
/// kbs/mice: (VID:PID, Name, Pfad der Maus-Schnittstelle). `skip`: Geraete, die Magic Keys schon steuert.
pub fn collect(api: &hidapi::HidApi, kbs: &[((u16, u16), String)], mice: &[((u16, u16), String, std::ffi::CString)], skip: &[(u16, u16)]) -> Vec<GDev> {
    let mut out: Vec<GDev> = vec![];
    for (key, name) in kbs {
        if skip.contains(key) { continue; }
        let mouse_named = MOUSE_WORDS.iter().any(|w| name.to_lowercase().contains(w));
        if mouse_named && mice.iter().any(|m| m.0 == *key) { continue; } // kommt unten als Maus
        out.push(GDev { key: *key, name: name.clone(), kind: GKind::Kb, buttons: 0, wheel: false });
    }
    for (key, name, path) in mice {
        if skip.contains(key) || out.iter().any(|d| d.key == *key) { continue; }
        let (buttons, wheel) = api.open_path(path).ok().and_then(|h| { let mut b = [0u8; 4096]; h.get_report_descriptor(&mut b).ok().map(|n| parse_mouse(&b[..n])) }).unwrap_or((0, false));
        out.push(GDev { key: *key, name: name.clone(), kind: GKind::Mouse, buttons, wheel });
    }
    out
}

/// HID-Berichtsbeschreibung einer Maus: Anzahl Tasten (Usage Page 9) und ob es ein Mausrad (Usage 0x38) gibt.
pub fn parse_mouse(d: &[u8]) -> (u8, bool) {
    let (mut i, mut page, mut umax, mut buttons, mut wheel) = (0usize, 0u32, 0u32, 0u32, false);
    let mut usages: Vec<u32> = vec![];
    while i < d.len() {
        let b = d[i];
        if b == 0xFE { i += 3 + d.get(i + 1).copied().unwrap_or(0) as usize; continue; } // langes Item
        let size = [0usize, 1, 2, 4][(b & 3) as usize];
        let mut val = 0u32;
        for j in 0..size { val |= (d.get(i + 1 + j).copied().unwrap_or(0) as u32) << (8 * j); }
        i += 1 + size;
        match b & 0xFC {
            0x04 => page = val,
            0x08 => usages.push(if size == 4 { val & 0xFFFF } else { val }),
            0x28 => umax = val,
            0x80 => { // Input
                if page == 9 { buttons = buttons.max(umax).max(usages.iter().copied().max().unwrap_or(0)); }
                if page == 1 && usages.contains(&0x38) { wheel = true; }
                usages.clear(); umax = 0;
            }
            0x90 | 0xB0 | 0xA0 | 0xC0 => { usages.clear(); umax = 0; }
            _ => {}
        }
    }
    (buttons.min(32) as u8, wheel)
}

#[link(name = "user32")]
extern "system" { fn GetKeyboardLayout(thread: u32) -> isize; fn GetForegroundWindow() -> isize; fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32; }
/// Liegt das Magic-Keys-Fenster vorne? Der Einscan zaehlt nur dann Tasten (sonst koennte Tippen in anderen Programmen mitzaehlen).
fn app_focused() -> bool { let mut pid = 0u32; unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) }; pid == std::process::id() }
/// Windows-Tastaturlayout ist Deutsch (DE/AT/CH)?
fn lang_de() -> bool { ((unsafe { GetKeyboardLayout(0) }) as u32 & 0x3FF) == 0x07 }
fn lang_uk() -> bool { ((unsafe { GetKeyboardLayout(0) }) as u32 & 0xFFFF) == 0x0809 }

/// Modell als Layout: Razer-Volltastatur als Vorlage, dann nach dem Einscan-Ergebnis zugeschnitten.
pub fn layout_for(m: &GModel) -> Layout {
    let de = lang_de();
    let kind = if de { Kind::IsoDe } else if m.iso || lang_uk() { Kind::IsoUk } else { Kind::AnsiUs };
    let mut l = layout::build_with(Proto::Razer, kind);
    const MEDIA: [&str; 4] = ["mprev", "mplay", "mnext", "mmute"];
    const NAV: [&str; 9] = ["printscreen", "scrolllock", "pause", "insert", "home", "pageup", "delete", "end", "pagedown"];
    l.keys.retain(|k| !MEDIA.contains(&k.id));
    if !m.numpad { l.keys.retain(|k| k.id != "numlock" && !(k.id.starts_with('n') && k.id.len() > 1)); }
    if !m.frow {
        l.keys.retain(|k| k.y > 0.0 && !NAV.contains(&k.id));
        for k in &mut l.keys { k.y -= 1.4; }
    }
    if !m.arrows { l.keys.retain(|k| !matches!(k.id, "up" | "down" | "left" | "right")); }
    if !m.iso && kind != Kind::AnsiUs {
        l.keys.retain(|k| k.id != "<" && k.id != "\\");
        if let Some(s) = l.keys.iter_mut().find(|k| k.id == "lshift") { s.w += 1.0; }
    }
    l.w = l.keys.iter().map(|k| k.x + k.w).fold(0., f32::max);
    l.h = l.keys.iter().map(|k| k.y + k.h).fold(0., f32::max);
    l
}

fn models_path() -> String { data_path("modelle.json") }

pub fn load_models() -> HashMap<String, GModel> {
    let v: serde_json::Value = std::fs::read_to_string(models_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut out = HashMap::new();
    if let Some(o) = v.as_object() {
        for (k, m) in o {
            let b = |n: &str| m.get(n).and_then(|x| x.as_bool()).unwrap_or(true);
            out.insert(k.clone(), GModel { numpad: b("ziffernblock"), frow: b("f_reihe"), arrows: b("pfeiltasten"), iso: b("iso") });
        }
    }
    out
}

fn save_models(m: &HashMap<String, GModel>) {
    let o: serde_json::Map<String, serde_json::Value> = m.iter().map(|(k, g)| (k.clone(), serde_json::json!({ "ziffernblock": g.numpad, "f_reihe": g.frow, "pfeiltasten": g.arrows, "iso": g.iso }))).collect();
    let _ = std::fs::write(models_path(), serde_json::to_string_pretty(&serde_json::Value::Object(o)).unwrap_or_default());
}

/// Ein Schritt des Einscan-Assistenten: Frage, Hinweis, erkannte Windows-Tastencodes.
#[derive(Clone, Copy, PartialEq)]
enum Ask { Numpad, Frow, Arrows, Iso }

pub struct GScan { ask: Ask, m: GModel, wait_release: Vec<i32>, pub got: Option<(&'static str, Instant)>, focused: bool }

impl Ask {
    fn text(self) -> (&'static str, &'static str) {
        match self {
            Ask::Numpad => ("Drück die 5 auf dem Ziffernblock.", "Egal ob Num an oder aus ist. Hat die Tastatur keinen Ziffernblock, unten „Gibt es nicht“ klicken."),
            Ask::Frow => ("Drück F5.", "Ohne die Fn-Taste. Hat die Tastatur keine eigene F-Reihe, unten „Gibt es nicht“ klicken."),
            Ask::Arrows => ("Drück die Pfeiltaste nach oben.", "Ohne die Fn-Taste. Hat die Tastatur keine eigenen Pfeiltasten, unten „Gibt es nicht“ klicken."),
            Ask::Iso => if lang_de() { ("Drück die Taste < (links neben Y).", "Sie sitzt zwischen der linken Umschalttaste und Y. Fehlt sie, unten „Gibt es nicht“ klicken.") }
                else { ("Drück die Taste zwischen linker Umschalttaste und Z.", "Meist \\ oder |. Fehlt sie, unten „Gibt es nicht“ klicken.") },
        }
    }
    fn vks(self) -> &'static [i32] {
        match self { Ask::Numpad => &[0x65, 0x0C], Ask::Frow => &[0x74], Ask::Arrows => &[0x26], Ask::Iso => &[0xE2] }
    }
}

pub const SIZE_HINT: &str = "Windows meldet nicht, welche Tastatur eine Taste gedrückt hat. Benutze für den Scan nur die neue Tastatur.";

impl Studio {
    pub fn gen_cur(&self) -> Option<&GDev> { if self.page == 4 { self.others.get(self.gsel) } else { None } }
    pub fn gen_model(&self, d: &GDev) -> Option<GModel> { self.gmodels.get(&d.id()).copied() }

    pub fn gen_open(&mut self, i: usize) {
        self.page = 4; self.gsel = i; self.sect = 0; self.menu = false; self.gscan = None;
        let Some(d) = self.others.get(i).cloned() else { return };
        if d.kind == GKind::Kb {
            match self.gen_model(&d) {
                Some(m) => self.gen_use_layout(&m),
                None => self.gen_scan_start(), // neues Geraet: gleich einscannen
            }
        }
    }

    /// Ohne gesteuerte Tastatur zeigt Tasten & Makros das Modell der erkannten Tastatur.
    fn gen_use_layout(&mut self, m: &GModel) {
        if self.kb.is_none() { self.layout = layout_for(m); self.gswap = true; }
    }

    pub fn gen_scan_start(&mut self) {
        self.gscan = Some(GScan { ask: Ask::Numpad, m: GModel { numpad: false, frow: false, arrows: false, iso: false }, wait_release: vec![], got: None, focused: true });
    }

    /// Antwort auf den aktuellen Schritt (true = Taste gefunden, false = gibt es nicht).
    fn gen_scan_answer(&mut self, yes: bool) {
        let Some(sc) = self.gscan.as_mut() else { return };
        match sc.ask { Ask::Numpad => sc.m.numpad = yes, Ask::Frow => sc.m.frow = yes, Ask::Arrows => sc.m.arrows = yes, Ask::Iso => sc.m.iso = yes }
        sc.wait_release = if yes { sc.ask.vks().to_vec() } else { vec![] };
        sc.got = yes.then(|| ("Erkannt", Instant::now()));
        let next = match sc.ask {
            Ask::Numpad => Some(Ask::Frow),
            Ask::Frow if sc.m.frow => { sc.m.arrows = true; Some(Ask::Iso) } // mit F-Reihe gibt es immer Pfeiltasten
            Ask::Frow => Some(Ask::Arrows),
            Ask::Arrows => Some(Ask::Iso),
            Ask::Iso => None,
        };
        match next {
            Some(a) => sc.ask = a,
            None => {
                let m = sc.m;
                self.gscan = None;
                if let Some(d) = self.others.get(self.gsel).cloned() {
                    self.gmodels.insert(d.id(), m);
                    save_models(&self.gmodels);
                    self.gen_use_layout(&m);
                    self.dlog(debug::Cat::Geraet, format!("Modell erstellt: {} – {}, {}", d.name, m.size_name(), if m.iso { "ISO" } else { "ANSI" }));
                    self.status = format!("Modell für {} erstellt: {}", d.name, m.size_name());
                }
            }
        }
    }

    /// Im Takt: Einscan-Tasten, Live-Tasten der Tastatur, Maustasten. true = neu zeichnen.
    pub fn gen_tick(&mut self) -> bool {
        let mut dirty = false;
        let cur = self.gen_cur().cloned();
        if self.gscan.is_some() && cur.as_ref().is_none_or(|d| d.kind != GKind::Kb) { self.gscan = None; dirty = true; }
        let mut answer = None;
        if let Some(sc) = self.gscan.as_mut() {
            sc.wait_release.retain(|vk| keys::down(*vk));
            let focused = app_focused();
            if focused != sc.focused { sc.focused = focused; dirty = true; }
            if focused && sc.wait_release.is_empty() && sc.ask.vks().iter().any(|vk| keys::down(*vk)) { answer = Some(true); }
            if sc.got.is_some_and(|g| g.1.elapsed() > Duration::from_millis(900)) { sc.got = None; dirty = true; }
        }
        if let Some(a) = answer { self.gen_scan_answer(a); dirty = true; }
        // Live-Anzeige nur, solange das Modell sichtbar ist (Polling kostet sonst unnoetig Zeit)
        let kb_view = self.sect == 0 && self.gscan.is_none() && cur.as_ref().is_some_and(|d| d.kind == GKind::Kb && self.gen_model(d).is_some());
        if kb_view != self.gpoll.is_some() { self.gpoll = kb_view.then(keys::Poller::start); self.gdown.clear(); dirty = true; }
        if let Some(p) = &self.gpoll {
            for (id, down) in p.drain() { if down { self.gdown.insert(id); } else { self.gdown.remove(&id); } dirty = true; }
        }
        if self.sect == 0 && (cur.as_ref().is_some_and(|d| d.kind == GKind::Mouse) || (self.page == 2 && self.mouse.is_some())) {
            let s = [0x01, 0x02, 0x04, 0x05, 0x06].map(keys::down);
            if s != self.gmouse { self.gmouse = s; dirty = true; }
        }
        dirty
    }

    pub fn gen_caps(d: &GDev, has_model: bool) -> Vec<(&'static str, &'static str, &'static str)> {
        match d.kind {
            GKind::Kb => vec![
                ("Beleuchtung", "Nicht unterstützt", "Das Lichtprotokoll dieses Modells ist Magic Keys nicht bekannt"),
                ("Modell", if has_model { "Unterstützt" } else { "Noch nicht eingescannt" }, "per Einscan-Assistent"),
                ("Tasten & Makros", "Unterstützt", "über die Windows-Eingabe, gilt für alle Tastaturen"),
                ("Tastentest", "Unterstützt", "über die Windows-Eingabe (Debug)"),
            ],
            GKind::Mouse => vec![
                ("Beleuchtung", "Nicht unterstützt", "Das Lichtprotokoll dieses Modells ist Magic Keys nicht bekannt"),
                ("Modell", if d.buttons > 0 { "Unterstützt" } else { "Teilweise" }, if d.buttons > 0 { "Tasten und Mausrad aus der HID-Beschreibung" } else { "HID-Beschreibung nicht lesbar, Standardmodell" }),
                ("Tastenanzeige", "Unterstützt", "links, rechts, Mitte, 2 Seitentasten (Windows meldet sie für alle Mäuse gemeinsam)"),
            ],
        }
    }

    // ---------- Modelle zeichnen ----------
    /// Tastatur-Modell: gedrueckte Tasten leuchten auf.
    pub fn gen_kb_model(&self, l: &Layout, u: f32, live: bool) -> Div {
        let mut d = div().relative().w(sp(l.w * u)).h(sp(l.h * u));
        for k in &l.keys {
            if k.join == 2 { continue; }
            let on = live && self.gdown.contains(k.id);
            let hh = l.keys.iter().filter(|x| x.id == k.id).map(|x| x.y + x.h).fold(k.y + k.h, f32::max) - k.y; // L-foermige Enter-Taste
            d = d.child(div().absolute().left(sp(k.x * u)).top(sp(k.y * u)).w(sp(k.w * u - 2.)).h(sp(hh * u - 2.)).rounded(sp(u * 0.12))
                .bg(rgb(if on { ACCENT } else { 0x2b2b2b })).border_1().border_color(rgb(if on { 0x7aa2ff } else { 0x3a3a3a }))
                .flex().items_center().justify_center().text_size(sp(u * 0.32)).text_color(rgb(if on { 0xffffff } else { MUTED }))
                .when(u >= 20. && k.label.chars().count() <= 6, |d| d.child(k.label)));
        }
        div().p(sp(u * 0.5)).rounded(sp(u * 0.5)).bg(rgb(0x0b0b0b)).border_1().border_color(rgb(0x2c2c2c)).child(d)
    }

    /// Maus-Modell von oben: linke/rechte Taste, Mausrad, Seitentasten; optional eigene Elemente fuer Mausrad und Logo
    /// (RGB-Zonen einer gesteuerten Maus). Gedrueckte Tasten leuchten auf, wenn `live`.
    pub fn mouse_model(&self, s: f32, n: u8, live: bool, wheel: Option<AnyElement>, logo: Option<AnyElement>) -> Div {
        let p = |i: usize| live && self.gmouse[i];
        let btn = |on: bool| rgb(if on { ACCENT } else { 0x2b2b2b });
        let n = if n == 0 { 5 } else { n };
        let wheel_box = div().absolute().left(sp(51. * s)).top(sp(22. * s)).w(sp(18. * s)).h(sp(40. * s)).rounded_full().overflow_hidden()
            .border_2().border_color(rgb(if p(2) { ACCENT } else { 0x101010 }));
        let body = div().relative().w(sp(120. * s)).h(sp(200. * s)).rounded_t(sp(32. * s)).rounded_b(sp(56. * s)).bg(rgb(0x161616)).border_1().border_color(rgb(0x3a3a3a))
            .child(div().absolute().left(sp(4. * s)).top(sp(4. * s)).w(sp(54. * s)).h(sp(84. * s)).rounded_tl(sp(28. * s)).rounded_bl(sp(6. * s)).bg(btn(p(0))))
            .child(div().absolute().right(sp(4. * s)).top(sp(4. * s)).w(sp(54. * s)).h(sp(84. * s)).rounded_tr(sp(28. * s)).rounded_br(sp(6. * s)).bg(btn(p(1))))
            .when(n >= 3, |b| b.child(match wheel { Some(w) => wheel_box.child(w), None => wheel_box.bg(btn(p(2))) }))
            .when_some(logo, |b, l| b.child(div().absolute().left(sp(42. * s)).top(sp(122. * s)).size(sp(36. * s)).rounded_full().overflow_hidden().child(l)));
        let side = |on: bool| div().w(sp(8. * s)).h(sp(28. * s)).rounded_l(sp(4. * s)).bg(btn(on));
        let sides = div().w(sp(8. * s)).flex().flex_col().gap(sp(6. * s)).pt(sp(78. * s))
            .when(n >= 5, |c| c.child(side(p(4)))).when(n >= 4, |c| c.child(side(p(3))));
        div().flex().items_start().child(sides).child(body)
    }

    pub fn gen_mouse_model(&self, d: &GDev, s: f32, live: bool) -> Div { self.mouse_model(s, d.buttons, live, None, None) }

    // ---------- Seite ----------
    pub fn gen_body(&self, cx: &mut Context<Self>) -> Div {
        let Some(d) = self.gen_cur().cloned() else { return div() };
        let model = self.gen_model(&d);
        let mut out = div().flex().flex_col().gap_4();
        match d.kind {
            GKind::Kb => {
                if let Some(sc) = &self.gscan {
                    let steps: Vec<Ask> = if sc.m.frow || sc.ask == Ask::Numpad || sc.ask == Ask::Frow { vec![Ask::Numpad, Ask::Frow, Ask::Iso] } else { vec![Ask::Numpad, Ask::Frow, Ask::Arrows, Ask::Iso] };
                    let pos = steps.iter().position(|a| *a == sc.ask).unwrap_or(0);
                    let (q, hint) = sc.ask.text();
                    out = out.child(ui_card()
                        .child(div().flex().items_center().justify_between()
                            .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child("Tastatur einscannen"))
                            .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(format!("Schritt {} von {}", pos + 1, steps.len()))))
                        .child(div().flex().gap_1().children(steps.iter().enumerate().map(|(i, _)| div().flex_1().h(sp(4.)).rounded_full().bg(rgb(if i <= pos { ACCENT } else { LINE })))))
                        .child(div().py_4().flex().flex_col().items_center().gap_2()
                            .child(div().text_size(sp(22.)).font_weight(FontWeight::SEMIBOLD).child(q))
                            .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(hint))
                            .child(div().h(sp(18.)).text_size(sp(13.)).text_color(rgb(if sc.focused { OK } else { WARN }))
                                .child(if !sc.focused { "Ins Magic-Keys-Fenster klicken – nur dann werden Tasten gezählt" } else if sc.got.is_some() { "✓ Erkannt" } else { "" })))
                        .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(SIZE_HINT))
                        .child(div().flex().justify_end().gap_2()
                            .child(self.btn("gsno", "Gibt es nicht", false).on_click(cx.listener(|t, _, _, cx| { t.gen_scan_answer(false); cx.notify(); })))
                            .child(self.btn("gscancel", "Abbrechen", false).on_click(cx.listener(|t, _, _, cx| { t.gscan = None; cx.notify(); })))));
                } else if let Some(m) = model {
                    let l = layout_for(&m);
                    out = out.child(ui_card()
                        .child(div().flex().items_center().justify_between()
                            .child(div().flex().items_center().gap_2()
                                .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(d.name.clone()))
                                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("{} · {} · {} Tasten", m.size_name(), if m.iso { "ISO" } else { "ANSI" }, l.keys.iter().filter(|k| k.join != 2).count()))))
                            .child(self.btn("grescan", "Neu einscannen", false).on_click(cx.listener(|t, _, _, cx| { t.gen_scan_start(); cx.notify(); }))))
                        .child(div().flex().justify_center().child(self.gen_kb_model(&l, 40., true)))
                        .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).text_center().child("Gedrückte Tasten leuchten im Modell auf. Windows unterscheidet dabei nicht, von welcher Tastatur sie kommen.")));
                } else {
                    out = out.child(ui_card()
                        .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child("Noch kein Modell"))
                        .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Der Einscan dauert etwa 20 Sekunden: Du drückst bis zu vier Tasten, daraus entsteht das Modell mit der richtigen Größe und Tastenform."))
                        .child(div().flex().child(self.btn("gscan", "Einscannen starten", true).on_click(cx.listener(|t, _, _, cx| { t.gen_scan_start(); cx.notify(); })))));
                }
            }
            GKind::Mouse => {
                let info = if d.buttons == 0 { "Tastenzahl nicht lesbar – Standardmodell mit 5 Tasten".to_string() }
                    else { format!("{} Tasten{}", d.buttons, if d.wheel { " · Mausrad" } else { "" }) };
                out = out.child(ui_card()
                    .child(div().flex().items_center().gap_2()
                        .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(d.name.clone()))
                        .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(info)))
                    .child(div().flex().justify_center().py_4().child(self.gen_mouse_model(&d, 1.4, true)))
                    .when(d.buttons > 5, |c| c.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).text_center().child(format!("Die übrigen {} Tasten kann Windows nicht einzeln anzeigen.", d.buttons - 5))))
                    .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).text_center().child("Gedrückte Tasten leuchten im Modell auf. Windows meldet sie für alle Mäuse gemeinsam.")));
            }
        }
        let mut caps = ui_card().child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child("Fähigkeiten"));
        for (f, st, note) in Self::gen_caps(&d, model.is_some()) {
            let col = match st { "Unterstützt" => OK, "Nicht unterstützt" => WARN, _ => MUTED };
            caps = caps.child(div().flex().items_center().gap_3().text_size(sp(12.))
                .child(div().w(sp(170.)).child(f)).child(div().w(sp(160.)).text_color(rgb(col)).child(st)).child(div().flex_1().text_color(rgb(MUTED)).child(note)));
        }
        out.child(caps)
    }

    /// Kachel auf Home.
    pub fn gen_tile_art(&self, d: &GDev) -> (Div, String) {
        match d.kind {
            GKind::Kb => match self.gen_model(d) {
                Some(m) => (self.gen_kb_model(&layout_for(&m), 8., false), format!("Ohne Lichtsteuerung · {}", m.size_name())),
                None => (div().text_size(sp(12.)).text_color(rgb(ACCENT_TXT)).child("Zum Einscannen klicken"), "Ohne Lichtsteuerung · noch kein Modell".into()),
            },
            GKind::Mouse => (self.gen_mouse_model(d, 0.7, false), format!("Ohne Lichtsteuerung · {}", if d.buttons > 0 { format!("{} Tasten", d.buttons) } else { "Standardmodell".into() })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{layout_for, parse_mouse, GModel}; // nicht super::* – sonst ueberdeckt gpui::test das eingebaute #[test]

    #[test]
    fn maus_beschreibung_lesen() {
        // typische 5-Tasten-Maus mit Rad (Boot-Maus-Beschreibung, erweitert)
        let d = [0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19, 0x01, 0x29, 0x05, 0x15, 0x00, 0x25, 0x01, 0x95, 0x05, 0x75, 0x01, 0x81, 0x02,
            0x95, 0x01, 0x75, 0x03, 0x81, 0x01, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x38, 0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x03, 0x81, 0x06, 0xC0, 0xC0];
        assert_eq!(parse_mouse(&d), (5, true));
        assert_eq!(parse_mouse(&[]), (0, false));
    }

    #[test]
    fn modelle_nach_groesse() {
        let full = layout_for(&GModel { numpad: true, frow: true, arrows: true, iso: true });
        let tkl = layout_for(&GModel { numpad: false, frow: true, arrows: true, iso: true });
        let s65 = layout_for(&GModel { numpad: false, frow: false, arrows: true, iso: true });
        let s60 = layout_for(&GModel { numpad: false, frow: false, arrows: false, iso: true });
        assert!(full.keys.iter().any(|k| k.id == "n5") && !tkl.keys.iter().any(|k| k.id == "n5"));
        assert!(tkl.w < full.w && s65.keys.len() < tkl.keys.len() && s60.keys.len() < s65.keys.len());
        assert!(!s65.keys.iter().any(|k| k.id == "f5") && s65.keys.iter().any(|k| k.id == "up"));
        assert!(s60.keys.iter().all(|k| k.y >= 0.0));
        assert!(!full.keys.iter().any(|k| k.id == "mplay"));
    }
}

#[cfg(test)]
mod probe {
    /// Liest die HID-Beschreibung aller angeschlossenen Maeuse (nur lesen): cargo test -- --ignored maeuse_lesen --nocapture
    #[test]
    #[ignore]
    fn maeuse_lesen() {
        let api = hidapi::HidApi::new().unwrap();
        for d in api.device_list().filter(|d| d.usage_page() == 1 && d.usage() == 2) {
            let r = api.open_path(d.path()).map_err(|e| e.to_string()).and_then(|h| { let mut b = [0u8; 4096]; h.get_report_descriptor(&mut b).map(|n| super::parse_mouse(&b[..n])).map_err(|e| e.to_string()) });
            println!("{:04x}:{:04x} {:?} -> {:?}", d.vendor_id(), d.product_id(), d.product_string(), r);
        }
    }
}
