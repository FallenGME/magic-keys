//! Geraetefotos als Hintergrund der Tastatur-Ansicht: nur Gehaeuse, Drehknopf und Anzeigen (Tasten und eingebrannte
//! RGB-Beleuchtung sind aus dem Foto entfernt, siehe assets/photos). Die Tasten zeichnet Magic Keys darueber.
//! Bilder liegen in hoeherer Aufloesung vor; Koordinaten unten sind in Logik-Pixeln (w x h).
//! Die Tastenpositionen im Foto sind von Hand eingemessen (Pixel im eingebetteten Bild).
use super::*;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub enum Model { Ornata, WhiteIsy }

/// Wofuer die Tastatur-Ansicht gerade dient.
#[derive(Clone, Copy, PartialEq)]
pub enum KbMode {
    /// Beleuchtung: Klick/Ziehen faerbt, Rechtsklick loescht
    Paint,
    /// Tasten & Makros: Live-Farben, Klick waehlt die Taste, umbelegte Tasten bernsteinfarben umrandet
    Keys,
    /// Animations-Editor: Klick nimmt die Taste in die gewaehlte Ebene auf bzw. heraus
    Layer,
    /// Nur Live-Vorschau
    View,
}

/// img = None: Gehaeuse wird gezeichnet (nachgebaute Form, bei jeder Groesse scharf).
pub struct Photo { pub model: Model, pub w: f32, pub h: f32, pub img: Option<Arc<Image>> }

/// Foto fuer das verbundene Geraet, falls eines eingemessen ist.
pub fn for_device(name: &str, proto: Proto) -> Option<Photo> {
    match proto {
        Proto::Razer if name.contains("Ornata") => Some(Photo { model: Model::Ornata, w: 1358., h: 456., img: None }),
        Proto::Sino => Some(Photo { model: Model::WhiteIsy, w: 1952., h: 830., img: None }),
        _ => None,
    }
}

/// Rechteck (x, y, w, h) der Taste im Foto, in Foto-Pixeln. None = Taste kommt auf diesem Foto nicht vor.
pub fn rect(model: Model, k: &layout::Key) -> Option<(f32, f32, f32, f32)> {
    match model {
        Model::Ornata => {
            let p = 56.3;
            if k.y == 0.0 { // obere Reihe: Gruppen mit eigenen Abstaenden
                let id = k.id;
                let (x, w) = if id == "escape" { (37., p - 6.) }
                    else if let Some(n) = id.strip_prefix('f').and_then(|n| n.parse::<usize>().ok()) {
                        let (base, i) = match n { 1..=4 => (155., n - 1), 5..=8 => (405., n - 5), _ => (657., n - 9) };
                        (base + p * i as f32, p - 6.)
                    } else if let Some(i) = ["printscreen", "scrolllock", "pause"].iter().position(|x| *x == id) { (905. + 56.7 * i as f32, p - 6.) }
                    else if let Some(i) = ["mprev", "mplay", "mnext"].iter().position(|x| *x == id) { (1092. + 56.7 * i as f32, p - 6.) }
                    else if id == "mmute" { (1265., 50.) } else { return None };
                return Some((x, 46., w, p - 6.));
            }
            let x = 40. + p * k.x + if k.x >= 15.25 { 4. } else { 0. } + if k.x >= 18.5 { 6. } else { 0. };
            Some((x, 46. + p * k.y, p * k.w - 6., p * k.h - 6.))
        }
        Model::WhiteIsy => {
            // Raster 115,2 px; die F-Reihe sitzt etwas tiefer als das Raster es ergaebe
            let p = 115.2;
            let top = if k.y == 0.0 { 52. } else { 203. + p * (k.y - 1.4) };
            Some((52. + p * k.x, top, p * k.w - 6., p * k.h - 8.))
        }
    }
}


