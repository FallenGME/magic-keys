//! Seitenaufbau im Stil einer Geraete-Zentrale: Home (Profile + Geraete-Kacheln) und Geraeteseite
//! (Geraete-Tabs, Abschnittsmenue links, Tastatur gross, Beleuchtungs-Karten darunter).
use super::*;

/// Schnellzonen: Name -> Tasten-IDs (je Layout leicht verschieden).
pub fn zone_ids(name: &str, keys: &[layout::Key]) -> Vec<&'static str> {
    let de = layout::kind() == layout::Kind::IsoDe;
    let fixed: Vec<&str> = match name {
        "WASD" => vec!["w", "a", "s", "d"],
        "QWERTZ" => vec!["q", "w", "e", "r", "t", if de { "z" } else { "y" }],
        "Zahlenblock" => vec!["numlock", "n/", "n*", "n-", "n+", "nenter", "n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9", "n."],
        "Pfeile" => vec!["up", "down", "left", "right"],
        "F-Tasten" => vec!["f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12"],
        "Ziffern" => vec!["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        _ => return keys.iter().filter(|k| !k.label.is_empty()).map(|k| k.id).collect(),
    };
    keys.iter().filter(|k| fixed.contains(&k.id)).map(|k| k.id).collect()
}
pub const ZONES: [&str; 7] = ["Alle", "WASD", "QWERTZ", "Zahlenblock", "Pfeile", "F-Tasten", "Ziffern"];

/// Breite der Tastatur-Ansicht so, dass sie hoechstens `max_h` hoch wird (Grundmass, wird mit sp() skaliert).
/// Anzeigename eines Presets: "03_regenbogen_welle.lua" -> "Regenbogen welle".
pub fn preset_name(p: &std::path::Path) -> String {
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    // eigene Namen (Gross-/Kleinschreibung gewaehlt) unveraendert lassen, nur "_" -> Leerzeichen
    if stem.chars().any(|c| c.is_uppercase()) { return stem.replace('_', " "); }
    let s = stem.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches('_');
    let words: Vec<String> = s.split('_').filter(|w| !w.is_empty()).map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }).collect();
    if words.is_empty() { stem } else { words.join(" ") }
}

pub fn kb_width(ph: &photo::Photo, max_h: f32) -> f32 { (max_h * ph.w / ph.h).min(980.) }

fn hexrgb(h: &str) -> Option<u32> { u32::from_str_radix(h.trim_start_matches('#'), 16).ok() }

impl Studio {
    /// Die vier Funktionsseiten (frueher Dialoge) laufen jetzt als Tab im Inhaltsbereich.
    pub fn host(&self, panel: Div) -> Div { panel.w_full() } // Seite scrollt (pagebody), das Panel waechst mit

    /// 0 Beleuchtung, 1 Geraeteeinstellungen, 3 Animation (Effekte / Presets / Editor), 4 Tasten & Makros
    pub fn active_sect(&self) -> u8 {
        if self.amodal || self.emodal || self.smodal { 3 } else if self.kmodal { 4 } else { self.sect }
    }

    /// Unter-Tab im Animation-Tab: 0 Effekte, 1 Animation Library, 2 Meine Animationen, 3 Editor
    pub fn anim_sub(&self) -> u8 { if self.emodal { 0 } else if self.smodal { if self.amine { 2 } else { 1 } } else { 3 } }

    pub fn set_anim_sub(&mut self, n: u8) {
        self.emodal = false; self.smodal = false; self.amodal = false; self.kmodal = false; self.menu = false;
        match n {
            0 => self.emodal = true,
            1 | 2 => { self.refresh_scripts(); self.smodal = true; self.amine = n == 2; self.rname = None; self.sdel = None; }
            _ => self.editor_open(),
        }
    }

    /// Home: offene Bereiche (Animation, Tasten) schliessen, sonst springt die Ansicht sofort zur Tastatur zurueck.
    pub fn go_home(&mut self) {
        self.amodal = false; self.emodal = false; self.kmodal = false; self.smodal = false; self.menu = false;
        self.page = 0;
    }

