//! Tasten-Editor: Tasten umbelegen/deaktivieren, Tastenkombinationen und Makros. Wirkt per globalem Eingabe-Hook (siehe input.rs).
use super::*;
use store::{Action, Macro, Step};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum KMode { None, RemapTarget, ComboPick, MacroKey }

const UK: f32 = 26.0;

fn action_text(a: &Action) -> String {
    match a {
        Action::Disable => "deaktiviert".into(),
        Action::Remap(k) => format!("→ {k}"),
        Action::Combo(k) => format!("Kombination {}", k.join("+")),
        Action::Macro(m) => format!("Makro „{m}“"),
    }
}

impl Studio {
    pub fn rename_macro(&mut self, i: usize, name: &str) {
        if i >= self.macros.len() { return; }
        let old = std::mem::replace(&mut self.macros[i].name, name.to_string());
        for (_, a) in self.remaps.iter_mut() { if let Action::Macro(m) = a { if *m == old { *m = name.to_string(); } } }
    }

    fn set_remap(&mut self, id: &str, a: Option<Action>) {
        self.remaps.retain(|(k, _)| k != id);
        if let Some(a) = a { self.remaps.push((id.to_string(), a)); }
        self.rebuild_input();
        self.save_active();
    }

    pub(crate) fn kclick(&mut self, id: &str) {
        match self.kmode {
            KMode::None => { self.ksel = Some(id.to_string()); }
            KMode::RemapTarget => {
                if let Some(k) = self.ksel.clone() {
                    if keys::vk_of(id).is_none() { self.status = "Diese Zieltaste kann Windows nicht senden (z. B. Fn)".into(); }
                    else if id == k { self.status = "Ziel = Quelle – nichts geändert".into(); }
                    else { self.set_remap(&k, Some(Action::Remap(id.to_string()))); self.status = format!("{k} → {id}"); }
                }
                self.kmode = KMode::None;
            }
            KMode::ComboPick | KMode::MacroKey => {
                if keys::vk_of(id).is_none() { self.status = "Diese Taste kann Windows nicht senden (z. B. Fn)".into(); }
                else if !self.kpend.iter().any(|k| k == id) { self.kpend.push(id.to_string()); }
            }
        }
    }

    fn key_diagram(&self, cx: &mut Context<Self>) -> Div {
        let lay = &self.layout;
        let mut d = div().relative().w(sp(lay.w * UK)).h(sp(lay.h * UK));
        for (i, k) in lay.keys.iter().enumerate() {
            if k.join == 2 { continue; }
            let id = k.id;
            let remap = self.remaps.iter().find(|(x, _)| x == id).map(|(_, a)| a);
            let sel = self.ksel.as_deref() == Some(id);
            let pend = self.kpend.iter().any(|x| x == id);
            let supported = keys::vk_of(id).is_some();
            d = d.child(div().id(("kk", i)).absolute().left(sp(k.x * UK)).top(sp(k.y * UK)).w(sp(k.w * UK - 3.)).h(sp(k.h * UK - 3.)).rounded(sp(4.)).border_1()
                .border_color(rgb(if sel { ACCENT } else if pend { OK } else if remap.is_some() { WARN } else { LINE })).when(sel || pend, |d| d.border_2())
                .bg(rgb(if remap.is_some() { 0x2a2018 } else { PANEL2 })).opacity(if supported { 1.0 } else { 0.5 })
                .flex().flex_col().items_center().justify_center().text_size(sp(match k.label.chars().count() { 0..=3 => 10.5, 4 => 8.5, _ => 7.5 })).text_color(rgb(if remap.is_some() { WARN } else { TEXT })).cursor_pointer()
                .child(key_face(k, 11., rgb(if remap.is_some() { WARN } else { TEXT })))
                .when_some(remap, |d, a| d.child(div().text_size(sp(7.5)).child(match a { Action::Disable => "aus".to_string(), Action::Remap(t) => format!("→{t}"), Action::Combo(_) => "Kombi".into(), Action::Macro(_) => "Makro".into() })))
                .on_click(cx.listener(move |t, _, _, cx| { t.kclick(id); cx.notify(); })));
        }
        d
    }

