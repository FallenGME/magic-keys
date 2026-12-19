//! Profile (= Themes) und programmabhaengiger Profilwechsel.
//! Das aktive Profil speichert Farben, Helligkeit, Effekt, Umbelegungen und Makros automatisch.
use super::*;
use store::{Action, Profile, Step};

fn proto_id(p: Proto) -> &'static str { match p { Proto::Razer => "razer", Proto::Logitech | Proto::LogiTkl => "logi", _ => "isy" } }

impl Studio {
    fn prof_dir() -> PathBuf { PathBuf::from(data_path("profile")) }

    pub fn init_profiles(&mut self) {
        let dir = Self::prof_dir();
        self.profs = store::load_all(&dir);
        if self.profs.is_empty() {
            // Migration: altes Profil (nur Farben) uebernehmen
            let mut p = Profile { name: "Standard".into(), proto: proto_id(self.proto).into(), bright: 100, ..Default::default() };
            let old: Option<Vec<String>> = std::fs::read_to_string(self.file("profil")).ok().and_then(|s| serde_json::from_str(&s).ok());
            if let Some(o) = old { p.colors = o; }
            let _ = store::save(&dir, &p);
            self.profs = vec![p];
        }
        if !self.profs.iter().any(|p| p.name == self.set.active) { self.set.active = self.profs[0].name.clone(); }
        if !self.profs.iter().any(|p| p.name == self.set.default) { self.set.default = self.set.active.clone(); }
        let a = self.profs.iter().find(|p| p.name == self.set.active).cloned().unwrap();
        self.apply_profile(&a);
    }

    pub fn save_settings(&self) { self.set.save(&data_path("einstellungen.json")); }

