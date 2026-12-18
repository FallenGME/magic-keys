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
        Model::WhiteIsy => Some((44. + 84.9 * k.x, 58. + 84.9 * k.y, 84.9 * k.w - 6., 84.9 * k.h - 6.)),
    }
}

impl Studio {
    /// Tastatur als Foto mit gefaerbten Tasten (anklickbar wie die gezeichnete Tastatur).
    pub fn photo_keyboard(&self, cx: &mut Context<Self>, ph: &Photo, width: f32) -> Div {
        let s = width / ph.w;
        let mut d = div().relative().w(sp(width)).h(sp(ph.h * s));
        d = d.child(img(ph.img.clone()).absolute().left(px(0.)).top(px(0.)).w(sp(width)).h(sp(ph.h * s)));
        for (i, k) in self.layout.keys.iter().enumerate() {
            if k.label.is_empty() { continue; }
            let Some((x, y, w, h)) = rect(ph.model, k) else { continue };
            let id = k.id;
            let c = self.key_color(id);
            let on = c != [0, 0, 0];
            let mut e = div().id(("pk", i)).absolute().left(sp(x * s)).top(sp(y * s)).w(sp(w * s)).h(sp(h * s)).rounded(sp(5. * s * 2.)).cursor_pointer();
            if on {
                let mut f: Hsla = fill(c).into(); f.a = if ph.model == Model::WhiteIsy { 0.62 } else { 0.58 };
                let mut b: Hsla = fill(c).into(); b.a = 0.95;
                e = e.bg(f).border_1().border_color(b);
            }
            if self.map.get(id).is_none() { e = e.border_1().border_color(rgb(0x6a4a30)); }
            e = e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.just_bound = false; t.paint(id, false); cx.notify(); }))
                .on_mouse_down(MouseButton::Right, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.paint(id, true); cx.notify(); }))
                .on_mouse_move(cx.listener(move |t, ev: &MouseMoveEvent, _, cx| {
                    match ev.pressed_button { Some(MouseButton::Left) => t.paint(id, false), Some(MouseButton::Right) => t.paint(id, true), _ => return }
                    cx.notify();
                }));
            d = d.child(e);
        }
        d
    }
}
