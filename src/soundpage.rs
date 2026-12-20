//! Tab „Geräusche“: Tastaturgeräusche an/aus, Lautstärke und die Einstellung „nicht im Stream übertragen“.
use super::*;

impl Studio {
    pub fn refresh_sound_devices(&mut self) {
        let (v, def) = sound::devices();
        self.snd_devs = v; self.snd_def = def;
    }

    /// Ausgabegeraet fuer die Klicks: Some(name) = eigenes Geraet (getrennt vom Standardgeraet), None = Standardgeraet.
    pub fn sound_target(&self) -> Option<String> {
        let d = &self.set.sound_dev;
        (self.set.sound_hide && !d.is_empty() && *d != self.snd_def && self.snd_devs.iter().any(|x| x == d)).then(|| d.clone())
    }

    /// Ausgabe und Tastenabfrage an die Einstellungen anpassen (beim Start und nach jeder Aenderung).
    pub fn sound_sync(&mut self) {
        if !self.set.sound_on { self.snd = None; self.snd_poll = None; self.snd_key = None; return; }
        if self.snd_devs.is_empty() { self.refresh_sound_devices(); }
        let target = self.sound_target();
        if self.snd.is_none() || self.snd_key != Some(target.clone()) {
            self.snd_key = Some(target.clone());
            self.snd = match sound::Player::start(target.as_deref(), self.set.sound_vol) {
                Ok(p) => { self.snd_err.clear(); Some(p) }
                Err(e) => { // gewaehltes Geraet nicht nutzbar: lokal weiter ueber das Standardgeraet, aber ehrlich melden
                    self.snd_err = format!("{e}{}", if target.is_some() { " – spiele ersatzweise über das Standardgerät" } else { "" });
                    if target.is_some() { sound::Player::start(None, self.set.sound_vol).ok() } else { None }
                }
            };
        }
        if let Some(p) = &self.snd { p.set_volume(self.set.sound_vol); }
        if self.snd_poll.is_none() { self.snd_poll = Some(keys::Poller::start()); }
    }

    pub fn sound_tick(&mut self) {
        let (Some(p), Some(pl)) = (&self.snd_poll, &self.snd) else { return };
        for (_, down) in p.drain() { pl.click(!down); }
    }

