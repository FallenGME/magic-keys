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

impl Studio {
    /// Foto/Modell des verbundenen Tastatur-Geraets (Debug-Argument "isy": ISY-Ansicht ohne Geraet).
    pub fn device_photo(&self) -> Option<Photo> {
        self.kb.as_ref().and_then(|k| for_device(&k.name, self.proto))
            .or_else(|| DEBUG_ISY.load(std::sync::atomic::Ordering::Relaxed).then(|| for_device("ISY", Proto::Sino)).flatten())
    }

    /// Tastatur als Foto: Gehaeuse, Drehknopf und Anzeigen kommen aus dem Foto, die Tasten werden als
    /// deckende Kappen in ihrer LED-Farbe darueber gezeichnet (so verschwinden die Beschriftungen des Fotos).
        pub fn photo_keyboard(&self, cx: &mut Context<Self>, ph: &Photo, width: f32, mode: KbMode) -> Div {
        let layer_keys = if mode == KbMode::Layer { self.alayers.get(self.asel).map(|l| l.keys.clone()) } else { None };
        let all_ids: Vec<String> = self.layout.keys.iter().filter(|k| k.join != 2 && !k.label.is_empty()).map(|k| k.id.to_string()).collect();
        let s = width / ph.w;
        let white = ph.model == Model::WhiteIsy;
        // Schrift waechst/schrumpft mit der Tastatur (Bezug: Groesse im Beleuchtung-Tab)
        let fs = width / crate::pages::kb_width(ph, 300.);
        let g = if white { 115.2 / 56.3 } else { 1.0 }; // Foto-Pixel pro Ornata-Pixel
        let (pad, side, top, bot, rad) = (1.5 * g, 4.5 * g, 2.5 * g, 7. * g, 6. * g);
        // unbeleuchtete Kappen: Farbe des jeweiligen Geraets
        let (off_skirt, off_hi, off_lo) = if white { (0xc4c4ca, 0xf6f6f8, 0xe4e4e8) } else { (0x111113, 0x2c2c30, 0x1f1f22) };
        let px_ = |v: f32| sp(v * s);
        let mut d = div().relative().w(sp(width)).h(sp(ph.h * s));
        match &ph.img {
            Some(im) => d = d.child(img(im.clone()).absolute().left(px(0.)).top(px(0.)).w(sp(width)).h(sp(ph.h * s))),
            None => d = self.drawn_body(d, ph, s),
        }
        let mut caps = Vec::new();
        for (i, k) in self.layout.keys.iter().enumerate() {
            if k.label.is_empty() && k.join != 2 { continue; }
            let Some((x, y, w, h)) = rect(ph.model, k) else { continue };
            let (x, mut y, w, mut h) = (x - pad, y - pad, w + 2. * pad, h + 2. * pad);
            // unterer Teil einer L-Taste (ISO-Enter): nach oben verlaengern, damit er mit dem oberen Teil verschmilzt
            // Kappe (Rand) reicht bis an den oberen Teil heran, die Oberflaeche ueberlappt dessen unteren Rand -> eine Taste
            let (face_top, face_bot) = if k.join == 2 { let ext = if white { 8. } else { 6. } - 2. * pad; y -= ext; h += ext; (-(bot + 1.), bot) } else { (top, bot) };
            let id = k.id;
            let c = self.key_color(id);
            let on = c != [0, 0, 0];
            let (skirt, mut hi, mut lo) = if on { (mixc(c, [0, 0, 0], 0.55), mixc(c, [255, 255, 255], 0.86), fill(c)) } else { (rgb(off_skirt), rgb(off_hi), rgb(off_lo)) };
            // L-Taste: Verlauf ueber beide Teile, damit an der Naht kein Sprung entsteht
            let mid = Rgba { r: (hi.r + lo.r) / 2., g: (hi.g + lo.g) / 2., b: (hi.b + lo.b) / 2., a: 1. };
            if k.join == 1 { lo = mid } else if k.join == 2 { hi = mid }
            let mut e = div().id(("pk", i)).absolute().left(px_(x)).top(px_(y)).w(px_(w)).h(px_(h)).rounded(px_(rad)).bg(skirt).cursor_pointer()
                .when(k.join == 1, |d| d.rounded_br_none()).when(k.join == 2, |d| d.rounded_t_none()) // Nahtstellen der L-Taste eckig
                .child(div().absolute().left(px_(side)).right(px_(side)).top(px_(face_top)).bottom(px_(face_bot)).rounded(px_(rad - 1.))
                    .when(k.join == 1, |d| d.rounded_br_none()).when(k.join == 2, |d| d.rounded_t_none())
                    .bg(linear_gradient(180., linear_color_stop(hi, 0.), linear_color_stop(lo, 1.)))
                    .when(k.join != 2, |f| f.child(self.legend(k, on, c, white, fs))));
            match mode {
                KbMode::Keys => {
                    let sel = self.ksel.as_deref() == Some(id);
                    let pend = self.kpend.iter().any(|x| x == id);
                    let remapped = self.remaps.iter().any(|(x, _)| x == id);
                    if k.join != 2 && (sel || pend || remapped) { e = e.border_2().border_color(rgb(if sel { ACCENT } else if pend { OK } else { 0xe8a23c })); }
                    if crate::keys::vk_of(id).is_none() { e = e.opacity(0.45); }
                    caps.push(e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.kclick(id); cx.notify(); })));
                    continue;
                }
                KbMode::Layer => {
                    let inside = layer_keys.as_ref().map_or(true, |ks| ks.as_ref().map_or(true, |v| v.iter().any(|x| x == id)));
                    if !inside { e = e.opacity(0.35); } else if k.join != 2 && layer_keys.as_ref().is_some_and(|ks| ks.is_some()) { e = e.border_2().border_color(rgb(ACCENT)); }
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
        d.children(caps)
    }

