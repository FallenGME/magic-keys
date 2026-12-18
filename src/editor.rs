//! Animations-Editor (ohne Code): Ebenen, Parameter, Farben, Tastenauswahl -> Lua-Skript mit Live-Vorschau.
use super::*;
use crate::anim::{self, Layer};

type Setter = fn(&mut Layer, i32);
const UE: f32 = 24.0; // Tasteneinheit im Editor

impl Studio {
    pub fn editor_open(&mut self) {
        if self.alayers.is_empty() { self.alayers = vec![Layer::new("wave")]; self.asel = 0; }
        self.amodal = true;
        self.smodal = false;
        self.emodal = false;
        self.editor_apply();
    }

    fn preview_path() -> PathBuf { PathBuf::from(data_path("vorschau.lua")) }

    /// Skript aus den Ebenen erzeugen und sofort als Vorschau laufen lassen.
    pub fn editor_apply(&mut self) {
        let p = Self::preview_path();
        match std::fs::write(&p, anim::generate(&self.alayers)) {
            Ok(_) => self.start_script(&p),
            Err(e) => self.amsg = (format!("Vorschau nicht möglich: {e}"), true),
        }
        if self.smsg.1 { self.amsg = self.smsg.clone(); } else { self.amsg = ("Vorschau läuft – Änderungen wirken sofort".into(), false); }
    }

    /// Taste in die gewaehlte Ebene aufnehmen bzw. herausnehmen (Klick auf die grosse Tastatur).
    pub fn layer_toggle_key(&mut self, id: &str, all: &[String]) {
        self.edit(|l| {
            let mut v = l.keys.take().unwrap_or_else(|| all.to_vec());
            if let Some(p) = v.iter().position(|x| x == id) { v.remove(p); } else { v.push(id.to_string()); }
            l.keys = Some(v);
        });
    }

    fn edit(&mut self, f: impl FnOnce(&mut Layer)) {
        if let Some(l) = self.alayers.get_mut(self.asel) { f(l); }
        self.editor_apply();
    }

    fn editor_save(&mut self) {
        let dir = scripts_dir();
        let name = if self.aname.is_empty() {
            (1..).map(|i| format!("Eigene_Animation_{i}")).find(|n| !dir.join(format!("{n}.lua")).exists()).unwrap()
        } else { self.aname.clone() };
        let p = dir.join(format!("{name}.lua"));
        match std::fs::write(&p, anim::generate(&self.alayers)) {
            Ok(_) => { self.aname = name.clone(); self.refresh_scripts(); self.start_script(&p); self.amsg = (format!("„{}“ in „Meine Animationen“ gespeichert", pages::preset_name(&p)), false); }
            Err(e) => self.amsg = (format!("Speichern fehlgeschlagen: {e}"), true),
        }
    }

    pub fn editor_load_pub(&mut self, p: &Path) { self.editor_load(p); }