    pub fn open_sect(&mut self, n: u8) {
        self.amodal = false; self.emodal = false; self.kmodal = false; self.smodal = false; self.menu = false;
        match n {
            2 | 3 => self.set_anim_sub(0),
            4 => self.kmodal = true,
            5 => self.set_anim_sub(1),
            6 => { self.sect = 6; self.dbg_open(); }
            7 => { self.sect = 7; self.refresh_sound_devices(); self.sound_sync(); }
            _ => self.sect = n,
        }
    }

    pub fn zone_paint(&mut self, name: &str) {
        if self.script.is_some() { self.status = "Ein Skript läuft – es färbt die Tasten. Skript stoppen, dann Zonen nutzen.".into(); return; }
        let ids = zone_ids(name, &self.layout.keys);
        let c = self.cur;
        for id in ids { if let Some(&s) = self.map.get(id) { self.colors[s] = c; } }
        self.rainbow = None;
        self.push();
    }

    /// Gehaeuse um die Tastatur: dunkel (Razer/Logitech) oder hell (ISY) mit Drehregler.
    pub fn chassis(&self, kb: Div, u: f32) -> Div {
        let light = self.proto == Proto::Sino;
        let (bg, line) = if light { (0xe4e4e8, 0xf6f6f8) } else { (0x0b0b0b, 0x2c2c2c) };
        let mut row = div().flex().items_start().gap_3().p(sp(12.)).rounded(sp(14.)).bg(rgb(bg)).border_color(rgb(line)).child(kb);
        if light { row = row.child(div().size(sp(u * 1.2)).rounded_full().bg(linear_gradient(135., linear_color_stop(rgb(0xf4f4f6), 0.), linear_color_stop(rgb(0x9a9aa2), 1.))).border_1().border_color(rgb(0x77777f))); }
        row
    }

    /// Verkleinerte, nicht klickbare Tastatur (Kachel auf Home).
    fn keyboard_preview(&self, u: f32) -> Div {
        let mut d = div().relative().w(sp(self.layout.w * u)).h(sp(self.layout.h * u));
        for k in &self.layout.keys {
            let c = self.key_color(k.id);
            let on = c != [0, 0, 0];
            d = d.child(div().absolute().left(sp(k.x * u)).top(sp(k.y * u)).w(sp(k.w * u - 1.5)).h(sp(k.h * u - 1.5)).rounded(sp(1.5))
                .bg(if on { fill(c) } else { rgb(0x2b2b2b) }));
        }
        d
    }

    fn profile_art(p: &store::Profile) -> Background {
        let lit: Vec<u32> = p.colors.iter().filter_map(|h| hexrgb(h)).filter(|c| *c != 0 && *c != 0x010101).collect();
        if lit.is_empty() { return linear_gradient(90., linear_color_stop(rgb(0x2b2b2b), 0.), linear_color_stop(rgb(0x1f1f1f), 1.)); }
        let (a, b) = (lit[lit.len() / 4], lit[lit.len() * 3 / 4]);
        linear_gradient(90., linear_color_stop(rgb(a), 0.), linear_color_stop(rgb(b), 1.))
    }

