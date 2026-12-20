//! Animations-Editor (ohne Code): Ebenen, Parameter, Farben, Tastenauswahl -> Lua-Skript mit Live-Vorschau.
use super::*;
use crate::anim::{self, Layer};

type Setter = fn(&mut Layer, i32);
const UE: f32 = 24.0; // Tasteneinheit im Editor
const LBL: f32 = 118.0; // Breite der Beschriftungsspalte
/// Richtungen der Welle als Kompass (Winkel wie in der Engine: 0 = nach rechts, 90 = nach unten).
const DIRS: [[(i32, &str); 3]; 3] = [[(225, "↖"), (270, "↑"), (315, "↗")], [(180, "←"), (-1, ""), (0, "→")], [(135, "↙"), (90, "↓"), (45, "↘")]];

impl Studio {
    pub fn editor_open(&mut self) {
        if self.alayers.is_empty() { self.alayers = vec![Layer::new("wave")]; self.asel = 0; }
        self.amodal = true;
        self.smodal = false;
        self.emodal = false;
        self.apick = 0;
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
        if self.smsg.1 { self.amsg = self.smsg.clone(); } else { self.amsg = (String::new(), false); }
    }

    fn preview_running(&self) -> bool { self.script.as_ref().is_some_and(|s| s.path.file_stem().is_some_and(|f| f == "vorschau")) }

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

    /// Wie edit, aber nur wenn sich wirklich etwas aendert (Schieberegler feuern beim Ziehen staendig).
    fn edit_if(&mut self, f: impl FnOnce(&mut Layer)) -> bool {
        let Some(l) = self.alayers.get(self.asel) else { return false };
        let mut n = l.clone();
        f(&mut n);
        if &n == l { return false; }
        self.alayers[self.asel] = n;
        self.editor_apply();
        true
    }

