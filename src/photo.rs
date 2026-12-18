//! Geraetefotos als Hintergrund der Tastatur-Ansicht. Die Tasten werden als farbige Flaechen ueber das Foto gelegt
//! (wie in Herstellersoftware), ohne Beschriftung. Fotos sind entsaettigt, damit nur die Magic-Keys-Farben leuchten.
//! Die Tastenpositionen im Foto sind von Hand eingemessen (Pixel im eingebetteten Bild).
use super::*;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, PartialEq)]
pub enum Model { Ornata, WhiteIsy }

pub struct Photo { pub model: Model, pub w: f32, pub h: f32, pub img: Arc<Image> }

fn load(cell: &'static OnceLock<Arc<Image>>, bytes: &'static [u8]) -> Arc<Image> {
    cell.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))).clone()
}
static ORNATA: OnceLock<Arc<Image>> = OnceLock::new();
static WHITE: OnceLock<Arc<Image>> = OnceLock::new();

/// Foto fuer das verbundene Geraet, falls eines eingemessen ist.
pub fn for_device(name: &str, proto: Proto) -> Option<Photo> {
    match proto {
        Proto::Razer if name.contains("Ornata") => Some(Photo { model: Model::Ornata, w: 1358., h: 456., img: load(&ORNATA, include_bytes!("../assets/photos/ornata.png")) }),
        Proto::Sino => Some(Photo { model: Model::WhiteIsy, w: 1449., h: 634., img: load(&WHITE, include_bytes!("../assets/photos/white.png")) }),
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
            // AltGr und Fn sind auf der echten Tastatur 1,25 breit (das LED-Raster fuehrt sie als 1,0)
            let (x, w) = match k.id { "ralt" => (10., 1.25), "fn" => (11.25, 1.25), _ => (k.x, k.w) };
            Some((44. + 84.9 * x, 58. + 84.9 * k.y, 84.9 * w - 6., 84.9 * k.h - 6.))
        }
    }
}

impl Studio {
    /// Tastatur als Foto: Gehaeuse, Drehknopf und Anzeigen kommen aus dem Foto, die Tasten werden als
    /// deckende Kappen in ihrer LED-Farbe darueber gezeichnet (so verschwinden die Beschriftungen des Fotos).
    pub fn photo_keyboard(&self, cx: &mut Context<Self>, ph: &Photo, width: f32) -> Div {
        let s = width / ph.w;
        let white = ph.model == Model::WhiteIsy;
        let g = if white { 84.9 / 56.3 } else { 1.0 }; // Foto-Pixel pro Ornata-Pixel
        let (pad, side, top, bot, rad) = (1.5 * g, 4.5 * g, 2.5 * g, 7. * g, 6. * g);
        // unbeleuchtete Kappen: Farbe des jeweiligen Geraets
        let (off_skirt, off_hi, off_lo) = if white { (0xc4c4ca, 0xf6f6f8, 0xe4e4e8) } else { (0x111113, 0x2c2c30, 0x1f1f22) };
        let px_ = |v: f32| sp(v * s);
        let mut d = div().relative().w(sp(width)).h(sp(ph.h * s));
        d = d.child(img(ph.img.clone()).absolute().left(px(0.)).top(px(0.)).w(sp(width)).h(sp(ph.h * s)));
        let mut glows = Vec::new();
        let mut caps = Vec::new();
        for (i, k) in self.layout.keys.iter().enumerate() {
            if k.label.is_empty() && k.join != 2 { continue; }
            let Some((x, y, w, h)) = rect(ph.model, k) else { continue };
            let (x, mut y, w, mut h) = (x - pad, y - pad, w + 2. * pad, h + 2. * pad);
            // unterer Teil einer L-Taste (ISO-Enter): nach oben verlaengern, damit er mit dem oberen Teil verschmilzt
            let (face_top, face_bot) = if k.join == 2 { let ext = 6. + bot; y -= ext; h += ext; (0., bot) } else { (top, bot) };
            let id = k.id;
            let c = self.key_color(id);
            let on = c != [0, 0, 0];
            if on && k.join != 2 {
                let mut gl: Hsla = fill(c).into(); gl.a = 0.30;
                glows.push(div().absolute().left(px_(x - 3. * g)).top(px_(y - 3. * g)).w(px_(w + 6. * g)).h(px_(h + 6. * g)).rounded(px_(rad + 3.)).bg(gl));
            }
            let (skirt, hi, lo) = if on { (mixc(c, [0, 0, 0], 0.55), mixc(c, [255, 255, 255], 0.86), fill(c)) } else { (rgb(off_skirt), rgb(off_hi), rgb(off_lo)) };
            let mut e = div().id(("pk", i)).absolute().left(px_(x)).top(px_(y)).w(px_(w)).h(px_(h)).rounded(px_(rad)).bg(skirt).cursor_pointer()
                .child(div().absolute().left(px_(side)).right(px_(side)).top(px_(face_top)).bottom(px_(face_bot)).rounded(px_(rad - 1.))
                    .bg(linear_gradient(180., linear_color_stop(hi, 0.), linear_color_stop(lo, 1.))));
            if self.map.get(id).is_none() && k.join != 2 { e = e.border_1().border_color(rgb(0x8a5a30)); }
            e = e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.just_bound = false; t.paint(id, false); cx.notify(); }))
                .on_mouse_down(MouseButton::Right, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.paint(id, true); cx.notify(); }))
                .on_mouse_move(cx.listener(move |t, ev: &MouseMoveEvent, _, cx| {
                    match ev.pressed_button { Some(MouseButton::Left) => t.paint(id, false), Some(MouseButton::Right) => t.paint(id, true), _ => return }
                    cx.notify();
                }));
            caps.push(e);
        }
        d.children(glows).children(caps)
    }
}