    /// Nachgebautes Gehaeuse der Ornata V2: Wanne mit Fase, Tastenmulden je Block (aus den Tastenpositionen
    /// abgeleitet, ueberlappende Flaechen verschmelzen zu Bloecken) und die fuenf Status-LEDs.
    fn drawn_body(&self, mut d: Div, ph: &Photo, s: f32) -> Div {
        let p = |v: f32| sp(v * s);
        let r = |x: f32, y: f32, w: f32, h: f32| div().absolute().left(p(x)).top(p(y)).w(p(w)).h(p(h));
        if ph.model == Model::WhiteIsy { return self.drawn_body_isy(d, ph, s); }
        // Kabelnase oben und Gehaeuse
        d = d.child(r(664., 0., 30., 12.).rounded_t(p(4.)).bg(rgb(0x151517)));
        d = d.child(r(4., 6., ph.w - 8., ph.h - 10.).rounded(p(16.)).border_1().border_color(rgb(0x34343a))
            .bg(linear_gradient(180., linear_color_stop(rgb(0x232327), 0.), linear_color_stop(rgb(0x0c0c0e), 1.))));
        // Oberseite: leicht abgesetzte Flaeche mit Lichtkante
        d = d.child(r(16., 18., ph.w - 32., ph.h - 34.).rounded(p(10.)).border_1().border_color(rgb(0x2a2a2f))
            .bg(linear_gradient(180., linear_color_stop(rgb(0x18181b), 0.), linear_color_stop(rgb(0x111113), 1.))));
        d = d.child(r(40., 19., ph.w - 80., 1.).bg(rgb(0x3e3e45)));
        // Tastenmulden: Rand und Boden je Taste, nach aussen erweitert -> Bloecke verschmelzen
        let wells: Vec<_> = self.layout.keys.iter().filter(|k| !(k.label.is_empty() && k.join != 2)).filter_map(|k| rect(ph.model, k)).collect();
        for &(x, y, w, h) in &wells { d = d.child(r(x - 10.5, y - 10., w + 21., h + 21.5).rounded(p(9.)).bg(rgb(0x45454c))); }
        for &(x, y, w, h) in &wells { d = d.child(r(x - 9., y - 9., w + 18., h + 18.).rounded(p(8.)).bg(rgb(0x0a0a0b))); }
        // Status-LEDs zwischen Navigationsblock und Pfeiltasten
        for i in 0..5 { d = d.child(r(928. + 28.3 * i as f32, 250., 6., 6.).rounded_full().bg(rgb(if i == 3 { 0x5a5a60 } else { 0xe8e8ec }))); }
        d
    }

