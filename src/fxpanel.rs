//! Effekte (Static, Atmen, Regenbogen, Welle, Farbwechsel, Reaktiv, Eigene Animation) als Software-Effekte inkl. Parameter.
//! Die Parameter hängen vom Effekt ab; Hardware-Effekte unterstützen die Geräte nicht und werden deshalb nicht angeboten.
use super::*;
use crate::anim::Layer;

#[derive(Clone, Debug)]
pub struct Eff { pub kind: &'static str, pub speed: i32, pub dir: i32, pub intensity: i32 }
impl Default for Eff { fn default() -> Self { Eff { kind: "static", speed: 8, dir: 0, intensity: 100 } } }

const KINDS: [(&str, &str); 7] = [("static", "Static"), ("breathing", "Breathing"), ("rainbow", "Rainbow"), ("wave", "Wave"), ("cycle", "Color Cycle"), ("reactive", "Reactive"), ("custom", "Eigene Animation")];
const DIRS: [&str; 8] = ["→", "↘", "↓", "↙", "←", "↖", "↑", "↗"];

impl Eff {
    fn has(&self, what: &str) -> bool {
        match what {
            "speed" => matches!(self.kind, "breathing" | "rainbow" | "wave" | "cycle"),
            "dir" => matches!(self.kind, "rainbow" | "wave"),
            "color" => matches!(self.kind, "static" | "breathing" | "wave" | "reactive"),
            _ => false,
        }
    }
}

impl Studio {
    fn eff_layer(&self) -> Option<Layer> {
        let e = &self.eff;
        let c = [self.cur[0], self.cur[1], self.cur[2]];
        let mut l = match e.kind {
            "static" => { let mut l = Layer::new("static"); l.cols = vec![[c[0], c[1], c[2], 100]]; l }
            "breathing" => { let mut l = Layer::new("breathing"); l.cols = vec![[c[0], c[1], c[2], 100]]; l }
            "rainbow" => Layer::new("wave").tap(|l| { l.cols = Layer::new("spectrum").cols; }),
            "wave" => Layer::new("wave").tap(|l| { l.cols = vec![[c[0], c[1], c[2], 100], [c[0], c[1], c[2], 0], [c[0], c[1], c[2], 100]]; }),
            "cycle" => Layer::new("spectrum"),
            "reactive" => { let mut l = Layer::new("reactive"); l.cols = vec![[c[0], c[1], c[2], 100], [c[0], c[1], c[2], 0]]; l }
            _ => return None,
        };
        l.speed = e.speed; l.angle = e.dir * 45; l.alpha = e.intensity;
        Some(l)
    }

    pub fn eff_apply(&mut self) {
        if let Some(l) = self.eff_layer() {
            self.alayers = vec![l]; self.asel = 0; self.aname.clear();
            self.editor_apply();
            self.save_active();
        }
    }