/// Farben der Tastatur-Ansicht. Alle Werte sind neutrale Grautoene (R = G = B), damit nichts gruenlich, tuerkis oder bläulich wirkt.
/// Die RGB-Beleuchtung faerbt nie diese Grundfarben, sie liegt als eigene Ebene darunter (Zwischenraeume) bzw. in der Beschriftung.
#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    case_hi: u32, case_lo: u32, case_edge: u32,   // aeusseres Gehaeuse
    top_hi: u32, top_lo: u32, top_edge: u32,      // Oberseite (Rahmen um das Tastenfeld)
    hl: u32,                                      // Lichtkante oben
    well: u32,                                    // Tastenwanne (Boden zwischen den Kappen)
    cap_hi: u32, cap_lo: u32, cap_side: u32,      // Kappe: Oberflaeche oben/unten, Seitenwand
    cap_hl: u32,                                  // Lichtkante auf der Kappe (RGBA)
    drop: u32,                                    // Schlagschatten der Kappe (RGBA)
    leg_off: u32,                                 // Beschriftung ohne Licht
    knob_hi: u32, knob_lo: u32, knob_edge: u32, knob_mark: u32,
    panel: u32, panel_edge: u32, ind: u32,        // Anzeigefeld der ISY und Status-LEDs
}

impl Look {
    pub fn black() -> Look { Look { dark: true,
        case_hi: 0x232323, case_lo: 0x141414, case_edge: 0x333333, top_hi: 0x191919, top_lo: 0x121212, top_edge: 0x262626, hl: 0x3a3a3a, well: 0x080808,
        cap_hi: 0x2c2c2c, cap_lo: 0x1d1d1d, cap_side: 0x0c0c0c, cap_hl: 0xffffff1c, drop: 0x000000a0, leg_off: 0xd4d4d4,
        knob_hi: 0x3a3a3a, knob_lo: 0x161616, knob_edge: 0x0c0c0c, knob_mark: 0xd4d4d4, panel: 0x101010, panel_edge: 0x2a2a2a, ind: 0xd4d4d4 } }
    pub fn white() -> Look { Look { dark: false,
        case_hi: 0xf4f4f4, case_lo: 0xdedede, case_edge: 0xc4c4c4, top_hi: 0xebebeb, top_lo: 0xe3e3e3, top_edge: 0xd0d0d0, hl: 0xffffff, well: 0xc9c9c9,
        cap_hi: 0xfbfbfb, cap_lo: 0xe9e9e9, cap_side: 0xb9b9b9, cap_hl: 0xffffffe0, drop: 0x00000040, leg_off: 0x353535,
        knob_hi: 0xf6f6f6, knob_lo: 0xa8a8a8, knob_edge: 0x9a9a9a, knob_mark: 0x8a8a8a, panel: 0xe8e8e8, panel_edge: 0xc4c4c4, ind: 0x3a3a3a } }
}

fn rgba_of(c: u32, a: f32) -> Rgba { rgba((c << 8) | (a.clamp(0., 1.) * 255.) as u32) }
fn shade(c: Rgb, a: f32) -> Rgba { rgba(((c[0] as u32) << 24) | ((c[1] as u32) << 16) | ((c[2] as u32) << 8) | (a.clamp(0., 1.) * 255.) as u32) }
fn scale(c: Rgb, b: u32) -> Rgb { [(c[0] as u32 * b / 100) as u8, (c[1] as u32 * b / 100) as u8, (c[2] as u32 * b / 100) as u8] }

/// Beschriftungsfarbe einer beleuchteten Taste: Farbton der LED, aber immer mit genug Kontrast zur Kappe.
fn legend_lit(c: Rgb, dark: bool) -> u32 {
    let l = lum(c).max(1) as f32;
    let o = if dark {
        let t = if l >= 170. { 0.0 } else { ((170. - l) / (255. - l)).max(0.25) }; // dunkle Farben Richtung Weiss aufhellen
        let m = |v: u8| (v as f32 + (255. - v as f32) * t) as u32; (m(c[0]) << 16) | (m(c[1]) << 8) | m(c[2])
    } else {
        let k = if l <= 105. { 1.0 } else { 105. / l }; // helle Farben abdunkeln, Farbton bleibt
        let m = |v: u8| (v as f32 * k) as u32; (m(c[0]) << 16) | (m(c[1]) << 8) | m(c[2])
    };
    o
}