    pub fn keys_panel(&self, cx: &mut Context<Self>) -> Div {
        let sel = self.ksel.clone();
        let sel_label = sel.as_deref().map(|id| self.layout.keys.iter().find(|k| k.id == id).map_or(id.to_string(), |k| k.label.to_string())).unwrap_or_else(|| "–".into());
        let cur_action = sel.as_deref().and_then(|id| self.remaps.iter().find(|(x, _)| x == id)).map(|(_, a)| action_text(a)).unwrap_or_else(|| "normal".into());
        let pend = self.kpend.join(" + ");
        let model = self.device_photo();
        let mut right = div().flex().flex_col().gap_2().when(model.is_none(), |d| d.w(sp(560.))).when(model.is_some(), |d| d.w_full());
        // --- gewaehlte Taste
        right = right.child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(format!("Taste {sel_label}: {cur_action}")));
        let s1 = sel.clone(); let s2 = sel.clone();
        right = right.child(div().flex().flex_wrap().gap_1()
            .child(self.btn("kreset", "Zurücksetzen", false).on_click(cx.listener(move |t, _, _, cx| { if let Some(k) = s1.clone() { t.set_remap(&k, None); } cx.notify(); })))
            .child(self.btn("koff", "Deaktivieren", false).on_click(cx.listener(move |t, _, _, cx| { if let Some(k) = s2.clone() { t.set_remap(&k, Some(Action::Disable)); } cx.notify(); })))
            .child(self.btn("kto", if self.kmode == KMode::RemapTarget { "Zieltaste anklicken …" } else { "Auf andere Taste legen" }, self.kmode == KMode::RemapTarget)
                .on_click(cx.listener(|t, _, _, cx| { if t.ksel.is_some() { t.kmode = if t.kmode == KMode::RemapTarget { KMode::None } else { KMode::RemapTarget }; t.kpend.clear(); } cx.notify(); })))
            .child(self.btn("kcombo", if self.kmode == KMode::ComboPick { "Kombination: Tasten anklicken …" } else { "Tastenkombination …" }, self.kmode == KMode::ComboPick)
                .on_click(cx.listener(|t, _, _, cx| { if t.ksel.is_some() { t.kmode = if t.kmode == KMode::ComboPick { KMode::None } else { KMode::ComboPick }; t.kpend.clear(); } cx.notify(); }))));
        if self.kmode == KMode::ComboPick {
            right = right.child(div().flex().items_center().gap_2().text_size(sp(12.))
                .child(div().text_color(rgb(MUTED)).child(format!("Kombination: {}", if pend.is_empty() { "(noch leer)".to_string() } else { pend.clone() })))
                .child(self.btn("kcdone", "Fertig", true).on_click(cx.listener(|t, _, _, cx| {
                    if let (Some(k), true) = (t.ksel.clone(), !t.kpend.is_empty()) { let c = std::mem::take(&mut t.kpend); t.set_remap(&k, Some(Action::Combo(c))); }
                    t.kmode = KMode::None; cx.notify(); })))
                .child(self.btn("kccancel", "Abbrechen", false).on_click(cx.listener(|t, _, _, cx| { t.kmode = KMode::None; t.kpend.clear(); cx.notify(); }))));
        }
        // Makro der Taste zuweisen
        if !self.macros.is_empty() {
            let mut chips = div().flex().flex_wrap().gap_1().items_center().child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Makro auf diese Taste:"));
            for (i, m) in self.macros.iter().enumerate() {
                let (n, s) = (m.name.clone(), sel.clone());
                chips = chips.child(self.btn(("kas", i), &m.name, false).on_click(cx.listener(move |t, _, _, cx| { if let Some(k) = s.clone() { t.set_remap(&k, Some(Action::Macro(n.clone()))); } cx.notify(); })));
            }
            right = right.child(chips);
        }
        right = right.child(div().h(sp(1.)).bg(rgb(LINE)).my_1());
        // --- Makros
        let mut mrow = div().flex().flex_wrap().gap_1().items_center().child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).mr_2().child("Makros"));
        for (i, m) in self.macros.iter().enumerate() {
            mrow = mrow.child(self.btn(("msel", i), &m.name, self.msel == Some(i)).on_click(cx.listener(move |t, _, _, cx| { t.msel = Some(i); t.fid = None; t.kmode = KMode::None; t.kpend.clear(); cx.notify(); })));
        }
        mrow = mrow.child(self.btn("mnew", "+ Neues Makro", false).on_click(cx.listener(|t, _, _, cx| {
            let n = (1..).map(|i| format!("Makro {i}")).find(|n| !t.macros.iter().any(|m| &m.name == n)).unwrap();
            t.macros.push(Macro { name: n, steps: vec![] }); t.msel = Some(t.macros.len() - 1); t.save_active(); cx.notify(); })));
        right = right.child(mrow);
        if let Some(mi) = self.msel.filter(|&i| i < self.macros.len()) {
            let m = &self.macros[mi];
            let mut steps = div().flex().flex_col().gap_1();
            for (si, s) in m.steps.iter().enumerate() {
                let txt = match s { Step::Keys(k) => format!("Taste(n): {}", k.join(" + ")), Step::Delay(d) => format!("Pause {d} ms") };
                steps = steps.child(div().flex().items_center().justify_between().px_2().py_1().rounded_md().bg(rgb(PANEL2)).border_1().border_color(rgb(LINE)).text_size(sp(12.))
                    .child(div().child(format!("{}. {txt}", si + 1)))
                    .child(div().flex().gap_1()
                        .child(self.btn(("sup", si), "▲", false).on_click(cx.listener(move |t, _, _, cx| { if si > 0 { t.macros[mi].steps.swap(si, si - 1); t.rebuild_input(); t.save_active(); } cx.notify(); })))
                        .child(self.btn(("sdn", si), "▼", false).on_click(cx.listener(move |t, _, _, cx| { if si + 1 < t.macros[mi].steps.len() { t.macros[mi].steps.swap(si, si + 1); t.rebuild_input(); t.save_active(); } cx.notify(); })))
                        .child(self.btn(("sdel", si), "✕", false).on_click(cx.listener(move |t, _, _, cx| { t.macros[mi].steps.remove(si); t.rebuild_input(); t.save_active(); cx.notify(); })))));
            }
            if m.steps.is_empty() { steps = steps.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Noch keine Schritte. Unten Tasten aufnehmen oder eine Pause hinzufügen.")); }
            right = right.child(div().flex().items_center().gap_2()
                    .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Name"))
                    .child(self.field(cx, "mname", &m.name.clone(), "Makro-Name", 220.))
                    .child(self.btn("mtest", "Testen (startet in 3 s)", false).on_click(cx.listener(move |t, _, _, cx| {
                        let steps = t.macro_steps(&t.macros[mi]);
                        t.status = "Makro startet in 3 Sekunden – klicke jetzt in das Zielfenster".into();
                        std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(3)); input::run(steps); });
                        cx.notify(); })))
                    .child(self.btn("mdel", "Makro löschen", false).on_click(cx.listener(move |t, _, _, cx| {
                        let name = t.macros.remove(mi).name;
                        t.remaps.retain(|(_, a)| !matches!(a, Action::Macro(n) if *n == name));
                        t.msel = None; t.rebuild_input(); t.save_active(); cx.notify(); }))))
                .child(steps)
                .child(div().flex().items_center().gap_2().flex_wrap()
                    .child(self.btn("maddk", if self.kmode == KMode::MacroKey { "Tasten anklicken …" } else { "Taste/Kombination aufnehmen" }, self.kmode == KMode::MacroKey)
                        .on_click(cx.listener(|t, _, _, cx| { t.kmode = if t.kmode == KMode::MacroKey { KMode::None } else { KMode::MacroKey }; t.kpend.clear(); cx.notify(); })))
                    .when(self.kmode == KMode::MacroKey, |d| d.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(if pend.is_empty() { "(noch leer)".to_string() } else { pend.clone() }))
                        .child(self.btn("maddok", "Schritt übernehmen", true).on_click(cx.listener(move |t, _, _, cx| {
                            if !t.kpend.is_empty() { let c = std::mem::take(&mut t.kpend); t.macros[mi].steps.push(Step::Keys(c)); t.rebuild_input(); t.save_active(); }
                            t.kmode = KMode::None; cx.notify(); }))))
                    .child(self.btn("mdm", "−", false).on_click(cx.listener(|t, _, _, cx| { t.mdelay = t.mdelay.saturating_sub(50).max(10); cx.notify(); })))
                    .child(div().w(sp(60.)).text_center().text_size(sp(12.)).child(format!("{} ms", self.mdelay)))
                    .child(self.btn("mdp", "+", false).on_click(cx.listener(|t, _, _, cx| { t.mdelay = (t.mdelay + 50).min(5000); cx.notify(); })))
                    .child(self.btn("maddd", "Pause hinzufügen", false).on_click(cx.listener(move |t, _, _, cx| {
                        let d = t.mdelay; t.macros[mi].steps.push(Step::Delay(d)); t.rebuild_input(); t.save_active(); cx.notify(); }))));
        }
        let panel = div().w(sp(1260.)).max_h(sp(740.)).p_5().rounded_xl().bg(rgb(PANEL)).border_1().border_color(rgb(LINE)).flex().flex_col().gap_3().occlude()
            .child(div().flex().justify_between().items_center()
                .child(div().text_size(sp(19.)).font_weight(FontWeight::BOLD).child("Tasten & Makros"))
                .child(div().flex().items_center().gap_2()
                    .child(self.btn("kpause", if self.paused { "Umbelegung pausiert" } else { "Umbelegung pausieren" }, self.paused)
                        .on_click(cx.listener(|t, _, _, cx| { t.paused = !t.paused; input::set_paused(t.paused); cx.notify(); })))
                    .child(self.btn("kcl", "✕", false).on_click(cx.listener(|t, _, _, cx| { t.kmodal = false; t.kmode = KMode::None; t.fid = None; cx.notify(); })))))
            .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Taste im Diagramm wählen, dann Aktion festlegen. Umbelegungen und Makros gelten global, solange Magic Keys läuft, und werden im aktiven Profil gespeichert. Spiele mit Anti-Cheat können eingespeiste Tasten blockieren – das wird nicht umgangen."))
            .child(match &model {
                // Geraetemodell oben ueber die volle Breite, Bedienung darunter
                Some(ph) => div().flex().flex_col().gap_4()
                    .child(div().flex().justify_center().p_3().rounded_lg().bg(rgb(BG)).border_1().border_color(rgb(LINE)).child(self.photo_keyboard(cx, ph, crate::pages::kb_width(ph, 250.), photo::KbMode::Keys)))
                    .child(right),
                None => div().flex().gap_5().items_start()
                    .child(div().p_2().rounded_lg().bg(rgb(BG)).border_1().border_color(rgb(LINE)).child(self.key_diagram(cx)))
                    .child(right),
            })
            .child(div().flex().justify_end().child(self.btn("kdone", "Schließen", true).on_click(cx.listener(|t, _, _, cx| { t.kmodal = false; t.kmode = KMode::None; t.fid = None; cx.notify(); }))));
        self.host(panel)
    }
}