    pub fn home(&self, cx: &mut Context<Self>) -> Div {
        let mut tiles = div().flex().flex_wrap().gap_2().w(sp(264.));
        for (i, p) in self.profs.iter().enumerate() {
            let on = p.name == self.set.active;
            let name = p.name.clone();
            tiles = tiles.child(div().id(("prof", i)).w(sp(128.)).flex().flex_col().gap_1().cursor_pointer()
                .child(div().h(sp(64.)).rounded_md().border_2().border_color(rgb(if on { 0xffffff } else { BG })).bg(Self::profile_art(p)))
                .child(div().text_size(sp(12.)).text_color(rgb(if on { TEXT } else { MUTED })).child(p.name.clone()))
                .on_click(cx.listener(move |t, _, _, cx| { t.switch_profile(&name); cx.notify(); })));
        }
        let side = div().flex().flex_col().gap_3().w(sp(300.)).p_4().bg(rgb(PANEL)).border_r_1().border_color(rgb(LINE))
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(sp(16.)).font_weight(FontWeight::SEMIBOLD).child("Profile"))
                .child(div().id("profplus").size(sp(28.)).flex().items_center().justify_center().rounded_md().cursor_pointer().text_size(sp(18.)).text_color(rgb(MUTED))
                    .hover(|s| s.bg(rgb(PANEL2)).text_color(rgb(TEXT))).child("+")
                    .on_click(cx.listener(|t, _, _, cx| { t.reload_profiles(); t.apps = appwatch::running(); t.pmodal = true; cx.notify(); }))))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Ein Profil speichert Farben, Helligkeit, Effekt, Tastenbelegung und Makros."))
            .child(tiles)
            .child(self.btn("profman", "Profile verwalten", false).on_click(cx.listener(|t, _, _, cx| { t.reload_profiles(); t.apps = appwatch::running(); t.pmodal = true; cx.notify(); })))
            .child(div().h(sp(1.)).bg(rgb(LINE)))
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Ein Gerät wird nicht unterstützt? Der Bericht hilft, es einzubauen."))
            .child(self.btn("homerep", "Gerät melden …", false).on_click(cx.listener(|t, _, _, cx| { t.page = 5; cx.notify(); })));

        let tile = |id: &'static str, title: String, sub: String, art: Div, page: u8, cx: &mut Context<Self>| {
            div().id(id).w(sp(248.)).h(sp(248.)).p_4().flex().flex_col().gap_2().rounded_lg().border_1().border_color(rgb(LINE)).bg(rgb(PANEL)).cursor_pointer().hover(|s| s.bg(rgb(PANEL2)))
                .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child(title.to_uppercase()))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(sub))
                .child(div().flex_1().flex().items_center().justify_center().child(art))
                .on_click(cx.listener(move |t, _, _, cx| { t.page = page; t.sect = 0; t.menu = false; cx.notify(); }))
        };
        let mut grid = div().flex().flex_wrap().gap_2().content_start();
        if let Some(k) = &self.kb {
            grid = grid.child(tile("tkb", k.name.clone(), format!("{} · {}", k.status, layout::kind_name(layout::kind())), self.keyboard_preview(8.), 1, cx));
        }
        if let Some(m) = &self.mouse {
            let cols = self.script.as_ref().map_or(self.mcolors, |s| s.io.borrow().mouse);
            let z = |c: Rgb| div().size_full().rounded_full().bg(fill(c)).into_any_element();
            let art = self.mouse_model(0.75, 5, false, Some(z(cols[0])), Some(z(cols[1])));
            grid = grid.child(tile("tmouse", m.name.clone(), format!("{} · Mausrad und Logo", m.status), art, 2, cx));
        }
        if let Some(g) = &self.g15 {
            // einfarbige Tastatur: Stufe als Helligkeit eines blauen Balkens, dazu die M-LEDs
            let lvl = [0x1a2433u32, 0x2b5d9e, 0x4aa3ff][g.state[0].min(2) as usize];
            let mut ms = div().flex().gap_2();
            for i in 0..4 { ms = ms.child(div().size(sp(12.)).rounded_full().bg(rgb(if g.state[2] & (1 << i) != 0 { 0xffb347 } else { 0x2b2b2b }))); }
            let art = div().flex().flex_col().items_center().gap_3().child(div().w(sp(180.)).h(sp(56.)).rounded_md().bg(rgb(lvl)).border_1().border_color(rgb(LINE))).child(ms);
            grid = grid.child(tile("tg15", g.name.to_string(), format!("Noch nicht getestet · Beleuchtung {}", g15::LEVELS[g.state[0].min(2) as usize]), art, 3, cx));
        }
        if self.kb.is_none() && self.mouse.is_none() && self.g15.is_none() && self.others.is_empty() {
            grid = grid.child(div().w(sp(520.)).p_5().flex().flex_col().gap_3().rounded_lg().border_1().border_color(rgb(LINE)).bg(rgb(PANEL))
                .child(div().text_size(sp(15.)).font_weight(FontWeight::SEMIBOLD).child("Kein Gerät verbunden"))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Tastatur oder Maus per USB anschließen, dann „Scannen“ klicken. Neue Geräte werden auch automatisch erkannt. Läuft Razer Synapse, Logitech G HUB oder iCUE, kann es das Gerät blockieren."))
                .child(self.btn("hscan", "Scannen", true).on_click(cx.listener(|t, _, _, cx| { t.connect(); cx.notify(); }))));
        }
        for (i, o) in self.others.iter().enumerate() {
            let (art, sub) = self.gen_tile_art(o);
            grid = grid.child(div().id(("tgen", i)).w(sp(248.)).h(sp(248.)).p_4().flex().flex_col().gap_2().rounded_lg().border_1().border_color(rgb(LINE)).bg(rgb(PANEL)).cursor_pointer().hover(|s| s.bg(rgb(PANEL2)))
                .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child(o.name.to_uppercase()))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(sub))
                .child(div().flex_1().flex().items_center().justify_center().child(art))
                .on_click(cx.listener(move |t, _, _, cx| { t.gen_open(i); cx.notify(); })));
        }
        div().flex_1().min_w_0().flex().child(side)
            .child(div().flex_1().min_w_0().flex().flex_col().gap_4().p_5()
                .child(div().text_size(sp(16.)).font_weight(FontWeight::SEMIBOLD).child("Geräte"))
                .child(grid))
    }

    fn sect_item(&self, id: &'static str, label: &str, on: bool) -> Stateful<Div> {
        div().id(id).flex().items_center().h(sp(34.)).cursor_pointer().text_size(sp(15.))
            .text_color(rgb(if on { 0xffffff } else { MUTED })).hover(|s| s.text_color(rgb(0xffffff)))
            .child(div().w(sp(3.)).h(sp(22.)).mr_4().bg(rgb(if on { 0xffffff } else { BG })))
            .child(label.to_string())
    }

    pub fn device_page(&self, cx: &mut Context<Self>, mouse: bool) -> Div {
        // Geraete-Tabs
        let mut tabs = div().flex().items_end().h(sp(52.)).px_5().gap_1().border_b_1().border_color(rgb(LINE));
        let g15 = self.page == 3 && self.g15.is_some(); // G15: eigene, schlichte Seite (kein RGB)
        let gen = self.page == 4 && self.gsel < self.others.len(); // Geraet ohne Lichtsteuerung
        let mut devs: Vec<(&'static str, String, u8, bool)> = [(self.kb.as_ref(), "dtab_kb", 1u8, !mouse && !g15 && !gen), (self.mouse.as_ref(), "dtab_ms", 2u8, mouse && !gen)].into_iter()
            .filter_map(|(d, i, p, o)| d.map(|k| (i, k.name.clone(), p, o))).collect();
        if let Some(g) = &self.g15 { devs.push(("dtab_g15", g.name.to_string(), 3, g15)); }
        for (sid, name, pg, on) in devs {
            tabs = tabs.child(div().id(sid).px_4().h_full().flex().flex_col().justify_end().cursor_pointer()
                .child(div().pb_2().text_size(sp(13.)).text_color(rgb(if on { 0xffffff } else { MUTED })).child(name))
                .child(div().h(sp(2.)).bg(rgb(if on { 0xffffff } else { BG })))
                .on_click(cx.listener(move |t, _, _, cx| { t.page = pg; t.sect = 0; cx.notify(); })));
        }
        for (i, o) in self.others.iter().enumerate() {
            let on = gen && self.gsel == i;
            tabs = tabs.child(div().id(("dtab_gen", i)).px_4().h_full().flex().flex_col().justify_end().cursor_pointer()
                .child(div().pb_2().text_size(sp(13.)).text_color(rgb(if on { 0xffffff } else { MUTED })).child(o.name.clone()))
                .child(div().h(sp(2.)).bg(rgb(if on { 0xffffff } else { BG })))
                .on_click(cx.listener(move |t, _, _, cx| { t.gen_open(i); cx.notify(); })));
        }
        if gen {
            let d = &self.others[self.gsel];
            let has_model = d.kind == crate::generic::GKind::Kb && self.gen_model(d).is_some();
            let cur = if self.sect == 4 && has_model { 4 } else if self.sect == 6 { 6 } else { 0 };
            let menu = div().flex().flex_col().gap_1().w(sp(230.)).flex_none().pt_6().pl_5()
                .child(div().text_size(sp(24.)).mb_4().child(d.name.clone()))
                .child(self.sect_item("s_gmod", "Modell", cur == 0).on_click(cx.listener(|t, _, _, cx| { t.sect = 0; cx.notify(); })))
                .when(has_model, |m| m.child(self.sect_item("s_gkeys", "Tasten & Makros", cur == 4).on_click(cx.listener(|t, _, _, cx| { t.sect = 4; cx.notify(); }))))
                .child(self.sect_item("s_dbg", "Debug", cur == 6).on_click(cx.listener(|t, _, _, cx| { t.sect = 6; t.dbg_open(); cx.notify(); })));
            let body = match cur { 4 => self.keys_panel(cx), 6 => self.debug_page(cx), _ => self.gen_body(cx) };
            return div().flex_1().min_w_0().min_h_0().flex().flex_col().child(tabs)
                .child(div().flex_1().min_w_0().min_h_0().flex().child(menu).child(div().id("pagebody").flex_1().min_w_0().min_h_0().p_5().overflow_y_scroll().child(body)));
        }
        let title = if g15 { self.g15.as_ref().map(|g| g.name.to_string()) } else if mouse { self.mouse.as_ref().map(|m| m.name.clone()) } else { self.kb.as_ref().map(|k| k.name.clone()) }.unwrap_or_default();
        let cur = if g15 { if self.sect == 6 { 6 } else { 0 } } else { self.active_sect() };
        let mut menu = div().flex().flex_col().gap_1().w(sp(230.)).flex_none().pt_6().pl_5()
            .child(div().text_size(sp(24.)).mb_4().child(title))
            .child(self.sect_item("s_light", "Beleuchtung", cur == 0).on_click(cx.listener(|t, _, _, cx| { t.open_sect(0); cx.notify(); })));
        let dbg_item = self.sect_item("s_dbg", "Debug", cur == 6).on_click(cx.listener(|t, _, _, cx| { t.open_sect(6); cx.notify(); }));
        if g15 {
            let menu = menu.child(dbg_item);
            let body = if cur == 6 { self.debug_page(cx) } else { self.g15_page(cx) };
            return div().flex_1().min_w_0().min_h_0().flex().flex_col().child(tabs)
                .child(div().flex_1().min_w_0().min_h_0().flex().child(menu).child(div().id("pagebody").flex_1().min_w_0().min_h_0().p_5().overflow_y_scroll().child(body)));
        }
        if !mouse {
            menu = menu
                .child(self.sect_item("s_anim", if self.script.is_some() { "● Animation" } else { "Animation" }, cur == 3).on_click(cx.listener(|t, _, _, cx| { t.open_sect(3); cx.notify(); })))
                .child(self.sect_item("s_keys", "Tasten & Makros", cur == 4).on_click(cx.listener(|t, _, _, cx| { t.open_sect(4); cx.notify(); })));
        }
        if !mouse { menu = menu.child(self.sect_item("s_snd", "Geräusche", cur == 7).on_click(cx.listener(|t, _, _, cx| { t.open_sect(7); cx.notify(); }))); }
        menu = menu.child(self.sect_item("s_set", "Geräteeinstellungen", cur == 1).on_click(cx.listener(|t, _, _, cx| { t.open_sect(1); cx.notify(); })))
            .child(dbg_item);

        let content = if !mouse && cur == 3 { self.anim_page(cx) }
            else if !mouse && cur == 4 { self.keys_panel(cx) }
            else if !mouse && cur == 7 { self.sound_page(cx) }
            else if cur == 1 { self.device_settings(cx, mouse) } else if cur == 6 { self.debug_page(cx) } else if mouse {
            div().flex().flex_col().gap_4().child(div().flex().child(self.mouse_card(cx))).child(self.controls(cx, true))
        } else {
            let unmapped = self.layout.keys.iter().filter(|k| !k.label.is_empty() && !self.map.contains_key(k.id)).count();
            div().flex().flex_col().gap_4()
                .child(ui_card()
                    .child(div().flex().items_center().justify_between()
                        .child(div().flex().items_center().gap_2()
                            .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(self.kb.as_ref().map_or(String::new(), |k| k.name.clone())))
                            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("{} · {} · {} Tasten", self.kb.as_ref().map_or("", |k| k.status), layout::kind_name(layout::kind()), self.layout.keys.iter().filter(|k| !k.label.is_empty()).count()))))
                        .child(div().flex().items_center().gap_2().text_size(sp(12.)).text_color(rgb(MUTED))
                        .child(div().size(sp(14.)).rounded_sm().bg(fill(self.cur)).border_1().border_color(rgb(LINE)))
                        .child(format!("Klicken oder ziehen färbt · Rechtsklick löscht{}", if unmapped > 0 { format!(" · {unmapped} Tasten ohne LED – anklicken zum Zuweisen") } else { String::new() }))))
                    .child(div().flex().justify_center().child(match self.device_photo() {
                        Some(ph) => self.photo_keyboard(cx, &ph, kb_width(&ph, 300.), photo::KbMode::Paint),
                        None => self.chassis(self.keyboard(cx, 40., false), 40.),
                    })))
                .child(self.controls(cx, false))
        };
        div().flex_1().min_w_0().min_h_0().flex().flex_col().child(tabs)
            .child(div().flex_1().min_w_0().min_h_0().flex().child(menu).child(div().id("pagebody").flex_1().min_w_0().min_h_0().p_5().overflow_y_scroll().child(content)))
    }

    /// Animation-Tab: Live-Tastatur oben, darunter Effekte, Animation-Presets oder der visuelle Editor.
    fn anim_page(&self, cx: &mut Context<Self>) -> Div {
        let sub = self.anim_sub();
        let mut tabs = div().flex().flex_wrap().gap_1();
        for (i, name) in ["Effekte", "Animation Library", "Meine Animationen", "Editor"].into_iter().enumerate() {
            let n = i as u8;
            tabs = tabs.child(self.btn(("asub", i), name, sub == n).on_click(cx.listener(move |t, _, _, cx| { t.set_anim_sub(n); cx.notify(); })));
        }
        let status = match self.script.as_ref().map(|s| (s.path.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), preset_name(&s.path))) {
            Some((stem, _)) if stem == "vorschau" => "Läuft: Vorschau aus dem Editor".to_string(),
            Some((stem, _)) if stem == "effekt_aktiv" => "Läuft: Effekt".into(),
            Some((_, name)) => format!("Läuft: {name}"),
            None => "Keine Animation aktiv".into(),
        };
        let preview = match self.device_photo() {
            Some(ph) => self.photo_keyboard(cx, &ph, kb_width(&ph, if sub == 3 { 210. } else { 180. }), if sub == 3 { photo::KbMode::Layer } else { photo::KbMode::View }),
            None => self.chassis(self.keyboard(cx, 30., false), 30.),
        };
        let body = match sub { 0 => self.effects_panel(cx), 1 => self.scripts_panel(cx, false), 2 => self.scripts_panel(cx, true), _ => self.editor_panel(cx) };
        div().flex().flex_col().gap_4()
            .child(ui_card()
                .child(div().flex().flex_wrap().items_center().justify_between().gap_2()
                    .child(tabs)
                    .child(div().flex().items_center().gap_2().text_size(sp(12.)).text_color(rgb(if self.script.is_some() { OK } else { MUTED }))
                        .child(div().size(sp(8.)).rounded_full().bg(rgb(if self.script.is_some() { OK } else { LINE }))).child(status)))
                .child(div().flex().justify_center().child(preview))
                .when(sub == 3, |d| d.child(div().text_size(sp(11.)).text_color(rgb(MUTED)).text_center()
                    .child("Tasten anklicken nimmt sie in die gewählte Ebene auf oder heraus. Blau umrandet = gehört zur Ebene, blass = nicht."))))
            .child(body)
    }

    fn device_settings(&self, cx: &mut Context<Self>, mouse: bool) -> Div {
        let card = |title: &str| ui_card().child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(title.to_string()));
        let mut out = div().flex().flex_col().gap_4();
        if !mouse && self.proto.full_layout() {
            let mut row = div().flex().gap_2();
            for (i, (k, _, name)) in layout::KINDS.iter().enumerate() {
                let k = *k; let on = layout::kind() == k;
                row = row.child(self.btn(("lay", i), name, on).on_click(cx.listener(move |t, _, _, cx| { t.set_layout(k); cx.notify(); })));
            }
            out = out.child(card("Tastaturlayout").child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Muss zu den aufgedruckten Tasten passen, sonst stimmen die Farben nicht.")).child(row));
        }
        if let Some(k) = if mouse { self.mouse.as_ref() } else { self.kb.as_ref() } {
            let mut caps = card("Fähigkeiten");
            for (f, st, note) in k.proto.caps(k.status) {
                let col = match st { "Unterstützt" => OK, "Nicht unterstützt" => WARN, _ => MUTED };
                caps = caps.child(div().flex().items_center().gap_3().text_size(sp(12.))
                    .child(div().w(sp(170.)).child(f)).child(div().w(sp(140.)).text_color(rgb(col)).child(st)).child(div().flex_1().text_color(rgb(MUTED)).child(note)));
            }
            out = out.child(caps);
        }
        if !mouse {
            let tog = |id: &'static str, label: &str, on: bool, cx: &mut Context<Self>, f: fn(&mut store::Settings) -> &mut bool| {
                self.btn(id, label, on).on_click(cx.listener(move |t, _, _, cx| {
                    { let v = f(&mut t.set); *v = !*v; }
                    t.locks = keys::locks(); t.save_settings(); t.push(); cx.notify();
                }))
            };
            let mut looks = div().flex().gap_2();
            for (i, (k, name)) in [("auto", "Automatisch (nach Modell)"), ("white", "Weiß"), ("black", "Schwarz")].into_iter().enumerate() {
                looks = looks.child(self.btn(("klook", i), name, self.set.kb_look == k).on_click(cx.listener(move |t, _, _, cx| { t.set.kb_look = k.into(); t.save_settings(); cx.notify(); })));
            }
            out = out.child(card("Tastaturfarbe in der Ansicht").child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Farbe von Gehäuse und Tastenkappen in der Vorschau. Die Beleuchtung bleibt davon unberührt.")).child(looks));
            out = out.child(card("Lock-Anzeige").child(div().text_size(sp(12.)).text_color(rgb(MUTED))
                    .child("Die Taste leuchtet in fester Farbe, solange sie eingerastet ist – auch über Farben und Animationen. Caps orange, Num blau."))
                .child(div().flex().gap_2()
                    .child(tog("lockc", if self.set.lock_caps { "Caps Lock: an" } else { "Caps Lock: aus" }, self.set.lock_caps, cx, |s| &mut s.lock_caps))
                    .child(tog("lockn", if self.set.lock_num { "Num Lock: an" } else { "Num Lock: aus" }, self.set.lock_num, cx, |s| &mut s.lock_num))));
            out = out.child(card("LED-Positionen").child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Prüft, ob jede Taste die richtige LED ansteuert, und korrigiert die Zuordnung."))
                .child(div().flex().child(self.btn("check", "LED-Positionen prüfen", false).on_click(cx.listener(|t, _, _, cx| { t.modal = true; t.sel = None; cx.notify(); })))));
        }
        out.child(card("Programm").child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(format!("Magic Keys v{}", updater::VERSION)))
            .child(div().flex().child(self.btn("recheck2", "Nach Updates suchen", false).on_click(cx.listener(|t, _, _, cx| { t.status = "Suche nach Updates …".into(); updater::start(&t.upd); cx.notify(); })))))
    }
}