impl Studio {
    /// Foto/Modell des verbundenen Tastatur-Geraets (Debug-Argument "isy": ISY-Ansicht ohne Geraet).
    pub fn device_photo(&self) -> Option<Photo> {
        self.kb.as_ref().and_then(|k| for_device(&k.name, self.proto))
            .or_else(|| DEBUG_ISY.load(std::sync::atomic::Ordering::Relaxed).then(|| for_device("ISY", Proto::Sino)).flatten())
            .or_else(|| DEBUG_ORN.load(std::sync::atomic::Ordering::Relaxed).then(|| for_device("Ornata", Proto::Razer)).flatten())
    }

    /// Farbwelt der Ansicht: Einstellung „Tastaturfarbe“, sonst nach Modell (Ornata schwarz, ISY weiss).
    pub fn look(&self, model: Model) -> Look {
        match self.set.kb_look.as_str() { "white" => Look::white(), "black" => Look::black(), _ => if model == Model::WhiteIsy { Look::white() } else { Look::black() } }
    }

    /// Oberseite des Gehaeuses (x, y, w, h, Radius) in Foto-Pixeln: hier wird das Licht zugeschnitten, es kommt nie an den Rahmen.
    fn top_rect(model: Model, ph: &Photo) -> (f32, f32, f32, f32, f32) {
        match model { Model::Ornata => (16., 18., ph.w - 32., ph.h - 34., 10.), Model::WhiteIsy => (22., 22., ph.w - 44., ph.h - 44., 34.) }
    }

