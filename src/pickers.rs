//! Wiederverwendbare Bausteine: Textfeld (Tastatureingabe) und Farbwaehler mit HEX-Eingabe.
use super::*;

pub fn rgb_to_hsv(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255.);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0. { 0. } else if mx == r { ((g - b) / d).rem_euclid(6.) } else if mx == g { (b - r) / d + 2. } else { (r - g) / d + 4. } / 6.;
    (h, if mx == 0. { 0. } else { d / mx }, mx)
}
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgb {
    let (c, h6) = (v * s, h.rem_euclid(1.) * 6.);
    let x = c * (1. - (h6 % 2. - 1.).abs());
    let (r, g, b) = match h6 as u32 { 0 => (c, x, 0.), 1 => (x, c, 0.), 2 => (0., c, x), 3 => (0., x, c), 4 => (x, 0., c), _ => (c, 0., x) };
    let m = v - c;
    [((r + m) * 255.).round() as u8, ((g + m) * 255.).round() as u8, ((b + m) * 255.).round() as u8]
}
pub fn hex_str(c: Rgb) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }

impl Studio {
    /// Textfeld: Klick aktiviert es, danach schreibt die Tastatur hinein (Enter/Esc beendet).
    pub fn field(&self, cx: &mut Context<Self>, id: &'static str, value: &str, placeholder: &str, w: f32) -> Stateful<Div> {
        let active = self.fid == Some(id);
        let shown = if active { format!("{}▏", self.ftext) } else if value.is_empty() { placeholder.to_string() } else { value.to_string() };
        let v = value.to_string();
        div().id(id).w(sp(w)).px_2().py_1().rounded_md().border_1().border_color(rgb(if active { ACCENT } else { LINE })).bg(rgb(BG))
            .text_size(sp(13.)).text_color(rgb(if value.is_empty() && !active { MUTED } else { TEXT })).cursor_pointer().overflow_hidden().child(shown)
            .on_click(cx.listener(move |t, _, window, cx| { t.fid = Some(id); t.ftext = v.clone(); window.focus(&t.focus, cx); cx.notify(); }))
    }

    /// Tastendruck fuer das aktive Textfeld. true = verbraucht.
    pub fn field_key(&mut self, ev: &KeyDownEvent) -> bool {
        let Some(id) = self.fid else { return false };
        let ks = &ev.keystroke;
        match ks.key.as_str() {
            "escape" => { self.fid = None; }
            "enter" => { self.fid = None; self.field_commit(id); }
            "backspace" => { self.ftext.pop(); self.field_changed(id); }
            _ => {
                if ks.modifiers.control || ks.modifiers.alt { return true; }
                if let Some(c) = ks.key_char.as_deref().or(if ks.key.chars().count() == 1 { Some(ks.key.as_str()) } else { None }) {
                    if c.chars().all(|ch| !ch.is_control()) && self.ftext.chars().count() < 40 { self.ftext.push_str(c); self.field_changed(id); }
                }
            }
        }
        true
    }

    fn field_changed(&mut self, id: &'static str) {
        match id {
            "hex" => {
                let h: String = self.ftext.trim_start_matches('#').to_string();
                if h.len() == 6 { if let Ok(v) = u32::from_str_radix(&h, 16) { self.cur = hex(v); self.hsv = pickers::rgb_to_hsv(self.cur); self.pick_changed(); } }
            }
            "pname" => self.pname = self.ftext.clone(),
            "aname" => { let t = self.ftext.clone(); self.set_aname(&t); }
            "aexe" => self.aexe = self.ftext.clone(),
            "mname" => { if let Some(i) = self.msel { self.rename_macro(i, &self.ftext.clone()); } }
            _ => {}
        }
    }
    fn field_commit(&mut self, id: &'static str) { if id == "mname" { self.rebuild_input(); self.save_active(); } else if id == "rname" { self.rename_commit(); } }

    pub fn color_panel(&self, cx: &mut Context<Self>) -> Div {
        let (h, _, _) = self.hsv;
        let mut bar = div().flex();
        for i in 0..48usize {
            let hh = i as f32 / 48.;
            bar = bar.child(div().id(("hue", i)).w(sp(10.)).h(sp(22.)).bg(fill(pickers::hsv_to_rgb(hh, 1., 1.))).cursor_pointer()
                .border_b_2().border_color(rgb(if (h * 48.) as usize == i { 0xffffff } else { PANEL }))
                .on_click(cx.listener(move |t, _, _, cx| { t.hsv.0 = hh; t.cur = pickers::hsv_to_rgb(t.hsv.0, t.hsv.1, t.hsv.2); t.pick_changed(); cx.notify(); })));
        }
        let mut grid = div().flex().flex_col();
        for r in 0..12usize {
            let v = 1. - r as f32 / 11.;
            let mut row = div().flex();
            for c in 0..24usize {
                let sat = c as f32 / 23.;
                row = row.child(div().id(("sv", r * 24 + c)).size(sp(20.)).bg(fill(pickers::hsv_to_rgb(h, sat, v))).cursor_pointer()
                    .on_click(cx.listener(move |t, _, _, cx| { t.hsv.1 = sat; t.hsv.2 = v; t.cur = pickers::hsv_to_rgb(t.hsv.0, sat, v); t.pick_changed(); cx.notify(); })));
            }
            grid = grid.child(row);
        }
        let panel = div().p_5().rounded_xl().bg(rgb(PANEL)).border_1().border_color(rgb(LINE)).flex().flex_col().gap_3().occlude()
            .child(div().flex().justify_between().items_center()
                .child(div().text_size(sp(19.)).font_weight(FontWeight::BOLD).child("Farbwähler"))
                .child(self.btn("pcl", "✕", false).on_click(cx.listener(|t, _, _, cx| { t.cmodal = false; t.acol = false; t.eff.live = false; t.fid = None; cx.notify(); }))))
            .child(bar).child(grid)
            .child(div().flex().items_center().gap_3()
                .child(div().size(sp(40.)).rounded_md().bg(fill(self.cur)).border_1().border_color(rgb(LINE)))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("HEX"))
                .child(self.field(cx, "hex", &format!("#{}", pickers::hex_str(self.cur)), "#RRGGBB", 110.))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(format!("R {}  G {}  B {}", self.cur[0], self.cur[1], self.cur[2])))
                .child(div().flex_1())
                .child(self.btn("pok", "Fertig", true).on_click(cx.listener(|t, _, _, cx| { t.cmodal = false; t.acol = false; t.eff.live = false; t.fid = None; cx.notify(); }))));
        div().absolute().size_full().bg(rgba(0x000000b8)).flex().items_center().justify_center().occlude().child(panel)
    }
}