    pub fn effects_panel(&self, cx: &mut Context<Self>) -> Div {
        let e = self.eff.clone();
        let mut kinds = div().flex().flex_wrap().gap_1();
        for (i, (k, name)) in KINDS.iter().enumerate() {
            let k: &'static str = k;
            kinds = kinds.child(self.btn(("fk", i), name, e.kind == k).on_click(cx.listener(move |t, _, _, cx| {
                if k == "custom" { t.emodal = false; t.editor_open(); } else { t.eff.kind = k; t.eff_apply(); }
                cx.notify(); })));
        }
        let live = self.kb.is_some() || self.mouse.is_some();
        let badge = if live { ("Läuft auf der Tastatur (Software-Effekt – Magic Keys muss geöffnet bleiben)", OK) } else { ("Nur Vorschau – keine kompatible Hardware verbunden, nichts wird gesendet", WARN) };
        let step = |cx: &mut Context<Self>, id: &'static str, label: &str, val: String, f: fn(&mut Eff, i32), d: i32| {
            div().flex().items_center().gap_2().text_size(sp(12.)).text_color(rgb(MUTED)).child(div().w(sp(90.)).child(label.to_string()))
                .child(self.btn((id, 0usize), "−", false).on_click(cx.listener(move |t, _, _, cx| { f(&mut t.eff, -d); t.eff_apply(); cx.notify(); })))
                .child(div().w(sp(56.)).text_center().text_color(rgb(TEXT)).child(val))
                .child(self.btn((id, 1usize), "+", false).on_click(cx.listener(move |t, _, _, cx| { f(&mut t.eff, d); t.eff_apply(); cx.notify(); })))
        };
        let mut p = div().flex().flex_col().gap_2();
        if e.has("speed") { p = p.child(step(cx, "esp", "Geschwindigkeit", format!("{}", e.speed), |e, d| e.speed = (e.speed + d).clamp(1, 30), 1)); }
        p = p.child(step(cx, "ein", "Intensität", format!("{} %", e.intensity), |e, d| e.intensity = (e.intensity + d).clamp(10, 100), 10));
        if e.has("dir") {
            let mut row = div().flex().items_center().gap_1().child(div().w(sp(90.)).text_size(sp(12.)).text_color(rgb(MUTED)).child("Richtung"));
            for (i, a) in DIRS.iter().enumerate() {
                row = row.child(self.btn(("edir", i), a, e.dir == i as i32).on_click(cx.listener(move |t, _, _, cx| { t.eff.dir = i as i32; t.eff_apply(); cx.notify(); })));
            }
            p = p.child(row);
        }
        if e.has("color") {
            p = p.child(div().flex().items_center().gap_2().child(div().w(sp(90.)).text_size(sp(12.)).text_color(rgb(MUTED)).child("Farbe"))
                .child(div().id("ecol").size(sp(30.)).rounded_md().bg(fill(self.cur)).border_1().border_color(rgb(LINE)).cursor_pointer()
                    .on_click(cx.listener(|t, _, _, cx| { t.cmodal = true; t.hsv = pickers::rgb_to_hsv(t.cur); cx.notify(); })))
                .child(self.btn("eapply", "Farbe neu anwenden", false).on_click(cx.listener(|t, _, _, cx| { t.eff_apply(); cx.notify(); })))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("(Farbe über den Farbwähler oder die Palette im Hauptfenster)")));
        }
        let panel = div().w(sp(720.)).p_5().rounded_xl().bg(rgb(PANEL)).border_1().border_color(rgb(LINE)).flex().flex_col().gap_3().occlude()
            .child(div().flex().justify_between().items_center()
                .child(div().text_size(sp(19.)).font_weight(FontWeight::BOLD).child("Effekte"))
                .child(self.btn("ecl", "✕", false).on_click(cx.listener(|t, _, _, cx| { t.emodal = false; cx.notify(); }))))
            .child(div().flex().items_center().gap_2().child(div().size(sp(8.)).rounded_full().bg(rgb(badge.1))).child(div().text_size(sp(12.)).text_color(rgb(badge.1)).child(badge.0)))
            .child(kinds)
            .child(p)
            .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child("Gezeigt werden nur Parameter, die der gewählte Effekt wirklich hat. Die Helligkeit stellst du im Hauptfenster ein (global)."))
            .child(div().flex().justify_end().gap_2()
                .child(self.btn("eoff", "Effekt beenden", false).on_click(cx.listener(|t, _, _, cx| { t.stop_script(); t.save_active(); cx.notify(); })))
                .child(self.btn("edone", "Schließen", true).on_click(cx.listener(|t, _, _, cx| { t.emodal = false; cx.notify(); }))));
        div().absolute().size_full().bg(rgba(0x000000b8)).flex().items_center().justify_center().occlude().child(panel)
    }
}

trait Tap: Sized { fn tap(self, f: impl FnOnce(&mut Self)) -> Self; }
impl Tap for Layer { fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self { f(&mut self); self } }