    /// Tastatur als Ansicht aus getrennten Ebenen (von unten nach oben):
    /// 1 Gehaeuse, 2 Tastenwannen, 3 RGB-Licht (zugeschnitten auf die Oberseite), 4 Kappen (Schatten, Seitenwand, Oberflaeche, Lichtkante), 5 Beschriftung.
    /// Jede Taste bekommt exakt dieselben Ebenen in derselben Groesse – Nachbarn spielen fuer das Licht keine Rolle.
    pub fn photo_keyboard(&self, cx: &mut Context<Self>, ph: &Photo, width: f32, mode: KbMode) -> Div {
        let layer_keys = if mode == KbMode::Layer { self.alayers.get(self.asel).map(|l| l.keys.clone()) } else { None };
        let all_ids: Vec<String> = self.layout.keys.iter().filter(|k| k.join != 2 && !k.label.is_empty()).map(|k| k.id.to_string()).collect();
        let s = width / ph.w;
        let look = self.look(ph.model);
        let big = ph.model == Model::WhiteIsy;
        // Schrift waechst/schrumpft mit der Tastatur (Bezug: Groesse im Beleuchtung-Tab)
        let fs = width / crate::pages::kb_width(ph, 300.);
        let g = if big { 115.2 / 56.3 } else { 1.0 }; // Foto-Pixel pro Ornata-Pixel
        let (pad, side, top, bot, rad) = (1.5 * g, 4.5 * g, 2.5 * g, 7. * g, 6. * g);
        let px_ = |v: f32| sp(v * s);
        let mut d = div().relative().w(sp(width)).h(sp(ph.h * s));
        match &ph.img {
            Some(im) => d = d.child(img(im.clone()).absolute().left(px(0.)).top(px(0.)).w(sp(width)).h(sp(ph.h * s))),
            None => d = self.drawn_body(d, ph, s, look),
        }
        // Ebene 3: Licht. Eigener Container, auf die Oberseite zugeschnitten (overflow_hidden) – Licht laeuft nie ueber den Rahmen.
        let (tx, ty, tw, th, tr) = Self::top_rect(ph.model, ph);
        let mut glow = div().absolute().left(px_(tx)).top(px_(ty)).w(px_(tw)).h(px_(th)).rounded(px_(tr)).overflow_hidden();
        let (go, blur) = (2.5 * g, 4.5 * g); // feste Werte fuer alle Tasten: Saum im Zwischenraum und weicher Auslaeufer
        let mut caps = Vec::new();
        for (i, k) in self.layout.keys.iter().enumerate() {
            if k.label.is_empty() && k.join != 2 { continue; }
            let Some((x, y, w, h)) = rect(ph.model, k) else { continue };
            let (x, mut y, w, mut h) = (x - pad, y - pad, w + 2. * pad, h + 2. * pad);
            // unterer Teil einer L-Taste (ISO-Enter): nach oben verlaengern, damit er mit dem oberen Teil verschmilzt
            let (face_top, face_bot) = if k.join == 2 { let ext = if big { 8. } else { 6. } - 2. * pad; y -= ext; h += ext; (-(bot + 1.), bot) } else { (top, bot) };
            let id = k.id;
            let c = self.key_color(id);
            let on = c != [0, 0, 0];
            let cd = scale(c, self.bright); // so hell, wie die Tastatur gerade leuchtet (Helligkeitssteuerung)
            let inside = layer_keys.as_ref().map_or(true, |ks| ks.as_ref().map_or(true, |v| v.iter().any(|x| x == id)));
            let fade = if mode == KbMode::Layer && !inside { 0.35 } else if mode == KbMode::Keys && crate::keys::vk_of(id).is_none() { 0.45 } else { 1.0 };
            if on {
                glow = glow.child(div().absolute().left(px_(x - go - tx)).top(px_(y - go - ty)).w(px_(w + 2. * go)).h(px_(h + 2. * go))
                    .rounded(px_(rad + go)).bg(shade(cd, 0.85 * fade))
                    .when(k.join == 1, |d| d.rounded_br_none()).when(k.join == 2, |d| d.rounded_t_none())
                    .when(k.join == 0, |d| d.shadow(vec![BoxShadow { color: shade(cd, 0.5 * fade).into(), offset: point(px(0.), px(0.)), blur_radius: px_(blur), spread_radius: px(0.), inset: false }])));
            }
            let (mut hi, mut lo) = (rgb(look.cap_hi), rgb(look.cap_lo));
            let mid = Rgba { r: (hi.r + lo.r) / 2., g: (hi.g + lo.g) / 2., b: (hi.b + lo.b) / 2., a: 1. };
            if k.join == 1 { lo = mid } else if k.join == 2 { hi = mid } // L-Taste: Verlauf ueber beide Teile, kein Sprung an der Naht
            let mut e = div().id(("pk", i)).absolute().left(px_(x)).top(px_(y)).w(px_(w)).h(px_(h)).rounded(px_(rad)).bg(rgb(look.cap_side)).cursor_pointer()
                .when(k.join == 1, |d| d.rounded_br_none()).when(k.join == 2, |d| d.rounded_t_none()) // Nahtstellen der L-Taste eckig
                .when(k.join == 0, |d| d.shadow(vec![BoxShadow { color: rgba_of(look.drop >> 8, (look.drop & 0xff) as f32 / 255.).into(), offset: point(px(0.), px_(1.6 * g)), blur_radius: px_(2.6 * g), spread_radius: px(0.), inset: false }]))
                .child(div().absolute().left(px_(side)).right(px_(side)).top(px_(face_top)).bottom(px_(face_bot)).rounded(px_(rad - 1.))
                    .when(k.join == 1, |d| d.rounded_br_none()).when(k.join == 2, |d| d.rounded_t_none())
                    .bg(linear_gradient(180., linear_color_stop(hi, 0.), linear_color_stop(lo, 1.)))
                    .when(k.join != 2, |f| f.child(div().absolute().left(px_(rad)).right(px_(rad)).top(px(0.)).h(px(1.)).bg(rgba_of(look.cap_hl >> 8, (look.cap_hl & 0xff) as f32 / 255.)))) // Lichtkante
                    .when(k.join != 2, |f| f.child(self.legend(k, on.then_some(cd), look, fs))));
            if fade < 1.0 { e = e.opacity(fade); }
            match mode {
                KbMode::Keys => {
                    let sel = self.ksel.as_deref() == Some(id);
                    let pend = self.kpend.iter().any(|x| x == id);
                    let remapped = self.remaps.iter().any(|(x, _)| x == id);
                    if k.join != 2 && (sel || pend || remapped) { e = e.border_2().border_color(rgb(if sel { ACCENT } else if pend { OK } else { 0xe8a23c })); }
                    caps.push(e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.kclick(id); cx.notify(); })));
                    continue;
                }
                KbMode::Layer => {
                    if inside && k.join != 2 && layer_keys.as_ref().is_some_and(|ks| ks.is_some()) { e = e.border_2().border_color(rgb(ACCENT)); }
                    let all = all_ids.clone();
                    caps.push(e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.layer_toggle_key(id, &all); cx.notify(); })));
                    continue;
                }
                KbMode::View => { caps.push(e.cursor_default()); continue; }
                KbMode::Paint => {}
            }
            if self.map.get(id).is_none() && k.join != 2 { e = e.border_1().border_color(rgb(0x8a5a30)); }
            e = e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.just_bound = false; t.press(id); cx.notify(); }))
                .on_mouse_down(MouseButton::Right, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.paint(id, true); cx.notify(); }))
                .on_mouse_move(cx.listener(move |t, ev: &MouseMoveEvent, _, cx| {
                    match ev.pressed_button { Some(MouseButton::Left) => t.paint(id, false), Some(MouseButton::Right) => t.paint(id, true), _ => return }
                    cx.notify();
                }));
            caps.push(e);
        }
        d.child(glow).children(caps)
    }

    /// Gehaeuse und Tastenwannen. Eine einzige Wannenflaeche je Taste (ueberlappende verschmelzen zu Bloecken): keine Raender, keine doppelten Konturen.
    fn drawn_body(&self, mut d: Div, ph: &Photo, s: f32, l: Look) -> Div {
        let p = |v: f32| sp(v * s);
        let r = |x: f32, y: f32, w: f32, h: f32| div().absolute().left(p(x)).top(p(y)).w(p(w)).h(p(h));
        let grad = |a: u32, b: u32| linear_gradient(180., linear_color_stop(rgb(a), 0.), linear_color_stop(rgb(b), 1.));
        let isy = ph.model == Model::WhiteIsy;
        let (tx, ty, tw, th, tr) = Self::top_rect(ph.model, ph);
        let wells: Vec<_> = self.layout.keys.iter().filter(|k| !(k.label.is_empty() && k.join != 2)).filter_map(|k| rect(ph.model, k)).collect();
        if isy {
            d = d.child(r(4., 4., ph.w - 8., ph.h - 8.).rounded(p(46.)).border_1().border_color(rgb(l.case_edge)).bg(grad(l.case_hi, l.case_lo)));
        } else {
            d = d.child(r(664., 0., 30., 12.).rounded_t(p(4.)).bg(rgb(l.case_edge))); // Kabelnase
            d = d.child(r(4., 6., ph.w - 8., ph.h - 10.).rounded(p(16.)).border_1().border_color(rgb(l.case_edge)).bg(grad(l.case_hi, l.case_lo)));
        }
        d = d.child(r(tx, ty, tw, th).rounded(p(tr)).border_1().border_color(rgb(l.top_edge)).bg(grad(l.top_hi, l.top_lo)));
        d = d.child(r(tx + if isy { 48. } else { 24. }, ty + 1., tw - if isy { 96. } else { 48. }, if isy { 2. } else { 1. }).bg(rgb(l.hl)));
        let (ox, oy_t, ow, oh, wr) = if isy { (22., 20., 44., 42., 19.) } else { (9., 9., 18., 18., 8.) };
        for &(x, y, w, h) in &wells { d = d.child(r(x - ox, y - oy_t, w + ow, h + oh).rounded(p(wr)).bg(rgb(l.well))); }
        if isy {
            // Drehknopf oben rechts
            let (cx, cy) = (1872., 107.);
            d = d.child(r(cx - 70., cy - 66., 140., 140.).rounded_full().bg(rgba_of(l.well, 0.55)));
            d = d.child(r(cx - 70., cy - 70., 140., 140.).rounded_full().border_2().border_color(rgb(l.knob_edge)).bg(linear_gradient(135., linear_color_stop(rgb(l.knob_hi), 0.), linear_color_stop(rgb(l.knob_lo), 1.))));
            d = d.child(r(cx - 54., cy - 54., 108., 108.).rounded_full().bg(linear_gradient(315., linear_color_stop(rgb(l.knob_hi), 0.), linear_color_stop(rgb(l.knob_lo), 1.))));
            d = d.child(r(cx - 4., cy - 48., 8., 22.).rounded_full().bg(rgb(l.knob_mark)));
            // Anzeigen: Caps (A), Windows-Sperre (Schloss), Mac
            d = d.child(r(1786., 538., 112., 126.).rounded(p(12.)).border_1().border_color(rgb(l.panel_edge)).bg(rgb(l.panel)));
            for (i, lbl) in ["A", "", "Mac"].iter().enumerate() {
                let y = 566. + 38. * i as f32;
                d = d.child(r(1816., y - 3., 20., 8.).rounded_full().bg(rgba_of(l.ind, if i == 2 { 0.5 } else { 0.8 })));
                if i == 1 {
                    d = d.child(r(1844., y - 9., 18., 14.).rounded(p(3.)).bg(rgb(l.ind)));
                    d = d.child(r(1847., y - 18., 12., 12.).rounded_t(p(6.)).border_2().border_color(rgb(l.ind)));
                } else {
                    d = d.child(r(1840., y - 17., 60., 30.).text_size(p(if i == 0 { 26. } else { 20. })).font_weight(FontWeight::BOLD).text_color(rgb(l.ind)).child(*lbl));
                }
            }
        } else {
            for i in 0..5 { d = d.child(r(928. + 28.3 * i as f32, 250., 6., 6.).rounded_full().bg(rgba_of(l.ind, if i == 3 { 0.35 } else { 0.9 }))); }
        }
        d
    }

    /// Beschriftung einer Taste: was sie gerade ausloest (Umbelegung, Kombination, Makro, aus) oder ihr normales Zeichen.
    /// Bei Umbelegung steht das Original klein in der Ecke. `lit` = Farbe der LED (schon mit Helligkeit), dann leuchtet die Schrift in dieser Farbe.
    fn legend(&self, k: &layout::Key, lit: Option<Rgb>, l: Look, fs: f32) -> Div {
        let bound = self.remaps.iter().find(|(x, _)| x == k.id).map(|(_, a)| match a {
            store::Action::Disable => "–".to_string(),
            store::Action::Remap(t) => self.key_label(t),
            store::Action::Combo(ks) => ks.iter().map(|x| self.key_label(x)).collect::<Vec<_>>().join("+"),
            store::Action::Macro(m) => m.clone(),
        });
        let text = bound.clone().unwrap_or_else(|| k.label.to_string());
        let col_u = lit.map_or(l.leg_off, |c| legend_lit(c, l.dark));
        let col = rgb(col_u);
        let big = !l.dark; // Schriftgroessen wie bisher: weisse ISY gross, schwarze Ornata klein
        let _ = big;
        let isy = self.device_photo().is_some_and(|p| p.model == Model::WhiteIsy);
        // Medientasten: Symbole statt Emoji-Zeichen
        if let (Some(ic), None) = (key_icon(k.id), &bound) {
            return div().absolute().inset_0().flex().items_center().justify_center().child(icon(ic, if isy { 16. } else { 13. } * fs, col_u));
        }
        let n = text.chars().count();
        let size = if isy { 14. } else { 12. } - if n > 5 { 4. } else if n > 3 { 2.5 } else { 0. };
        let mut d = div().absolute().inset_0().flex().items_center().justify_center().overflow_hidden().text_color(col).text_size(sp(size * fs))
            .when(bound.is_some(), |d| d.font_weight(FontWeight::SEMIBOLD)).child(text);
        if bound.is_some() {
            d = d.child(div().absolute().left(sp(3. * fs)).top(sp(fs)).text_size(sp(if isy { 9. } else { 8. } * fs)).opacity(0.65).child(k.label));
        }
        d
    }
}