    pub fn sound_page(&self, cx: &mut Context<Self>) -> Div {
        let card = |title: &str| ui_card().child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(title.to_string()));
        let note = |t: &str| div().text_size(sp(12.)).text_color(rgb(MUTED)).child(t.to_string());
        let s = &self.set;
        let sep = self.sound_target();
        let status = if !s.sound_on { ("Tastaturgeräusche sind aus.".to_string(), MUTED) }
            else if !self.snd_err.is_empty() { (self.snd_err.clone(), WARN) }
            else if let Some(d) = &sep { (format!("Klicks laufen über „{d}“, nicht über das Standardgerät „{}“. Teilst du den Bildschirm mit dem Ton des Standardgeräts, fehlen die Klicks im Stream.", self.snd_def), OK) }
            else if s.sound_hide { ("Kein getrenntes Ausgabegerät gewählt: Die Klicks laufen über das Standardgerät und können im Stream zu hören sein.".to_string(), WARN) }
            else { (format!("Klicks laufen über das Standardgerät „{}“ (und können im Stream zu hören sein).", self.snd_def), MUTED) };
        let mut out = div().flex().flex_col().gap_4();
        out = out.child(card("Tastaturgeräusche")
            .child(note("Spielt bei jedem Tastendruck einen leisen Klick ab (auf allen Tastaturen). Die Tasten werden dafür nur auf gedrückt/losgelassen geprüft, nichts wird gespeichert."))
            .child(div().flex().items_center().gap_2()
                .child(self.btn("snd_on", if s.sound_on { "Tastaturgeräusche: an" } else { "Tastaturgeräusche: aus" }, s.sound_on)
                    .on_click(cx.listener(|t, _, _, cx| { t.set.sound_on = !t.set.sound_on; t.save_settings(); t.sound_sync(); cx.notify(); })))
                .child(div().w(sp(16.)))
                .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Lautstärke"))
                .child(self.btn("snd_vm", "−", false).on_click(cx.listener(|t, _, _, cx| { t.set.sound_vol = t.set.sound_vol.saturating_sub(10).max(10); t.save_settings(); t.sound_sync(); cx.notify(); })))
                .child(div().w(sp(50.)).text_center().child(format!("{} %", s.sound_vol)))
                .child(self.btn("snd_vp", "+", false).on_click(cx.listener(|t, _, _, cx| { t.set.sound_vol = (t.set.sound_vol + 10).min(100); t.save_settings(); t.sound_sync(); cx.notify(); })))
                .child(self.btn("snd_test", "Testklick", false).on_click(cx.listener(|t, _, _, cx| { if let Some(p) = &t.snd { p.click(false); } cx.notify(); })))));
        let mut devs = div().flex().flex_wrap().gap_1();
        devs = devs.child(self.btn("sdev_none", "Kein Gerät gewählt", s.sound_dev.is_empty()).on_click(cx.listener(|t, _, _, cx| { t.set.sound_dev.clear(); t.save_settings(); t.sound_sync(); cx.notify(); })));
        for (i, n) in self.snd_devs.iter().enumerate().filter(|(_, n)| **n != self.snd_def) {
            let n2 = n.clone();
            devs = devs.child(self.btn(("sdev", i), n, s.sound_dev == *n).on_click(cx.listener(move |t, _, _, cx| { t.set.sound_dev = n2.clone(); t.save_settings(); t.sound_sync(); cx.notify(); })));
        }
        out = out.child(card("Tastaturgeräusche nicht im Stream übertragen")
            .child(note("Die Klicks werden über ein eigenes Ausgabegerät (z. B. deine Kopfhörer) abgespielt statt über das Standardgerät, das Discord beim Teilen des Bildschirmtons aufnimmt. Du hörst sie weiter normal, die Standardausgabe von Windows und andere Programme bleiben unberührt."))
            .child(div().flex().child(self.btn("snd_hide", if s.sound_hide { "Nicht im Stream übertragen: an" } else { "Nicht im Stream übertragen: aus" }, s.sound_hide)
                .on_click(cx.listener(|t, _, _, cx| { t.set.sound_hide = !t.set.sound_hide; t.save_settings(); t.sound_sync(); cx.notify(); }))))
            .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(format!("Ausgabegerät für die Klicks (Standardgerät: {}):", if self.snd_def.is_empty() { "–" } else { &self.snd_def })))
            .child(devs)
            .child(div().flex().child(self.btn("sdev_ref", "Geräte neu einlesen", false).on_click(cx.listener(|t, _, _, cx| { t.refresh_sound_devices(); t.sound_sync(); cx.notify(); }))))
            .child(div().flex().items_center().gap_2().child(div().size(sp(8.)).rounded_full().bg(rgb(status.1))).child(div().text_size(sp(12.)).text_color(rgb(status.1)).child(status.0))));
        out.child(card("Was technisch möglich ist")
            .child(note("Windows hat keine Funktion, mit der sich ein Programm selbst aus der Audioaufnahme eines anderen (Discord) ausnehmen kann – das entscheidet allein der Aufnehmende. Zuverlässig getrennt ist nur ein anderes Ausgabegerät als das, dessen Ton gestreamt wird. Ohne zweites Gerät (oder virtuelles Audiogerät) lässt sich der Klick nicht aus dem Stream heraushalten."))
            .child(note("Teilst du nur ein einzelnes Fenster oder Spiel, nimmt Discord in der Regel nur dessen Ton auf – dann sind die Klicks ohnehin nicht dabei (nicht auf allen Systemen getestet).")))
    }
}