    /// Nachgebautes Gehaeuse der weissen ISY IGK-6500: helle Wanne, Tastenmulden je Block, Drehknopf oben rechts
    /// und die drei Anzeigen (Caps, Win-Sperre, Mac) rechts neben den Pfeiltasten.
    fn drawn_body_isy(&self, mut d: Div, ph: &Photo, s: f32) -> Div {
        let p = |v: f32| sp(v * s);
        let r = |x: f32, y: f32, w: f32, h: f32| div().absolute().left(p(x)).top(p(y)).w(p(w)).h(p(h));
        // Gehaeuse mit Fase und Oberseite
        d = d.child(r(4., 4., ph.w - 8., ph.h - 8.).rounded(p(46.)).border_1().border_color(rgb(0xb9b9c1))
            .bg(linear_gradient(180., linear_color_stop(rgb(0xf7f7f9), 0.), linear_color_stop(rgb(0xd4d4da), 1.))));
        d = d.child(r(22., 22., ph.w - 44., ph.h - 44.).rounded(p(34.)).border_1().border_color(rgb(0xc9c9d0))
            .bg(linear_gradient(180., linear_color_stop(rgb(0xeeeef1), 0.), linear_color_stop(rgb(0xe2e2e7), 1.))));
        d = d.child(r(70., 23., ph.w - 140., 2.).bg(rgb(0xffffff)));
        // Tastenmulden: Rand und Boden je Taste, nach aussen erweitert -> Bloecke verschmelzen
        let wells: Vec<_> = self.layout.keys.iter().filter(|k| !(k.label.is_empty() && k.join != 2)).filter_map(|k| rect(ph.model, k)).collect();
        for &(x, y, w, h) in &wells { d = d.child(r(x - 26., y - 24., w + 52., h + 50.).rounded(p(22.)).bg(rgb(0xc3c3cb))); }
        for &(x, y, w, h) in &wells { d = d.child(r(x - 22., y - 20., w + 44., h + 42.).rounded(p(19.)).bg(rgb(0xdcdce2))); }
        // Drehknopf: Schatten, geriffelter Rand, Kappe mit Metallverlauf, Markierung
        let (cx, cy) = (1872., 107.);
        d = d.child(r(cx - 74., cy - 66., 148., 148.).rounded_full().bg(rgb(0xb4b4bc)));
        d = d.child(r(cx - 70., cy - 70., 140., 140.).rounded_full().border_2().border_color(rgb(0x9c9ca6))
            .bg(linear_gradient(135., linear_color_stop(rgb(0xf2f2f5), 0.), linear_color_stop(rgb(0x9a9aa4), 1.))));
        d = d.child(r(cx - 54., cy - 54., 108., 108.).rounded_full().border_1().border_color(rgb(0xc4c4cc))
            .bg(linear_gradient(315., linear_color_stop(rgb(0xe9e9ee), 0.), linear_color_stop(rgb(0xfdfdfe), 1.))));
        d = d.child(r(cx - 4., cy - 48., 8., 22.).rounded_full().bg(rgb(0x8d8d98)));
        // Anzeigen: Caps (A), Windows-Sperre (Schloss), Mac
        d = d.child(r(1786., 538., 112., 126.).rounded(p(12.)).border_1().border_color(rgb(0xc3c3cb)).bg(rgb(0xe8e8ec)));
        for (i, lbl) in ["A", "", "Mac"].iter().enumerate() {
            let y = 566. + 38. * i as f32;
            d = d.child(r(1816., y - 3., 20., 8.).rounded_full().bg(rgb(if i == 2 { 0x8a8a92 } else { 0x4a4a52 })));
            if i == 1 {
                d = d.child(r(1844., y - 9., 18., 14.).rounded(p(3.)).bg(rgb(0x3a3a42)));
                d = d.child(r(1847., y - 18., 12., 12.).rounded_t(p(6.)).border_2().border_color(rgb(0x3a3a42)));
            } else {
                d = d.child(r(1840., y - 17., 60., 30.).text_size(p(if i == 0 { 26. } else { 20. })).font_weight(FontWeight::BOLD).text_color(rgb(0x3a3a42)).child(*lbl));
            }
        }
        d
    }

    /// Beschriftung einer Taste: was sie gerade ausloest (Umbelegung, Kombination, Makro, aus) oder ihr normales Zeichen.
    /// Bei Umbelegung steht das Original klein in der Ecke.
    fn legend(&self, k: &layout::Key, on: bool, c: Rgb, white: bool, fs: f32) -> Div {
        let bound = self.remaps.iter().find(|(x, _)| x == k.id).map(|(_, a)| match a {
            store::Action::Disable => "–".to_string(),
            store::Action::Remap(t) => self.key_label(t),
            store::Action::Combo(ks) => ks.iter().map(|x| self.key_label(x)).collect::<Vec<_>>().join("+"),
            store::Action::Macro(m) => m.clone(),
        });
        let text = bound.clone().unwrap_or_else(|| k.label.to_string());
        let col_u = if on { if lum(c) > 150 { 0x16161a } else { 0xffffff } } else if white { 0x3a3a42 } else { 0xb4b4bc };
        let col = rgb(col_u);
        // Medientasten: Symbole statt Emoji-Zeichen
        if let (Some(ic), None) = (key_icon(k.id), &bound) {
            return div().absolute().inset_0().flex().items_center().justify_center().child(icon(ic, if white { 16. } else { 13. } * fs, col_u));
        }
        let n = text.chars().count();
        let size = if white { 14. } else { 12. } - if n > 5 { 4. } else if n > 3 { 2.5 } else { 0. };
        let mut d = div().absolute().inset_0().flex().items_center().justify_center().overflow_hidden().text_color(col).text_size(sp(size * fs))
            .when(bound.is_some(), |d| d.font_weight(FontWeight::SEMIBOLD)).child(text);
        if bound.is_some() {
            d = d.child(div().absolute().left(sp(3. * fs)).top(sp(fs)).text_size(sp(if white { 9. } else { 8. } * fs)).opacity(0.65).child(k.label));
        }
        d
    }
}