    pub fn capture(&self, name: &str) -> Profile {
        let effect = self.script.as_ref().and_then(|s| std::fs::read_to_string(&s.path).ok());
        Profile { name: name.to_string(), fav: self.profs.iter().find(|p| p.name == name).is_some_and(|p| p.fav), proto: proto_id(self.proto).into(),
            colors: self.colors.iter().map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).collect(), bright: self.bright, effect,
            remaps: self.remaps.clone(), macros: self.macros.clone() }
    }

    pub fn reload_profiles(&mut self) { self.profs = store::load_all(&Self::prof_dir()); }

    /// Aktives Profil sichern (wird nach Aenderungen und vor jedem Wechsel aufgerufen).
    pub fn save_active(&mut self) {
        let p = self.capture(&self.set.active.clone());
        if let Err(e) = store::save(&Self::prof_dir(), &p) { self.status = format!("Profil nicht gespeichert: {e}"); }
        self.reload_profiles();
    }

    pub fn apply_profile(&mut self, p: &Profile) {
        self.set.active = p.name.clone();
        self.bright = if p.bright == 0 { 100 } else { p.bright }; // 0 % gespeichert = alles dunkel und wirkt kaputt; ausschalten geht ueber „Alle aus“
        self.rainbow = None;
        let compatible = p.proto.is_empty() || p.proto == proto_id(self.proto);
        if compatible {
            self.colors = vec![[0; 3]; NLED];
            for (i, h) in p.colors.iter().enumerate().take(NLED) { if let Ok(v) = u32::from_str_radix(h.trim_start_matches('#'), 16) { self.colors[i] = hex(v); } }
        } else {
            self.status = format!("Profil „{}“ ist für ein anderes Gerät gespeichert – Farben nicht übernommen, Rest schon", p.name);
        }
        self.remaps = p.remaps.clone();
        self.macros = p.macros.clone();
        self.msel = None;
        self.rebuild_input();
        match &p.effect {
            Some(src) => { let f = PathBuf::from(data_path("effekt_aktiv.lua")); if std::fs::write(&f, src).is_ok() { self.start_script(&f); } }
            None => self.stop_script(),
        }
        self.push();
        self.save_settings();
    }

    pub fn switch_profile(&mut self, name: &str) {
        if name == self.set.active { return; }
        let Some(p) = self.profs.iter().find(|p| p.name == name).cloned() else { return };
        self.save_active();
        self.apply_profile(&p);
        self.status = format!("Profil „{name}“ aktiv");
    }

    /// Tabelle fuer den globalen Eingabe-Hook aus Umbelegungen/Makros aufbauen.
    pub fn rebuild_input(&mut self) {
        let mut t: Vec<(u32, input::Act)> = vec![];
        for (id, a) in &self.remaps {
            let Some(vk) = keys::vk_of(id) else { continue };
            let act = match a {
                Action::Disable => input::Act::Swallow,
                Action::Remap(to) => match keys::vk_of(to) { Some(v) => input::Act::Remap(v), None => continue },
                Action::Combo(k) => input::Act::Run(vec![input::MStep::Keys(k.iter().filter_map(|x| keys::vk_of(x)).collect())]),
                Action::Macro(m) => match self.macros.iter().find(|x| &x.name == m) { Some(m) => input::Act::Run(self.macro_steps(m)), None => continue },
            };
            t.push((vk, act));
        }
        input::set_table(t);
        input::set_paused(self.paused);
    }

    pub fn macro_steps(&self, m: &store::Macro) -> Vec<input::MStep> {
        m.steps.iter().map(|s| match s {
            Step::Keys(k) => input::MStep::Keys(k.iter().filter_map(|x| keys::vk_of(x)).collect()),
            Step::Delay(d) => input::MStep::Delay(*d),
        }).collect()
    }

    // ---------- Programm-Regeln ----------
    pub fn on_foreground(&mut self, exe: String) {
        self.fg_exe = exe.clone();
        if !self.set.auto_switch || exe == "rgb-studio.exe" { return; }
        let target = self.set.rules.iter().find(|r| r.exe == exe).map(|r| r.profile.clone()).unwrap_or_else(|| self.set.default.clone());
        self.switch_profile(&target);
    }

    fn cycle(&self, cur: &str, d: i32) -> String {
        let n = self.profs.len() as i32;
        let i = self.profs.iter().position(|p| p.name == cur).unwrap_or(0) as i32;
        self.profs[((i + d).rem_euclid(n.max(1))) as usize].name.clone()
    }

    fn unique_name(&self, base: &str) -> String {
        let base = store::safe_name(base);
        let base = if base.is_empty() { "Profil".to_string() } else { base };
        if !self.profs.iter().any(|p| p.name == base) { return base; }
        (2..).map(|i| format!("{base} {i}")).find(|n| !self.profs.iter().any(|p| &p.name == n)).unwrap()
    }

    pub fn profiles_panel(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap_1();
        for (i, p) in self.profs.iter().enumerate() {
            let on = p.name == self.set.active;
            let (n1, n2, n3, n4, n5) = (p.name.clone(), p.name.clone(), p.name.clone(), p.name.clone(), p.name.clone());
            list = list.child(div().flex().items_center().justify_between().px_2().py_1().rounded_md().bg(rgb(PANEL2)).border_1().border_color(rgb(if on { OK } else { LINE }))
                .child(div().flex().items_center().gap_2().text_size(sp(13.))
                    .child(div().id(("pfav", i)).cursor_pointer().text_color(rgb(if p.fav { 0xffc400 } else { MUTED })).child(if p.fav { "★" } else { "☆" })
                        .on_click(cx.listener(move |t, _, _, cx| { if let Some(mut q) = t.profs.iter().find(|q| q.name == n1).cloned() { q.fav = !q.fav; let _ = store::save(&Self::prof_dir(), &q); t.reload_profiles(); } cx.notify(); })))
                    .child(div().child(p.name.clone()))
                    .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("{}{}{}", if on { "aktiv · " } else { "" }, if p.name == self.set.default { "Standard · " } else { "" }, if p.proto.is_empty() { String::new() } else { p.proto.to_uppercase() }))))
                .child(div().flex().gap_1()
                    .child(self.btn(("pload", i), "Laden", !on).on_click(cx.listener(move |t, _, _, cx| { t.switch_profile(&n2); cx.notify(); })))
                    .child(self.btn(("pdup", i), "Duplizieren", false).on_click(cx.listener(move |t, _, _, cx| {
                        if let Some(mut q) = t.profs.iter().find(|q| q.name == n3).cloned() { q.name = t.unique_name(&format!("{} Kopie", q.name)); q.fav = false; let _ = store::save(&Self::prof_dir(), &q); t.reload_profiles(); } cx.notify(); })))
                    .child(self.btn(("pexp", i), "Export", false).on_click(cx.listener(move |t, _, _, cx| {
                        let Some(q) = t.profs.iter().find(|q| q.name == n4).cloned() else { return };
                        let rx = cx.prompt_for_new_path(&dirs_documents(), Some(&format!("{}.json", store::safe_name(&q.name))));
                        cx.spawn(async move |this, cx| {
                            if let Ok(Ok(Some(path))) = rx.await {
                                let r = std::fs::write(&path, serde_json::to_string_pretty(&q.to_json()).unwrap());
                                let _ = this.update(cx, |t, cx| { t.status = match r { Ok(_) => format!("Exportiert: {}", path.display()), Err(e) => format!("Export fehlgeschlagen: {e}") }; cx.notify(); });
                            }
                        }).detach();
                    })))
                    .child(self.btn(("pdel", i), "Löschen", false).on_click(cx.listener(move |t, _, _, cx| {
                        if t.profs.len() > 1 {
                            let _ = std::fs::remove_file(store::path(&Self::prof_dir(), &n5));
                            t.reload_profiles();
                            if t.set.default == n5 { t.set.default = t.profs[0].name.clone(); }
                            t.set.rules.retain(|r| r.profile != n5);
                            if t.set.active == n5 { let p = t.profs[0].clone(); t.apply_profile(&p); }
                            t.save_settings();
                        } else { t.status = "Das letzte Profil kann nicht gelöscht werden".into(); }
                        cx.notify(); }))))
            );
        }
        let mut rules = div().flex().flex_col().gap_1();
        for (i, r) in self.set.rules.iter().enumerate() {
            let (e1, e2, e3, e4) = (r.exe.clone(), r.exe.clone(), r.exe.clone(), r.exe.clone());
            let prof = r.profile.clone();
            let ok = self.profs.iter().any(|p| p.name == prof);
            rules = rules.child(div().flex().items_center().justify_between().px_2().py_1().rounded_md().bg(rgb(PANEL2)).border_1().border_color(rgb(LINE)).text_size(sp(13.))
                .child(div().flex().items_center().gap_2().child(div().text_color(rgb(MUTED)).child(format!("{}.", i + 1))).child(r.exe.clone()))
                .child(div().flex().items_center().gap_1()
                    .child(self.btn(("rprev", i), "◀", false).on_click(cx.listener(move |t, _, _, cx| {
                        if let Some(x) = t.set.rules.iter().position(|r| r.exe == e1) { let n = t.cycle(&t.set.rules[x].profile.clone(), -1); t.set.rules[x].profile = n; t.save_settings(); } cx.notify(); })))
                    .child(div().w(sp(130.)).text_center().text_color(rgb(if ok { TEXT } else { WARN })).child(if ok { prof.clone() } else { format!("{prof} (fehlt)") }))
                    .child(self.btn(("rnext", i), "▶", false).on_click(cx.listener(move |t, _, _, cx| {
                        if let Some(x) = t.set.rules.iter().position(|r| r.exe == e2) { let n = t.cycle(&t.set.rules[x].profile.clone(), 1); t.set.rules[x].profile = n; t.save_settings(); } cx.notify(); })))
                    .child(self.btn(("rup", i), "▲", false).on_click(cx.listener(move |t, _, _, cx| {
                        if let Some(x) = t.set.rules.iter().position(|r| r.exe == e3) { if x > 0 { t.set.rules.swap(x, x - 1); t.save_settings(); } } cx.notify(); })))
                    .child(self.btn(("rdel", i), "✕", false).on_click(cx.listener(move |t, _, _, cx| { t.set.rules.retain(|r| r.exe != e4); t.save_settings(); cx.notify(); })))));
        }
        if self.set.rules.is_empty() { rules = rules.child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Noch keine Programme. Unten ein laufendes Programm anklicken oder den Namen eintippen.")); }
        let mut apps = div().flex().flex_wrap().gap_1();
        for (i, a) in self.apps.iter().enumerate() {
            let a2 = a.clone();
            apps = apps.child(self.btn(("app", i), a, false).on_click(cx.listener(move |t, _, _, cx| { t.add_rule(&a2); cx.notify(); })));
        }
        let aexe = self.aexe.clone();
        let panel = div().w(sp(900.)).max_h(sp(740.)).p_5().rounded_xl().bg(rgb(PANEL)).border_1().border_color(rgb(LINE)).flex().flex_col().gap_3().occlude()
            .child(div().flex().justify_between().items_center()
                .child(div().text_size(sp(19.)).font_weight(FontWeight::BOLD).child("Profile & Programme"))
                .child(self.btn("prcl", "✕", false).on_click(cx.listener(|t, _, _, cx| { t.pmodal = false; t.fid = None; cx.notify(); }))))
            .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Ein Profil enthält Farben, Helligkeit, Effekt, Tastenbelegung und Makros. Änderungen werden im aktiven Profil automatisch gespeichert."))
            .child(div().flex().items_center().gap_2()
                .child(self.field(cx, "pname", &self.pname.clone(), "Name des neuen Profils", 260.))
                .child(self.btn("pnew", "Neu aus aktuellem Zustand", true).on_click(cx.listener(|t, _, _, cx| {
                    let n = t.unique_name(&t.pname.clone()); t.save_active();
                    let p = t.capture(&n); let _ = store::save(&Self::prof_dir(), &p); t.reload_profiles(); t.set.active = n.clone(); t.pname.clear(); t.fid = None; t.save_settings(); t.status = format!("Profil „{n}“ erstellt"); cx.notify(); })))
                .child(self.btn("pimp", "Importieren …", false).on_click(cx.listener(|t, _, _, cx| {
                    let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
                    let _ = t;
                    cx.spawn(async move |this, cx| {
                        if let Ok(Ok(Some(v))) = rx.await { if let Some(f) = v.first() {
                            let r = store::import(f);
                            let _ = this.update(cx, |t, cx| {
                                match r { Ok(mut p) => { p.name = t.unique_name(&p.name); let _ = store::save(&Self::prof_dir(), &p); t.reload_profiles(); t.status = format!("Profil „{}“ importiert", p.name); }
                                    Err(e) => t.status = e }
                                cx.notify(); });
                        } }
                    }).detach();
                }))))
            .child(list)
            .child(div().h(sp(1.)).bg(rgb(LINE)))
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child("Programm-Profile"))
                .child(div().flex().items_center().gap_2()
                    .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(format!("Aktives Fenster: {}", if self.fg_exe.is_empty() { "–" } else { &self.fg_exe })))
                    .child(self.btn("pauto", if self.set.auto_switch { "Automatischer Wechsel: an" } else { "Automatischer Wechsel: aus" }, self.set.auto_switch)
                        .on_click(cx.listener(|t, _, _, cx| { t.set.auto_switch = !t.set.auto_switch; t.save_settings(); if t.set.auto_switch { let e = t.fg_exe.clone(); if !e.is_empty() { t.on_foreground(e); } } cx.notify(); })))))
            .child(div().flex().items_center().gap_2().text_size(sp(13.))
                .child(div().text_color(rgb(MUTED)).child("Standardprofil (Desktop / alle anderen):"))
                .child(self.btn("dprev", "◀", false).on_click(cx.listener(|t, _, _, cx| { t.set.default = t.cycle(&t.set.default.clone(), -1); t.save_settings(); cx.notify(); })))
                .child(div().w(sp(140.)).text_center().child(self.set.default.clone()))
                .child(self.btn("dnext", "▶", false).on_click(cx.listener(|t, _, _, cx| { t.set.default = t.cycle(&t.set.default.clone(), 1); t.save_settings(); cx.notify(); }))))
            .child(rules)
            .child(div().flex().items_center().gap_2()
                .child(self.field(cx, "aexe", &aexe, "Programm, z. B. discord.exe", 260.))
                .child(self.btn("aadd", "Hinzufügen", false).on_click(cx.listener(|t, _, _, cx| { let e = t.aexe.clone(); t.add_rule(&e); t.aexe.clear(); t.fid = None; cx.notify(); })))
                .child(self.btn("aref", "Laufende Programme aktualisieren", false).on_click(cx.listener(|t, _, _, cx| { t.apps = appwatch::running(); cx.notify(); }))))
            .child(apps)
            .child(div().flex().justify_end().child(self.btn("prdone", "Schließen", true).on_click(cx.listener(|t, _, _, cx| { t.pmodal = false; t.fid = None; cx.notify(); }))));
        div().absolute().size_full().bg(rgba(0x000000b8)).flex().items_center().justify_center().occlude().child(panel)
    }

    pub fn add_rule(&mut self, exe: &str) {
        let mut e = exe.trim().to_lowercase();
        if e.is_empty() { return; }
        if !e.ends_with(".exe") { e.push_str(".exe"); }
        if self.set.rules.iter().any(|r| r.exe == e) { self.status = format!("{e} hat schon eine Regel"); return; }
        self.set.rules.push(store::Rule { exe: e.clone(), profile: self.set.active.clone() });
        self.save_settings();
        self.status = format!("Regel für {e} angelegt – Profil rechts wählen");
    }
}

fn dirs_documents() -> PathBuf { std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Documents")).unwrap_or_else(|| ".".into()) }