    fn editor_load(&mut self, p: &Path) {
        match std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|s| anim::parse(&s)) {
            Ok(l) => {
                self.alayers = l; self.asel = 0;
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.aname = if EXAMPLES.iter().any(|(n, _)| n.trim_end_matches(".lua") == stem) { String::new() } else { stem }; // Beispiele nie ueberschreiben
                self.editor_apply();
            }
            Err(e) => self.amsg = (e, true),
        }
    }

    fn stepper(&self, cx: &mut Context<Self>, id: &'static str, label: &str, val: String, f: Setter, step: i32) -> Div {
        div().flex().items_center().gap_2().text_size(sp(12.)).text_color(rgb(MUTED))
            .child(div().w(sp(84.)).child(label.to_string()))
            .child(self.btn((id, 0usize), "−", false).on_click(cx.listener(move |t, _, _, cx| { t.edit(|l| f(l, -step)); cx.notify(); })))
            .child(div().w(sp(52.)).text_center().text_color(rgb(TEXT)).child(val))
            .child(self.btn((id, 1usize), "+", false).on_click(cx.listener(move |t, _, _, cx| { t.edit(|l| f(l, step)); cx.notify(); })))
    }

    fn choice(&self, cx: &mut Context<Self>, id: &'static str, label: &str, opts: &[(&'static str, &'static str)], cur: &str, set: fn(&mut Layer, &str)) -> Div {
        let mut row = div().flex().flex_wrap().items_center().gap_2().text_size(sp(12.)).text_color(rgb(MUTED)).child(div().w(sp(84.)).child(label.to_string()));
        for (i, (v, name)) in opts.iter().enumerate() {
            let v: &'static str = v;
            row = row.child(self.btn((id, i), name, cur == v).on_click(cx.listener(move |t, _, _, cx| { t.edit(|l| set(l, v)); cx.notify(); })));
        }
        row
    }

    fn layer_list(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap_1();
        for (i, l) in self.alayers.iter().enumerate() {
            let on = i == self.asel;
            let c = l.cols.first().map_or([0; 3], |c| [c[0], c[1], c[2]]);
            list = list.child(div().id(("al", i)).flex().items_center().gap_2().px_2().py_1().rounded_md().cursor_pointer().border_1()
                .border_color(rgb(if on { ACCENT } else { LINE })).bg(rgb(if on { 0x182441 } else { PANEL2 })).text_size(sp(12.))
                .child(div().size(sp(12.)).rounded_sm().bg(fill(c)))
                .child(div().flex_1().child(anim::fx_label(&l.fx)))
                .child(div().text_size(sp(10.)).text_color(rgb(MUTED)).child(if l.keys.is_none() { "alle".to_string() } else { format!("{} Tasten", l.keys.as_ref().map_or(0, |k| k.len())) }))
                .on_click(cx.listener(move |t, _, _, cx| { t.asel = i; cx.notify(); })));
        }
        let mut add = div().flex().flex_wrap().gap_1();
        for (i, (fx, name)) in anim::EFFECTS.iter().enumerate() {
            let fx: &'static str = fx;
            add = add.child(self.btn(("aadd", i), &format!("+ {name}"), false).on_click(cx.listener(move |t, _, _, cx| {
                t.alayers.push(Layer::new(fx)); t.asel = t.alayers.len() - 1; t.editor_apply(); cx.notify(); })));
        }
        let n = self.alayers.len();
        let sel = self.asel;
        div().flex().flex_col().gap_2().w(sp(215.))
            .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child("Ebenen (unten → oben)"))
            .child(list)
            .child(div().flex().gap_1()
                .child(self.btn("aup", "▲", false).on_click(cx.listener(move |t, _, _, cx| { if sel > 0 && sel < n { t.alayers.swap(sel, sel - 1); t.asel -= 1; t.editor_apply(); } cx.notify(); })))
                .child(self.btn("adown", "▼", false).on_click(cx.listener(move |t, _, _, cx| { if sel + 1 < n { t.alayers.swap(sel, sel + 1); t.asel += 1; t.editor_apply(); } cx.notify(); })))
                .child(self.btn("adup", "Kopie", false).on_click(cx.listener(move |t, _, _, cx| { if let Some(l) = t.alayers.get(sel).cloned() { t.alayers.insert(sel + 1, l); t.asel = sel + 1; t.editor_apply(); } cx.notify(); })))
                .child(self.btn("adel", "Löschen", false).on_click(cx.listener(move |t, _, _, cx| {
                    if n > 1 && sel < n { t.alayers.remove(sel); t.asel = sel.min(t.alayers.len() - 1); t.editor_apply(); } cx.notify(); }))))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Neue Ebene:"))
            .child(add)
    }

    fn param_panel(&self, cx: &mut Context<Self>) -> Div {
        let Some(l) = self.alayers.get(self.asel) else { return div() };
        let mut p = div().flex().flex_col().gap_2().w(sp(370.))
            .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child(format!("Ebene: {}", anim::fx_label(&l.fx))))
            .child(self.stepper(cx, "p_alpha", "Deckkraft", format!("{} %", l.alpha), |l, d| l.alpha = (l.alpha + d).clamp(0, 100), 10));
        if l.uses("speed") { p = p.child(self.stepper(cx, "p_speed", "Tempo", format!("{}", l.speed), |l, d| l.speed = (l.speed + d).clamp(0, 40), 1)); }
        if l.uses("width") { p = p.child(self.stepper(cx, "p_width", "Breite", format!("{} %", l.width), |l, d| l.width = (l.width + d).clamp(20, 600), 20)); }
        if l.uses("angle") { p = p.child(self.stepper(cx, "p_angle", "Richtung", format!("{}°", l.angle), |l, d| l.angle = (l.angle + d).rem_euclid(360), 15)); }
        if l.uses("pause") { p = p.child(self.stepper(cx, "p_pause", "Pause", if l.pause == 0 { "keine".into() } else { format!("{} s", l.pause) }, |l, d| l.pause = (l.pause + d).clamp(0, 30), 1)); }
        if l.uses("split") {
            p = p.child(self.choice(cx, "p_split", "Spiegeln", &[("false", "Aus"), ("true", "Von der Mitte")], if l.split { "true" } else { "false" }, |l, v| l.split = v == "true"));
        }
        if l.uses("dur") { p = p.child(self.choice(cx, "p_dur", "Dauer", &[("short", "Kurz"), ("medium", "Mittel"), ("long", "Lang")], &l.dur, |l, v| l.dur = v.into())); }
        if l.uses("density") { p = p.child(self.stepper(cx, "p_dens", "Dichte", format!("{}", l.density), |l, d| l.density = (l.density + d).clamp(1, 60), 2)); }
        if l.uses("launch") {
            p = p.child(self.choice(cx, "p_launch", "Start", &[("auto", "Sofort"), ("onkeypress", "Bei jeder Taste"), ("onselectedkeypress", "Bei gewählter Taste")], &l.start, |l, v| l.start = v.into()));
        }
        if l.uses("once") {
            p = p.child(self.choice(cx, "p_once", "Ablauf", &[("false", "Läuft dann weiter"), ("true", "Einmal pro Druck")], if l.once { "true" } else { "false" }, |l, v| l.once = v == "true"));
        }
        if l.fit && l.keys.is_some() {
            p = p.child(self.choice(cx, "p_fit", "Tastenform", &[("true", "An Tastatur anpassen"), ("false", "Genau diese Tasten")], "true", |l, v| l.fit = v == "true"));
        }
        if l.uses("start") {
            p = p.child(self.choice(cx, "p_start", "Welche Tasten", &[("onkeypress", "Jede Taste"), ("onselectedkeypress", "Nur gewählte")], &l.start, |l, v| l.start = v.into()));
        }
        if l.uses("event") {
            p = p.child(self.choice(cx, "p_trig", "Wenn", &anim::TRIGGERS, &l.trigger, |l, v| l.trigger = v.into()));
            p = p.child(self.choice(cx, "p_targ", "Dann leuchtet", &anim::TARGETS, &l.target, |l, v| l.target = v.into()));
            p = p.child(self.choice(cx, "p_mode", "Verhalten", &[("fade", "Blendet aus"), ("solid", "Bleibt")], &l.mode, |l, v| l.mode = v.into()));
            if l.trigger == "interval" { p = p.child(self.stepper(cx, "p_every", "Alle", format!("{} s", l.every), |l, d| l.every = (l.every + d).clamp(1, 60), 1)); }
        }
        if l.uses("boost") { p = p.child(self.stepper(cx, "p_boost", "Verstärkung", format!("{:.1}", l.boost), |l, d| l.boost = (l.boost + d as f64 / 10.0).clamp(0.5, 3.0), 1)); }

        // Farbverlauf
        let mut sw = div().flex().flex_wrap().gap_1();
        for (i, c) in l.cols.iter().enumerate() {
            sw = sw.child(div().id(("acol", i)).size(sp(30.)).rounded_md().cursor_pointer().border_2()
                .border_color(rgb(if i == l.ci { 0xffffff } else { LINE })).bg(fill([c[0], c[1], c[2]])).opacity(if c[3] == 0 { 0.35 } else { 1.0 })
                .flex().items_center().justify_center().text_size(sp(9.)).text_color(rgb(if lum([c[0], c[1], c[2]]) > 120 { 0x111111 } else { TEXT }))
                .child(if c[3] == 0 { "leer" } else { "" })
                .on_click(cx.listener(move |t, _, _, cx| { if let Some(l) = t.alayers.get_mut(t.asel) { l.ci = i; } cx.notify(); })));
        }
        let ci = l.ci.min(l.cols.len().saturating_sub(1));
        let cur = l.cols.get(ci).copied().unwrap_or([0, 0, 0, 100]);
        let ch = |cx: &mut Context<Self>, id: &'static str, name: &str, v: u8, f: Setter| self.stepper(cx, id, name, format!("{v}"), f, 16);
        let mut pal = div().flex().flex_wrap().gap_1();
        for (i, c) in PALETTE.iter().enumerate() {
            let c = *c;
            pal = pal.child(div().id(("apal", i)).size(sp(20.)).rounded_sm().bg(rgb(c)).border_1().border_color(rgb(LINE)).cursor_pointer()
                .on_click(cx.listener(move |t, _, _, cx| { let h = hex(c); t.edit(|l| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][..3].copy_from_slice(&h); }); cx.notify(); })));
        }
        p.child(div().h(sp(1.)).bg(rgb(LINE)).my_1())
            .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child("Farben (Verlauf / Reihenfolge)"))
            .child(sw)
            .child(div().flex().gap_1()
                .child(self.btn("acadd", "+ Farbe", false).on_click(cx.listener(|t, _, _, cx| { let c = t.cur; t.edit(|l| { l.cols.push([c[0], c[1], c[2], 100]); l.ci = l.cols.len() - 1; l.stops = None; }); cx.notify(); })))
                .child(self.btn("acdel", "Entfernen", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| { if l.cols.len() > 1 { let i = l.ci.min(l.cols.len() - 1); l.cols.remove(i); l.ci = 0; l.stops = None; } }); cx.notify(); })))
                .child(self.btn("acleer", "Leer/Farbe", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][3] = if l.cols[i][3] == 0 { 100 } else { 0 }; }); cx.notify(); })))
                .child(self.btn("acmain", "Aktuelle Farbe", false).on_click(cx.listener(|t, _, _, cx| { let c = t.cur; t.edit(|l| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][..3].copy_from_slice(&c); }); cx.notify(); }))))
            .child(pal)
            .child(ch(cx, "c_r", "Rot", cur[0], |l, d| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][0] = (l.cols[i][0] as i32 + d).clamp(0, 255) as u8; }))
            .child(ch(cx, "c_g", "Grün", cur[1], |l, d| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][1] = (l.cols[i][1] as i32 + d).clamp(0, 255) as u8; }))
            .child(ch(cx, "c_b", "Blau", cur[2], |l, d| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][2] = (l.cols[i][2] as i32 + d).clamp(0, 255) as u8; }))
    }

    fn key_picker(&self, cx: &mut Context<Self>) -> Div {
        let lay = &self.layout;
        let sel = self.alayers.get(self.asel).and_then(|l| l.keys.clone());
        let all: Vec<String> = lay.keys.iter().filter(|k| k.join != 2 && !k.label.is_empty()).map(|k| k.id.to_string()).collect();
        let mut d = div().relative().w(sp(lay.w * UE)).h(sp(lay.h * UE));
        for (i, k) in lay.keys.iter().enumerate() {
            if k.join == 2 { continue; }
            let id = k.id;
            let inside = sel.as_ref().map_or(true, |s| s.iter().any(|x| x == id));
            let c = self.key_color(id);
            let on = c != [0, 0, 0];
            let all2 = all.clone();
            d = d.child(div().id(("ek", i)).absolute().left(sp(k.x * UE)).top(sp(k.y * UE)).w(sp(k.w * UE - 2.)).h(sp(k.h * UE - 2.)).rounded(sp(3.))
                .border_1().border_color(rgb(if inside { ACCENT } else { LINE })).when(inside, |d| d.border_2())
                .bg(if on { fill(c) } else { rgb(PANEL2) }).opacity(if inside { 1.0 } else { 0.45 })
                .flex().items_center().justify_center().text_size(sp(8.)).text_color(rgb(if on && lum(c) > 120 { 0x111111 } else { MUTED })).cursor_pointer()
                .when(k.label.chars().count() <= 3, |d| d.child(key_face(k, 9., rgb(if on && lum(c) > 120 { 0x111111 } else { MUTED }))))
                .on_click(cx.listener(move |t, _, _, cx| {
                    t.edit(|l| {
                        let mut v = l.keys.take().unwrap_or_else(|| all2.clone());
                        if let Some(p) = v.iter().position(|x| x == id) { v.remove(p); } else { v.push(id.to_string()); }
                        l.keys = Some(v);
                    });
                    cx.notify();
                })));
        }
        div().flex().flex_col().gap_2()
            .child(div().flex().justify_between().items_center()
                .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child("Tasten dieser Ebene (Klick = an/aus)"))
                .child(div().flex().gap_1()
                    .child(self.btn("kall", "Alle", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| l.keys = None); cx.notify(); })))
                    .child(self.btn("knone", "Keine", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| l.keys = Some(vec![])); cx.notify(); })))))
            .child(div().p_2().rounded_lg().bg(rgb(BG)).border_1().border_color(rgb(LINE)).child(d))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Die Tasten zeigen live die Vorschau. Für Ring/Reaktiv zählt: nur gewählte Tasten reagieren bzw. leuchten."))
    }

    pub fn editor_panel(&self, cx: &mut Context<Self>) -> Div {
        let mut lib = div().flex().flex_wrap().gap_1();
        for (i, p) in self.scripts.iter().enumerate() {
            if std::fs::read_to_string(p).map_or(true, |s| !s.contains("local LAYERS")) { continue; }
            let p2 = p.clone();
            let name = pages::preset_name(p);
            lib = lib.child(self.btn(("alib", i), &name, false).on_click(cx.listener(move |t, _, _, cx| { t.editor_load(&p2); cx.notify(); })));
        }
        let big = self.device_photo().is_some(); // Tasten waehlt man dann oben auf der grossen Tastatur
        let title = if self.aname.is_empty() { "Neue Animation".to_string() } else { format!("Meine Animation: {}", pages::preset_name(Path::new(&self.aname))) };
        let panel = div().p_4().bg(rgb(PANEL)).flex().flex_col().gap_3()
            .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().flex().flex_wrap().gap_5().items_start()
                .child(self.layer_list(cx)).child(self.param_panel(cx))
                .child(if big { div().flex().flex_col().gap_2()
                    .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child("Tasten dieser Ebene"))
                    .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Oben auf der Tastatur anklicken."))
                    .child(div().flex().gap_1()
                        .child(self.btn("kall", "Alle", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| l.keys = None); cx.notify(); })))
                        .child(self.btn("knone", "Keine", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| l.keys = Some(vec![])); cx.notify(); }))))
                } else { self.key_picker(cx) }))
            .child(div().flex().flex_wrap().items_center().gap_2().child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Laden:")).child(lib))
            .child(div().flex().flex_wrap().items_center().justify_between().gap_2()
                .child(div().text_size(sp(12.)).text_color(rgb(if self.amsg.1 { WARN } else { OK })).child(self.amsg.0.clone()))
                .child(div().flex().flex_wrap().gap_2()
                    .child(self.btn("anew", "Neu", false).on_click(cx.listener(|t, _, _, cx| { t.alayers = vec![Layer::new("wave")]; t.asel = 0; t.aname.clear(); t.editor_apply(); cx.notify(); })))
                    .child(self.btn("astop", "Vorschau stoppen", false).on_click(cx.listener(|t, _, _, cx| { t.stop_script(); t.amsg = ("Vorschau gestoppt".into(), false); cx.notify(); })))
                    .child(self.btn("asave", if self.aname.is_empty() { "In „Meine Animationen“ speichern" } else { "Speichern" }, true).on_click(cx.listener(|t, _, _, cx| { t.editor_save(); cx.notify(); })))));
        self.host(panel)
    }
}