    /// Farbwaehler hat eine neue Farbe: in die gewaehlte Farbe der Ebene uebernehmen, wenn er vom Editor geoeffnet wurde.
    pub fn pick_changed(&mut self) {
        if !self.acol { if self.eff.live { self.eff_apply(); } return; } // Effekt-Farbe: sofort uebernehmen, ohne extra Klick
        let c = self.cur;
        self.edit(|l| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][..3].copy_from_slice(&c); if l.cols[i][3] == 0 { l.cols[i][3] = 100; } });
    }

    fn editor_save(&mut self) {
        let dir = scripts_dir();
        let name = if self.aname.trim().is_empty() {
            (1..).map(|i| format!("Eigene_Animation_{i}")).find(|n| !dir.join(format!("{n}.lua")).exists()).unwrap()
        } else { self.aname.trim().replace(' ', "_") };
        let p = dir.join(format!("{name}.lua"));
        match std::fs::write(&p, anim::generate(&self.alayers)) {
            Ok(_) => { self.aname = name.clone(); self.refresh_scripts(); self.start_script(&p); self.amsg = (format!("„{}“ gespeichert – zu finden unter „Meine Animationen“", pages::preset_name(&p)), false); }
            Err(e) => self.amsg = (format!("Speichern fehlgeschlagen: {e}"), true),
        }
    }

    pub fn editor_load_pub(&mut self, p: &Path) { self.editor_load(p); }

    fn editor_load(&mut self, p: &Path) {
        match std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|s| anim::parse(&s)) {
            Ok(l) => {
                self.alayers = l; self.asel = self.alayers.len() - 1; self.apick = 0; self.aload = false;
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.aname = if EXAMPLES.iter().any(|(n, _)| n.trim_end_matches(".lua") == stem) { String::new() } else { stem }; // Beispiele nie ueberschreiben
                self.editor_apply();
            }
            Err(e) => self.amsg = (e, true),
        }
    }

    /// Name fuer das Textfeld: nur Zeichen, die in Dateinamen erlaubt sind.
    pub fn set_aname(&mut self, s: &str) { self.aname = s.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect(); }

    // ---------- Bausteine ----------
    fn sec(title: &str) -> Div { div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(title.to_string()) }

    fn row(label: &str, content: impl IntoElement) -> Div {
        div().flex().items_center().gap_3().text_size(sp(12.)).text_color(rgb(MUTED))
            .child(div().w(sp(LBL)).flex_none().child(label.to_string())).child(content)
    }

    /// Schieberegler aus anklickbaren Segmenten: Klicken oder Ziehen setzt den Wert.
    #[allow(clippy::too_many_arguments)]
    fn slider(&self, cx: &mut Context<Self>, id: &'static str, label: &str, val: String, cur: i32, min: i32, max: i32, step: i32, set: Setter) -> Div {
        let count = ((max - min) / step + 1) as usize;
        let n = count.clamp(2, 25);
        let mut track = div().flex().items_center().gap(px(2.)).w(sp(210.)).h(sp(18.));
        for i in 0..n {
            let v = min + ((count - 1) * i / (n - 1)) as i32 * step;
            let on = v <= cur;
            track = track.child(div().id((id, i)).flex_1().h(sp(if on { 10. } else { 6. })).rounded_sm().cursor_pointer()
                .bg(rgb(if on { ACCENT } else { LINE })).hover(|s| s.bg(rgb(if on { 0x5a8cff } else { 0x5a5a5a })))
                .on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { if t.edit_if(|l| set(l, v)) { cx.notify(); } }))
                .on_mouse_move(cx.listener(move |t, ev: &MouseMoveEvent, _, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) && t.edit_if(|l| set(l, v)) { cx.notify(); }
                })));
        }
        Self::row(label, div().flex().items_center().gap_3().child(track).child(div().w(sp(60.)).text_color(rgb(TEXT)).child(val)))
    }

    fn choice(&self, cx: &mut Context<Self>, id: &'static str, label: &str, opts: &[(&'static str, &'static str)], cur: &str, set: fn(&mut Layer, &str)) -> Div {
        let mut btns = div().flex().flex_wrap().gap_1();
        for (i, (v, name)) in opts.iter().enumerate() {
            let v: &'static str = v;
            btns = btns.child(self.btn((id, i), name, cur == v).on_click(cx.listener(move |t, _, _, cx| { t.edit(|l| set(l, v)); cx.notify(); })));
        }
        Self::row(label, btns)
    }

    /// Farbverlauf der Ebene als Balken (so wie die Engine ihn mischt).
    fn grad_bar(l: &Layer, w: f32, h: f32) -> Div {
        let mut bar = div().flex().w(sp(w)).h(sp(h)).rounded_md().overflow_hidden().border_1().border_color(rgb(LINE));
        let n = if l.cols.len() <= 1 { 1 } else { (w / 4.) as usize };
        for i in 0..n {
            let (c, a) = anim::sample(l, if n == 1 { 0. } else { i as f64 / (n - 1) as f64 });
            let bg = [0x26u8, 0x26, 0x26];
            let mix = |x: u8, y: u8| (y as f64 + (x as f64 - y as f64) * a).round() as u8;
            bar = bar.child(div().flex_1().h_full().bg(fill([mix(c[0], bg[0]), mix(c[1], bg[1]), mix(c[2], bg[2])])));
        }
        bar
    }

    // ---------- Ebenen ----------
    fn layer_list(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap_1();
        // oben in der Liste = vorne (wird ueber die anderen gelegt)
        for i in (0..self.alayers.len()).rev() {
            let l = &self.alayers[i];
            let on = i == self.asel && self.apick != 1;
            list = list.child(div().id(("al", i)).flex().flex_col().gap_1().px_3().py_2().rounded_md().cursor_pointer().border_1()
                .border_color(rgb(if on { ACCENT } else { LINE })).bg(rgb(if on { 0x182441 } else { PANEL2 }))
                .hover(|s| s.border_color(rgb(if on { ACCENT } else { 0x5a5a5a })))
                .child(div().flex().items_center().gap_2()
                    .child(div().flex_1().text_size(sp(13.)).text_color(rgb(TEXT)).child(anim::fx_label(&l.fx)))
                    .child(Self::grad_bar(l, 56., 10.)))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(anim::summary(l)))
                .on_click(cx.listener(move |t, _, _, cx| { t.asel = i; t.apick = 0; cx.notify(); })));
        }
        let n = self.alayers.len();
        let sel = self.asel;
        div().flex().flex_col().gap_2().w(sp(250.)).flex_none()
            .child(Self::sec("Ebenen"))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Obere Ebenen liegen über den unteren."))
            .child(list)
            .child(self.btn("aaddl", "+ Ebene hinzufügen", self.apick == 1).on_click(cx.listener(|t, _, _, cx| { t.apick = if t.apick == 1 { 0 } else { 1 }; cx.notify(); })))
            .when(n > 0 && self.apick != 1, |d| d.child(div().flex().flex_wrap().gap_1()
                .when(sel + 1 < n, |d| d.child(self.btn("aup", "↑ Nach oben", false).on_click(cx.listener(move |t, _, _, cx| { if sel + 1 < n { t.alayers.swap(sel, sel + 1); t.asel += 1; t.editor_apply(); } cx.notify(); }))))
                .when(sel > 0, |d| d.child(self.btn("adown", "↓ Nach unten", false).on_click(cx.listener(move |t, _, _, cx| { if sel > 0 && sel < n { t.alayers.swap(sel, sel - 1); t.asel -= 1; t.editor_apply(); } cx.notify(); }))))
                .child(self.btn("adup", "Duplizieren", false).on_click(cx.listener(move |t, _, _, cx| { if let Some(l) = t.alayers.get(sel).cloned() { t.alayers.insert(sel + 1, l); t.asel = sel + 1; t.editor_apply(); } cx.notify(); })))
                .when(n > 1, |d| d.child(self.btn("adel", "Löschen", false).on_click(cx.listener(move |t, _, _, cx| {
                    if n > 1 && sel < n { t.alayers.remove(sel); t.asel = sel.saturating_sub(1).min(t.alayers.len() - 1); t.editor_apply(); } cx.notify(); }))))))
    }

    /// Effekt-Auswahl: neue Ebene (apick 1) oder Effekt der gewaehlten Ebene wechseln (apick 2).
    fn fx_picker(&self, cx: &mut Context<Self>) -> Div {
        let change = self.apick == 2;
        let cur = self.alayers.get(self.asel).map(|l| l.fx.clone()).unwrap_or_default();
        let mut grid = div().flex().flex_wrap().gap_2();
        for (i, (fx, name)) in anim::EFFECTS.iter().enumerate() {
            let fx: &'static str = fx;
            let on = change && cur == fx;
            let press = matches!(fx, "reactive" | "ripple" | "event");
            grid = grid.child(div().id(("afx", i)).w(sp(232.)).flex().flex_col().gap_1().p_3().rounded_md().cursor_pointer().border_1()
                .border_color(rgb(if on { ACCENT } else { LINE })).bg(rgb(if on { 0x182441 } else { PANEL2 })).hover(|s| s.border_color(rgb(ACCENT)))
                .child(div().flex().items_center().justify_between()
                    .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(*name))
                    .when(press, |d| d.child(div().text_size(sp(10.)).text_color(rgb(ACCENT_TXT)).child("reagiert auf Tasten"))))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(anim::fx_desc(fx)))
                .on_click(cx.listener(move |t, _, _, cx| {
                    if t.apick == 2 {
                        t.edit(|l| { let mut n = Layer::new(fx); n.keys = l.keys.take(); n.alpha = l.alpha; *l = n; });
                    } else {
                        let at = (t.asel + 1).min(t.alayers.len());
                        t.alayers.insert(at, Layer::new(fx)); t.asel = at; t.editor_apply();
                    }
                    t.apick = 0; cx.notify();
                })));
        }
        div().flex_1().min_w_0().flex().flex_col().gap_3()
            .child(div().flex().items_center().justify_between()
                .child(Self::sec(if change { "Effekt wechseln" } else { "Welcher Effekt soll dazukommen?" }))
                .child(self.btn("apcl", "Abbrechen", false).on_click(cx.listener(|t, _, _, cx| { t.apick = 0; cx.notify(); }))))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(if change { "Tastenauswahl und Deckkraft bleiben erhalten, Farben und Einstellungen starten neu." } else { "Die neue Ebene kommt über die gewählte Ebene." }))
            .child(grid)
    }

    // ---------- Einstellungen der gewaehlten Ebene ----------
    fn color_block(&self, cx: &mut Context<Self>, l: &Layer) -> Div {
        let one = matches!(l.fx.as_str(), "static" | "breathing");
        let ci = l.ci.min(l.cols.len().saturating_sub(1));
        let mut chips = div().flex().flex_wrap().items_center().gap_1();
        for (i, c) in l.cols.iter().enumerate().take(if one { 1 } else { usize::MAX }) {
            let sel = i == ci;
            chips = chips.child(div().id(("acol", i)).size(sp(30.)).rounded_md().cursor_pointer().border_2()
                .border_color(rgb(if sel { 0xffffff } else { LINE })).bg(fill([c[0], c[1], c[2]])).opacity(if c[3] == 0 { 0.35 } else { 1.0 })
                .flex().items_center().justify_center().text_size(sp(9.)).text_color(rgb(if lum([c[0], c[1], c[2]]) > 120 { 0x111111 } else { TEXT }))
                .when(c[3] == 0, |d| d.child("aus"))
                .on_click(cx.listener(move |t, _, _, cx| { if let Some(l) = t.alayers.get_mut(t.asel) { l.ci = i; } cx.notify(); })));
        }
        if !one && l.cols.len() < 12 {
            chips = chips.child(div().id("acadd").size(sp(30.)).rounded_md().cursor_pointer().border_1().border_color(rgb(LINE)).bg(rgb(PANEL2))
                .flex().items_center().justify_center().text_size(sp(16.)).text_color(rgb(MUTED)).hover(|s| s.text_color(rgb(TEXT)).border_color(rgb(ACCENT))).child("+")
                .on_click(cx.listener(|t, _, _, cx| { t.edit(|l| { let i = l.ci.min(l.cols.len() - 1); let c = l.cols[i]; l.cols.insert(i + 1, [c[0], c[1], c[2], 100]); l.ci = i + 1; l.stops = None; }); cx.notify(); })));
        }
        let mut pal = div().flex().flex_wrap().gap_1();
        for (i, c) in PALETTE.iter().enumerate() {
            let c = *c;
            pal = pal.child(div().id(("apal", i)).size(sp(22.)).rounded_sm().bg(rgb(c)).border_1().border_color(rgb(LINE)).cursor_pointer().hover(|s| s.border_color(rgb(0xffffff)))
                .on_click(cx.listener(move |t, _, _, cx| { let h = hex(c); t.edit(|l| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][..3].copy_from_slice(&h); l.cols[i][3] = 100; }); cx.notify(); })));
        }
        let can_del = !one && l.cols.len() > 1;
        let transparent = l.cols.get(ci).is_some_and(|c| c[3] == 0);
        div().flex().flex_col().gap_2().w(sp(330.)).flex_none()
            .child(Self::sec(if one { "Farbe" } else { "Farben" }))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(anim::fx_color_hint(&l.fx)))
            .when(!one, |d| d.child(Self::grad_bar(l, 330., 20.)))
            .child(chips)
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(if one { "Neue Farbe wählen:" } else { "Gewählte Farbe (weiß umrandet) ändern:" }))
            .child(pal)
            .child(div().flex().flex_wrap().gap_1()
                .child(self.btn("acpick", "Eigene Farbe …", false).on_click(cx.listener(|t, _, _, cx| {
                    let c = t.alayers.get(t.asel).and_then(|l| l.cols.get(l.ci.min(l.cols.len() - 1)).copied()).unwrap_or([255, 255, 255, 100]);
                    t.cur = [c[0], c[1], c[2]]; t.hsv = pickers::rgb_to_hsv(t.cur); t.acol = true; t.cmodal = true; cx.notify(); })))
                .when(!one, |d| d.child(self.btn("acleer", "Durchsichtig", transparent).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| { let i = l.ci.min(l.cols.len() - 1); l.cols[i][3] = if l.cols[i][3] == 0 { 100 } else { 0 }; }); cx.notify(); }))))
                .when(can_del, |d| d.child(self.btn("acdel", "Farbe entfernen", false).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| { if l.cols.len() > 1 { let i = l.ci.min(l.cols.len() - 1); l.cols.remove(i); l.ci = i.saturating_sub(1); l.stops = None; } }); cx.notify(); })))))
    }

    fn direction(&self, cx: &mut Context<Self>, l: &Layer) -> Div {
        let mut grid = div().flex().flex_col().gap_1();
        for (r, line) in DIRS.iter().enumerate() {
            let mut row = div().flex().gap_1();
            for (c, (a, sym)) in line.iter().enumerate() {
                let a = *a;
                if a < 0 { row = row.child(div().size(sp(30.)).flex().items_center().justify_center().child(div().size(sp(6.)).rounded_full().bg(rgb(LINE)))); continue; }
                let on = l.angle.rem_euclid(360) == a;
                row = row.child(div().id(("adir", r * 3 + c)).size(sp(30.)).rounded_md().border_1().cursor_pointer().flex().items_center().justify_center()
                    .text_size(sp(15.)).border_color(rgb(if on { ACCENT } else { LINE })).bg(rgb(if on { ACCENT } else { PANEL2 })).text_color(rgb(if on { 0xffffff } else { TEXT }))
                    .hover(|s| s.border_color(rgb(ACCENT))).child(*sym)
                    .on_click(cx.listener(move |t, _, _, cx| { t.edit(|l| l.angle = a); cx.notify(); })));
            }
            grid = grid.child(row);
        }
        let odd = !DIRS.iter().flatten().any(|(a, _)| *a == l.angle.rem_euclid(360));
        Self::row("Richtung", div().flex().items_center().gap_3().child(grid)
            .when(odd, |d| d.child(div().text_size(sp(11.)).child(format!("eigene Richtung ({}°)", l.angle)))))
    }

    fn settings_block(&self, cx: &mut Context<Self>, l: &Layer) -> Div {
        let mut motion = div().flex().flex_col().gap_3();
        let mut any_motion = false;
        if l.uses("speed") {
            any_motion = true;
            motion = motion.child(self.slider(cx, "p_speed", "Tempo", if l.speed == 0 { "steht".into() } else { format!("{}", l.speed) }, l.speed, 0, 40, 1, |l, v| l.speed = v));
        }
        let music = l.fx == "musicwave";
        if music { // erst der Ursprung, dann (nur bei einer Richtung) der Kompass
            any_motion = true;
            motion = motion.child(self.choice(cx, "p_split", "Wellen starten", &[("true", "In der Mitte"), ("false", "An einer Kante")], if l.split { "true" } else { "false" }, |l, v| l.split = v == "true"));
        }
        if l.uses("angle") { any_motion = true; motion = motion.child(self.direction(cx, l)); }
        if l.uses("split") && !music {
            motion = motion.child(self.choice(cx, "p_split", "Spiegeln", &[("false", "Aus"), ("true", "Von der Mitte aus")], if l.split { "true" } else { "false" }, |l, v| l.split = v == "true"));
        }
        if l.uses("width") {
            any_motion = true;
            let lbl = match l.fx.as_str() { "ripple" => "Ringbreite", "musicwave" => "Breite der Bass-Welle", _ => "Länge des Verlaufs" };
            motion = motion.child(self.slider(cx, "p_width", lbl, format!("{} %", l.width), l.width, 20, 600, 20, |l, v| l.width = v));
        }
        if l.uses("pause") { motion = motion.child(self.slider(cx, "p_pause", "Pause danach", if l.pause == 0 { "keine".into() } else { format!("{} s", l.pause) }, l.pause, 0, 30, 1, |l, v| l.pause = v)); }
        if l.uses("density") { any_motion = true; motion = motion.child(self.slider(cx, "p_dens", "Anzahl Sterne", format!("{}", l.density), l.density, 1, 60, 1, |l, v| l.density = v)); }
        if l.uses("dur") { motion = motion.child(self.choice(cx, "p_dur", "Leuchtdauer", &[("short", "Kurz"), ("medium", "Mittel"), ("long", "Lang")], &l.dur, |l, v| l.dur = v.into())); }
        if l.uses("source") { any_motion = true; motion = motion.child(self.choice(cx, "p_src", "Zeigt", &anim::SOURCES, &l.src, |l, v| l.src = v.into())); }
        if l.uses("boost") { any_motion = true; motion = motion.child(self.slider(cx, "p_boost", "Empfindlichkeit", format!("{:.1}×", l.boost), (l.boost * 10.).round() as i32, 5, 30, 1, |l, v| l.boost = v as f64 / 10.)); }

        let mut when = div().flex().flex_col().gap_3();
        let mut any_when = false;
        if l.uses("event") {
            any_when = true;
            when = when.child(self.choice(cx, "p_trig", "Wenn", &anim::TRIGGERS, &l.trigger, |l, v| l.trigger = v.into()))
                .child(self.choice(cx, "p_targ", "Dann leuchtet", &anim::TARGETS, &l.target, |l, v| l.target = v.into()))
                .child(self.choice(cx, "p_mode", "Danach", &[("fade", "Blendet aus"), ("solid", "Bleibt an")], &l.mode, |l, v| l.mode = v.into()));
            if l.trigger == "interval" { when = when.child(self.slider(cx, "p_every", "Alle", format!("{} s", l.every), l.every, 1, 60, 1, |l, v| l.every = v)); }
        }
        if l.uses("launch") {
            any_when = true;
            when = when.child(self.choice(cx, "p_launch", "Startet", &[("auto", "Sofort"), ("onkeypress", "Bei jedem Tastendruck"), ("onselectedkeypress", "Bei gewählten Tasten")], &l.start, |l, v| l.start = v.into()));
        }
        if l.uses("once") {
            when = when.child(self.choice(cx, "p_once", "Nach dem Start", &[("false", "Läuft weiter"), ("true", "Einmal pro Druck")], if l.once { "true" } else { "false" }, |l, v| l.once = v == "true"));
        }
        if l.uses("start") {
            any_when = true;
            when = when.child(self.choice(cx, "p_start", "Ausgelöst von", &[("onkeypress", "Jeder Taste"), ("onselectedkeypress", "Nur gewählten Tasten")], &l.start, |l, v| l.start = v.into()));
        }

        let keys_txt = match &l.keys { None => "Alle Tasten".to_string(), Some(v) if v.is_empty() => "Keine Taste".into(), Some(v) if v.len() == 1 => "1 Taste".into(), Some(v) => format!("{} Tasten", v.len()) };
        let big = self.device_photo().is_some();
        let mut keys = div().flex().flex_col().gap_2()
            .child(Self::row("Gilt für", div().flex().items_center().gap_2()
                .child(div().text_color(rgb(TEXT)).child(keys_txt))
                .child(self.btn("kall", "Alle", l.keys.is_none()).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| l.keys = None); cx.notify(); })))
                .child(self.btn("knone", "Keine", l.keys.as_ref().is_some_and(|v| v.is_empty())).on_click(cx.listener(|t, _, _, cx| { t.edit(|l| l.keys = Some(vec![])); cx.notify(); })))))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(if big { "Einzelne Tasten oben auf der Tastatur anklicken, um sie hinzuzufügen oder zu entfernen." } else { "Einzelne Tasten unten anklicken, um sie hinzuzufügen oder zu entfernen." }));
        if l.fit && l.keys.is_some() {
            keys = keys.child(self.choice(cx, "p_fit", "Tastenform", &[("true", "An Tastatur anpassen"), ("false", "Genau diese Tasten")], "true", |l, v| l.fit = v == "true"));
        }
        keys = keys.child(self.slider(cx, "p_alpha", "Deckkraft", format!("{} %", l.alpha), l.alpha, 0, 100, 5, |l, v| l.alpha = v));

        div().flex_1().min_w(sp(380.)).flex().flex_col().gap_3()
            .when(any_when, |d| d.child(Self::sec("Wann")).child(when))
            .when(any_motion || motion_has_children(l), |d| d.child(Self::sec(if any_motion { "Bewegung" } else { "Einstellungen" })).child(motion))
            .child(Self::sec("Tasten")).child(keys)
    }

    fn layer_panel(&self, cx: &mut Context<Self>) -> Div {
        let Some(l) = self.alayers.get(self.asel) else { return div() };
        div().flex_1().min_w_0().flex().flex_col().gap_4()
            .child(div().flex().items_start().justify_between().gap_3()
                .child(div().flex().flex_col().gap_1()
                    .child(div().text_size(sp(16.)).font_weight(FontWeight::SEMIBOLD).child(anim::fx_label(&l.fx)))
                    .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(anim::fx_desc(&l.fx))))
                .child(self.btn("afxch", "Effekt wechseln", false).on_click(cx.listener(|t, _, _, cx| { t.apick = 2; cx.notify(); }))))
            .child(div().flex().flex_wrap().gap_6().items_start().child(self.color_block(cx, l)).child(self.settings_block(cx, l)))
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
                .on_click(cx.listener(move |t, _, _, cx| { t.layer_toggle_key(id, &all2); cx.notify(); })));
        }
        div().p_2().rounded_lg().bg(rgb(BG)).border_1().border_color(rgb(LINE)).child(d)
    }

    pub fn editor_panel(&self, cx: &mut Context<Self>) -> Div {
        let running = self.preview_running();
        let mut toolbar = div().flex().flex_wrap().items_center().gap_2()
            .child(self.field(cx, "aname", &if self.aname.is_empty() { String::new() } else { pages::preset_name(Path::new(&self.aname)) }, "Name der Animation", 240.))
            .child(div().flex_1())
            .child(self.btn("aload", "Vorlage laden", self.aload).on_click(cx.listener(|t, _, _, cx| {
                t.aload = !t.aload;
                if t.aload { t.alib = t.scripts.iter().filter(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("local LAYERS"))).cloned().collect(); }
                cx.notify(); })))
            .child(self.btn("anew", "Neu", false).on_click(cx.listener(|t, _, _, cx| { t.alayers = vec![Layer::new("wave")]; t.asel = 0; t.aname.clear(); t.apick = 0; t.aload = false; t.editor_apply(); cx.notify(); })))
            .child(self.btn("aplay", if running { "Vorschau anhalten" } else { "Vorschau starten" }, false).on_click(cx.listener(|t, _, _, cx| {
                if t.preview_running() { t.stop_script(); } else { t.editor_apply(); } cx.notify(); })))
            .child(self.btn("asave", "Speichern", true).on_click(cx.listener(|t, _, _, cx| { t.editor_save(); cx.notify(); })));
        if !self.amsg.0.is_empty() {
            toolbar = toolbar.child(div().w_full().text_size(sp(12.)).text_color(rgb(if self.amsg.1 { WARN } else { OK })).child(self.amsg.0.clone()));
        }
        let mut panel = ui_card().gap_4().child(toolbar);
        if self.aload {
            let mut lib = div().flex().flex_wrap().gap_1();
            for (i, p) in self.alib.iter().enumerate() {
                let p2 = p.clone();
                lib = lib.child(self.btn(("alib", i), &pages::preset_name(p), false).on_click(cx.listener(move |t, _, _, cx| { t.editor_load(&p2); cx.notify(); })));
            }
            panel = panel.child(div().flex().flex_col().gap_2().p_3().rounded_md().bg(rgb(BG)).border_1().border_color(rgb(LINE))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Als Ausgangspunkt laden. Mitgelieferte Animationen werden dabei nicht überschrieben, gespeichert wird eine Kopie."))
                .child(lib));
        }
        panel = panel.child(div().h(sp(1.)).bg(rgb(LINE)))
            .child(div().flex().gap_6().items_start()
                .child(self.layer_list(cx))
                .child(div().w(sp(1.)).self_stretch().bg(rgb(LINE)))
                .child(if self.apick != 0 { self.fx_picker(cx) } else { self.layer_panel(cx) }));
        if self.device_photo().is_none() && self.apick == 0 {
            panel = panel.child(div().flex().justify_center().child(self.key_picker(cx)));
        }
        self.host(panel)
    }
}

/// Ebenen ohne Bewegung, aber mit eigenen Einstellungen (z. B. Leuchtdauer bei Reaktiv).
fn motion_has_children(l: &Layer) -> bool { l.uses("dur") || l.uses("pause") || l.uses("split") }
