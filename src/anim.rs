//! Datenmodell des Animations-Editors: Ebenen -> Lua-Skript (und zurueck, solange es aus dem Editor stammt).
use mlua::{Lua, LuaOptions, StdLib, Table};

const ENGINE: &str = include_str!("../scripts/engine.lua.txt");

pub const EFFECTS: [(&str, &str); 13] = [("static", "Statisch"), ("breathing", "Atmen"), ("spectrum", "Spektrum"), ("wave", "Welle"),
    ("colorwheel", "Farbrad"), ("reactive", "Reaktiv"), ("ripple", "Ring"), ("starlight", "Sterne"), ("audiometer", "Audio-Pegel"), ("equalizer", "Equalizer"), ("musicwave", "Musik-Wellen"), ("meter", "Zustandsanzeige"), ("event", "Ereignis")];

/// Effekte, die sofort laufen oder erst per Tastendruck starten koennen (und dann optional nur einmal ablaufen).
pub fn gated_fx(fx: &str) -> bool { matches!(fx, "static" | "breathing" | "spectrum" | "wave" | "colorwheel" | "starlight" | "audiometer") }

pub const SOURCES: [(&str, &str); 2] = [("cpu", "CPU-Last"), ("volume", "Lautstärke")];
pub const TRIGGERS: [(&str, &str); 6] = [("keydown", "Taste gedrückt"), ("keyup", "Taste losgelassen"), ("hold", "Taste gehalten"),
    ("toggle", "Taste schaltet an/aus"), ("interval", "Alle paar Sekunden"), ("start", "Beim Start")];
pub const TARGETS: [(&str, &str); 4] = [("self", "Diese Taste"), ("near", "Tasten in der Nähe"), ("row", "Ganze Reihe"), ("all", "Alle Tasten")];

pub fn fx_label(fx: &str) -> &'static str {
    EFFECTS.iter().find(|e| e.0 == fx).map(|e| e.1).unwrap_or("Unbekannt")
}

/// Ein Satz pro Effekt fuer die Effekt-Auswahl im Editor.
pub fn fx_desc(fx: &str) -> &'static str {
    match fx {
        "static" => "Eine feste Farbe, keine Bewegung.",
        "breathing" => "Die Farbe wird langsam heller und dunkler.",
        "spectrum" => "Alle Tasten wechseln gemeinsam durch die Farben.",
        "wave" => "Ein Farbverlauf zieht über die Tastatur.",
        "colorwheel" => "Die Farben drehen sich um die Mitte.",
        "reactive" => "Gedrückte Tasten leuchten auf und klingen aus.",
        "ripple" => "Von der gedrückten Taste läuft ein Ring nach außen.",
        "starlight" => "Zufällige Tasten funkeln kurz auf.",
        "audiometer" => "Zeigt die Lautstärke des PC-Tons als Balken.",
        "equalizer" => "Balken wie ein Equalizer: Jede Spalte ist ein Tonbereich, die Höhe zeigt die Lautstärke.",
        "musicwave" => "Wellen zur Musik: Bässe große, Höhen feine schnelle Wellen.",
        "meter" => "Die gewählten Tasten füllen sich wie ein Balken: CPU-Last oder Lautstärke.",
        "event" => "Eigene Regel: Wenn etwas passiert, leuchten bestimmte Tasten.",
        _ => "",
    }
}

/// Was die Farben im jeweiligen Effekt bedeuten.
pub fn fx_color_hint(fx: &str) -> &'static str {
    match fx {
        "static" | "breathing" => "Dieser Effekt nutzt eine Farbe.",
        "spectrum" => "Alle Tasten wechseln der Reihe nach durch diese Farben.",
        "wave" => "Die Welle zeigt diese Farben als Verlauf.",
        "colorwheel" => "Diese Farben drehen sich um die Mitte.",
        "reactive" | "ripple" | "event" => "Erste Farbe beim Drücken, letzte beim Ausklingen. „Durchsichtig“ blendet aus.",
        "starlight" => "Jeder Stern bekommt eine Mischung dieser Farben.",
        "audiometer" => "Von unten (leise) nach oben (laut).",
        "equalizer" => "Von unten (niedrig) nach oben (hoch) im Balken.",
        "musicwave" => "Erste Farbe = Bässe, mittlere = Mitten, letzte = Höhen.",
        "meter" => "Von links (wenig) nach rechts (viel) im Balken.",
        _ => "",
    }
}

/// Einzeilige Zusammenfassung einer Ebene fuer die Ebenenliste.
pub fn summary(l: &Layer) -> String {
    let keys = match &l.keys {
        None => "alle Tasten".to_string(),
        Some(v) => {
            let maus = v.iter().any(|k| k.starts_with("maus_"));
            let n = v.iter().filter(|k| !k.starts_with("maus_")).count();
            let t = match n { 0 if maus => String::new(), 0 => "keine Tasten".into(), 1 => "1 Taste".into(), n => format!("{n} Tasten") };
            match (maus, t.is_empty()) { (true, true) => "Maus".into(), (true, false) => format!("{t} + Maus"), _ => t }
        }
    };
    let name = |list: &[(&str, &'static str)], v: &str| list.iter().find(|x| x.0 == v).map_or("", |x| x.1);
    let when = match l.fx.as_str() {
        "event" => format!("{} → {}", name(&TRIGGERS, &l.trigger), name(&TARGETS, &l.target)),
        "reactive" | "ripple" => "bei Tastendruck".into(),
        "meter" => name(&SOURCES, &l.src).into(),
        _ if gated_fx(&l.fx) && l.start != "auto" => "startet bei Tastendruck".into(),
        _ => String::new(),
    };
    if when.is_empty() { keys } else { format!("{keys} · {when}") }
}

/// Farbe des Verlaufs an Stelle u (0..1) wie in der Engine: RGB und Deckkraft 0..1.
pub fn sample(l: &Layer, u: f64) -> ([u8; 3], f64) {
    let n = l.cols.len();
    let col = |c: &[u8; 4]| ([c[0], c[1], c[2]], c[3] as f64 / 100.);
    match n { 0 => return ([0; 3], 0.), 1 => return col(&l.cols[0]), _ => {} }
    let pos: Vec<f64> = l.stops.clone().filter(|s| s.len() == n).unwrap_or_else(|| (0..n).map(|i| i as f64 / (n - 1) as f64).collect());
    let j = (0..n - 1).find(|&j| u <= pos[j + 1]).unwrap_or(n - 2);
    let t = if pos[j + 1] > pos[j] { ((u - pos[j]) / (pos[j + 1] - pos[j])).clamp(0., 1.) } else { 0. };
    let (a, b) = (l.cols[j], l.cols[j + 1]);
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    ([m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])], (a[3] as f64 + (b[3] as f64 - a[3] as f64) * t) / 100.)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub fx: String,
    pub alpha: i32,        // 0..100
    pub start: String,     // auto | onkeypress | onselectedkeypress
    pub angle: i32,
    pub speed: i32,
    pub width: i32,
    pub split: bool,
    pub dur: String,       // short | medium | long
    pub trigger: String,   // Ereignis: keydown | keyup | hold | toggle | interval | start
    pub target: String,    // Ereignis: self | near | row | all
    pub mode: String,      // Ereignis: fade (ausblenden) | solid (bleibt)
    pub every: i32,        // Ereignis: Sekunden bei interval
    pub density: i32,
    pub boost: f64,
    pub src: String,       // Zustandsanzeige: cpu | volume
    pub cols: Vec<[u8; 4]>, // r,g,b, Deckkraft 0..100 (0 = transparent)
    pub stops: Option<Vec<f64>>,
    pub keys: Option<Vec<String>>, // None = alle Tasten
    pub once: bool,
    pub pause: i32,        // Welle: Sekunden Pause nach jedem Durchlauf (0 = durchgehend)        // nach Tastendruck-Start nur einen Durchlauf zeigen
    pub fit: bool,
    pub center: Option<(f64, f64)>, // Farbrad: Drehpunkt (0..1 der Tastaturbreite/-hoehe), None = Mitte         // Tastenform stammt von der Razer-Volltastatur und wird auf andere Tastaturen uebertragen
    pub ci: usize,         // gewaehlte Farbe (nur UI)
}

impl Layer {
    pub fn new(fx: &str) -> Layer {
        let cols: Vec<[u8; 4]> = match fx {
            "static" => vec![[255, 0, 80, 100]],
            "spectrum" | "colorwheel" => vec![[255, 0, 0, 100], [255, 255, 0, 100], [0, 255, 0, 100], [0, 255, 255, 100], [0, 0, 255, 100], [255, 0, 255, 100], [255, 0, 0, 100]],
            "wave" => vec![[255, 0, 128, 100], [0, 128, 255, 100], [255, 0, 128, 100]],
            "reactive" => vec![[255, 255, 255, 100], [255, 64, 0, 0]],
            "ripple" => vec![[255, 255, 255, 100], [0, 128, 255, 0]],
            "audiometer" => vec![[0, 40, 255, 100], [160, 0, 255, 100], [255, 255, 255, 100]],
            "musicwave" => vec![[255, 0, 110, 100], [150, 0, 255, 100], [0, 220, 255, 100]],
            "equalizer" => vec![[0, 220, 255, 100], [150, 0, 255, 100], [255, 0, 110, 100]],
            "meter" => vec![[0, 220, 90, 100], [255, 200, 0, 100], [255, 40, 40, 100]],
            _ => vec![[255, 255, 255, 100]],
        };
        Layer { fx: fx.into(), alpha: 100, start: if fx == "ripple" || fx == "event" { "onkeypress" } else { "auto" }.into(), angle: if fx == "musicwave" { 270 } else { 0 },
            speed: if fx == "ripple" || fx == "musicwave" { 20 } else { 5 }, width: if fx == "ripple" { 300 } else { 100 }, split: fx == "musicwave", dur: "medium".into(),
            density: 10, boost: 1.0, src: "cpu".into(), cols, stops: None, keys: None, ci: 0, once: false, pause: 0, fit: false, center: None,
            trigger: "keydown".into(), target: "self".into(), mode: "fade".into(), every: 3 }
    }

    pub fn uses(&self, what: &str) -> bool {
        match what {
            "speed" => matches!(self.fx.as_str(), "spectrum" | "wave" | "ripple" | "breathing" | "colorwheel" | "musicwave"),
            "launch" => gated_fx(&self.fx),
            "once" => gated_fx(&self.fx) && self.start != "auto",
            "width" => matches!(self.fx.as_str(), "wave" | "ripple" | "musicwave"),
            "angle" => self.fx == "wave" || (self.fx == "musicwave" && !self.split),
            "split" => matches!(self.fx.as_str(), "wave" | "musicwave"),
            "pause" => self.fx == "wave" && self.start == "auto",
            "dur" => matches!(self.fx.as_str(), "reactive" | "starlight") || (self.fx == "event" && self.mode == "fade"),
            "density" => self.fx == "starlight",
            "start" => self.fx == "ripple" || (self.fx == "event" && matches!(self.trigger.as_str(), "keydown" | "keyup" | "hold" | "toggle")),
            "event" => self.fx == "event",
            "source" => self.fx == "meter",
            "boost" => matches!(self.fx.as_str(), "audiometer" | "musicwave" | "equalizer"),
            _ => false,
        }
    }
}

fn lua_str(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) }

fn layer_lua(l: &Layer) -> String {
    let cols: Vec<String> = l.cols.iter().map(|c| format!("{{{},{},{},{}}}", c[0], c[1], c[2], c[3])).collect();
    let mut s = format!("{{fx={}, alpha={:.2}, start={}, angle={}, speed={}, width={}, split={}, dur={}, density={}, boost={:.2}, src={}, trigger={}, target={}, mode={}, every={}, cols={{{}}}",
        lua_str(&l.fx), l.alpha as f64 / 100.0, lua_str(&l.start), l.angle, l.speed, l.width, l.split, lua_str(&l.dur), l.density, l.boost, lua_str(&l.src),
        lua_str(&l.trigger), lua_str(&l.target), lua_str(&l.mode), l.every, cols.join(","));
    if l.once { s += ", once=true"; }
    if l.pause > 0 && l.fx == "wave" { s += &format!(", pause={}", l.pause); }
    if let Some((x, y)) = l.center { s += &format!(", cx={x:.2}, cy={y:.2}"); }
    if l.fit && l.keys.is_some() { s += ", fit=true"; }
    if let Some(st) = &l.stops { s += &format!(", stops={{{}}}", st.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(",")); }
    match &l.keys {
        Some(k) => s += &format!(", keys={{{}}}", k.iter().map(|k| lua_str(k)).collect::<Vec<_>>().join(",")),
        None => s += ", bg=true",
    }
    s + "}"
}

/// Komplettes Skript: Kopf + LAYERS-Tabelle + Engine.
pub fn generate(layers: &[Layer]) -> String {
    let body: Vec<String> = layers.iter().map(|l| format!("  -- {}\n  {}", fx_label(&l.fx), layer_lua(l))).collect();
    format!("-- Mit dem Animations-Editor von RGB Studio erstellt. Ebenen werden von unten nach oben ueberlagert.\n-- Die LAYERS-Tabelle kann hier von Hand geaendert oder im Editor wieder geladen werden.\nlocal LAYERS = {{\n{}\n}}\n\n{}",
        body.join(",\n"), ENGINE)
}

/// Mitgelieferte Presets als Ebenen (damit sie im Editor visuell bearbeitbar sind): (Datei, Kopfzeile, Ebenen).
#[cfg(test)]
pub fn builtin_presets() -> Vec<(&'static str, &'static str, Vec<Layer>)> {
    let l = |fx: &str, f: &dyn Fn(&mut Layer)| { let mut x = Layer::new(fx); f(&mut x); x };
    let white = [255, 255, 255, 100];
    vec![
        ("01_klick_welle.lua", "Klick-Welle: Bei jedem Tastendruck läuft ein farbiger Ring von der Taste aus über die Tastatur.", vec![
            l("ripple", &|x| { x.speed = 20; x.width = 200; x.cols = vec![[0, 200, 255, 100], [170, 0, 255, 100], [255, 0, 120, 0]]; }),
        ]),
        ("02_reaktiv.lua", "Reaktiv: Gedrückte Tasten glühen orange auf und verblassen langsam zu dunklem Blau.", vec![
            l("static", &|x| x.cols = vec![[0, 25, 90, 100]]),
            l("reactive", &|x| { x.dur = "long".into(); x.cols = vec![[255, 120, 0, 100], [0, 25, 90, 0]]; }),
        ]),
        ("03_regenbogen_welle.lua", "Regenbogen-Welle: Ein Regenbogen zieht über Tastatur und Maus.", vec![
            l("wave", &|x| { x.speed = 10; x.width = 100; x.cols = vec![[255, 0, 0, 100], [255, 255, 0, 100], [0, 255, 0, 100], [0, 255, 255, 100], [0, 0, 255, 100], [255, 0, 255, 100], [255, 0, 0, 100]]; }),
        ]),
        ("04_atmen.lua", "Atmen: Alles pulsiert sanft in einer Farbe.", vec![
            l("breathing", &|x| { x.speed = 12; x.cols = vec![[150, 0, 255, 100]]; }),
        ]),
        ("05_deutschland.lua", "Deutschland: Schwarz-Rot-Gold; gedrückte Tasten leuchten weiß, die Nachbarn glimmen kurz mit.", vec![
            l("wave", &|x| { x.speed = 0; x.angle = 90; x.width = 60;
                x.cols = vec![[1, 1, 1, 100], [1, 1, 1, 100], [255, 0, 0, 100], [255, 0, 0, 100], [255, 170, 0, 100], [255, 170, 0, 100]];
                x.stops = Some(vec![0.0, 0.32, 0.33, 0.62, 0.63, 1.0]); }),
            l("event", &|x| { x.trigger = "keydown".into(); x.target = "near".into(); x.mode = "fade".into(); x.dur = "short".into(); x.alpha = 70; x.cols = vec![white]; }),
            l("event", &|x| { x.trigger = "hold".into(); x.target = "self".into(); x.mode = "fade".into(); x.dur = "short".into(); x.cols = vec![white]; }),
        ]),
        ("18_musik_wellen.lua", "Musik-Wellen: Equalizer-Balken springen mit der Musik (links tief, rechts hoch, weiße Höhenmarken), dazu laufen Wellen von unten nach oben – Bässe große, Höhen feine schnelle. Bei Stille bleibt es dunkel.", vec![
            l("static", &|x| x.cols = vec![[6, 0, 24, 100]]),
            l("equalizer", &|_| {}),
            l("musicwave", &|x| { x.split = false; x.angle = 270; x.alpha = 55; x.cols = vec![[255, 0, 110, 100], [255, 120, 0, 100], [255, 255, 255, 100]]; }),
        ]),
        ("19_system_anzeige.lua", "System-Anzeige: Die F-Tasten werden zu Balken – F1 bis F6 zeigen die CPU-Last (grün bis rot), F7 bis F12 die Lautstärke (blau bis weiß).", {
            let ks = |v: &[&str]| Some(v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
            vec![
                l("static", &|x| x.cols = vec![[6, 0, 24, 100]]),
                l("meter", &|x| { x.keys = ks(&["f1", "f2", "f3", "f4", "f5", "f6"]); x.src = "cpu".into(); }),
                l("meter", &|x| { x.keys = ks(&["f7", "f8", "f9", "f10", "f11", "f12"]); x.src = "volume".into(); x.cols = vec![[0, 90, 255, 100], [120, 80, 255, 100], [255, 255, 255, 100]]; }),
            ]
        }),
        ("17_gamer.lua", "Gamer: WASD glüht wie Lava, Spieltasten leuchten cyan, die Maus macht mit – jeder Druck und Klick blitzt auf und schickt eine Welle los.", {
            let ks = |v: &[&str]| Some(v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
            let wasd = ["w", "a", "s", "d"];
            let maus = ["maus_rad", "maus_logo"];
            let spiel = ["q", "e", "r", "f", "g", "1", "2", "3", "4", "5", "tab", "lshift", "lctrl", "space", "escape"];
            let alle: Vec<&str> = wasd.iter().chain(&maus).chain(&spiel).copied().collect();
            vec![
                // dunkler, langsam ziehender Grund, damit die markierten Tasten herausstechen
                l("wave", &|x| { x.speed = 3; x.width = 220; x.angle = 20; x.cols = vec![[18, 0, 45, 100], [0, 12, 40, 100], [18, 0, 45, 100]]; }),
                // jeder Tastendruck (und Klick) schickt einen glimmenden Ring ueber die Tastatur
                l("ripple", &|x| { x.speed = 22; x.width = 140; x.cols = vec![[255, 70, 0, 80], [255, 0, 80, 0]]; }),
                l("static", &|x| { x.keys = ks(&spiel); x.cols = vec![[0, 150, 255, 100]]; }),
                l("breathing", &|x| { x.keys = ks(&spiel); x.speed = 8; x.alpha = 45; x.cols = vec![[180, 240, 255, 100]]; }),
                // Lava: Rot-Orange laeuft ueber WASD und die Maus
                l("wave", &|x| { x.keys = ks(&wasd.iter().chain(&maus).copied().collect::<Vec<_>>()); x.speed = 12; x.width = 45; x.angle = 0;
                    x.cols = vec![[255, 0, 20, 100], [255, 110, 0, 100], [255, 0, 60, 100], [255, 0, 20, 100]]; }),
                // gehaltene Taste/Maustaste wird heller, jeder Druck blitzt weiss auf
                l("event", &|x| { x.keys = ks(&alle); x.trigger = "hold".into(); x.target = "self".into(); x.alpha = 40; x.cols = vec![white]; }),
                l("event", &|x| { x.keys = ks(&alle); x.start = "onselectedkeypress".into(); x.trigger = "keydown".into(); x.target = "self".into();
                    x.dur = "short".into(); x.cols = vec![white, [255, 200, 120, 0]]; }),
            ]
        }),
    ]
}

/// Preset-Datei: eigene Kopfzeile ("-- Name: Beschreibung") + Editor-Format.
#[cfg(test)]
pub fn generate_named(head: &str, layers: &[Layer]) -> String { format!("-- {head}\n{}", generate(layers)) }

/// Liest die LAYERS-Tabelle eines Skripts (Editor-Format). Der Rest des Skripts wird nur gelesen, nie ausgefuehrt.
pub fn parse(src: &str) -> Result<Vec<Layer>, String> {
    let start = src.find("local LAYERS").ok_or("Keine LAYERS-Tabelle – dieses Skript stammt nicht aus dem Editor")?;
    let open = start + src[start..].find('{').ok_or("LAYERS-Tabelle unvollständig")?;
    let (mut depth, mut end) = (0i32, None);
    let mut in_str = false;
    let b = src.as_bytes();
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'"' if !(i > 0 && b[i - 1] == b'\\') => in_str = !in_str,
            b'{' if !in_str => depth += 1,
            b'}' if !in_str => { depth -= 1; if depth == 0 { end = Some(i); break; } }
            _ => {}
        }
        i += 1;
    }
    let end = end.ok_or("LAYERS-Tabelle unvollständig")?;
    let lua = Lua::new_with(StdLib::NONE, LuaOptions::new()).map_err(|e| e.to_string())?;
    let t: Table = lua.load(format!("return {}", &src[open..=end])).eval().map_err(|e| e.to_string())?;
    let mut out = vec![];
    for v in t.sequence_values::<Table>() {
        let v = v.map_err(|e| e.to_string())?;
        let fx: String = v.get("fx").map_err(|e| e.to_string())?;
        let mut l = Layer::new(&fx);
        let num = |k: &str, d: f64| v.get::<Option<f64>>(k).ok().flatten().unwrap_or(d);
        l.alpha = (num("alpha", 1.0) * 100.0).round() as i32;
        l.angle = num("angle", 0.0) as i32; l.speed = num("speed", l.speed as f64) as i32; l.width = num("width", l.width as f64) as i32;
        l.density = num("density", 10.0) as i32; l.boost = num("boost", 1.0);
        l.split = v.get::<Option<bool>>("split").ok().flatten().unwrap_or(false);
        if let Some(s) = v.get::<Option<String>>("start").ok().flatten() { l.start = s; }
        if let Some(s) = v.get::<Option<String>>("dur").ok().flatten() { l.dur = s; }
        if let Some(s) = v.get::<Option<String>>("trigger").ok().flatten() { l.trigger = s; }
        if let Some(s) = v.get::<Option<String>>("src").ok().flatten() { l.src = s; }
        if let Some(s) = v.get::<Option<String>>("target").ok().flatten() { l.target = s; }
        if let Some(s) = v.get::<Option<String>>("mode").ok().flatten() { l.mode = s; }
        l.every = num("every", 3.0) as i32;
        l.once = v.get::<Option<bool>>("once").ok().flatten().unwrap_or(false);
        l.pause = num("pause", 0.0) as i32;
        l.fit = v.get::<Option<bool>>("fit").ok().flatten().unwrap_or(false);
        if let (Some(x), Some(y)) = (v.get::<Option<f64>>("cx").ok().flatten(), v.get::<Option<f64>>("cy").ok().flatten()) { l.center = Some((x, y)); }
        if let Some(cs) = v.get::<Option<Table>>("cols").ok().flatten() {
            l.cols = cs.sequence_values::<Table>().filter_map(|c| c.ok()).map(|c| {
                let g = |i: i64, d: f64| c.get::<Option<f64>>(i).ok().flatten().unwrap_or(d).clamp(0., 255.) as u8;
                [g(1, 0.), g(2, 0.), g(3, 0.), g(4, 100.).min(100)]
            }).collect();
        }
        if let Some(st) = v.get::<Option<Table>>("stops").ok().flatten() { l.stops = Some(st.sequence_values::<f64>().filter_map(|x| x.ok()).collect()); }
        if v.get::<Option<bool>>("bg").ok().flatten() != Some(true) {
            if let Some(ks) = v.get::<Option<Table>>("keys").ok().flatten() { l.keys = Some(ks.sequence_values::<String>().filter_map(|x| x.ok()).collect()); }
        }
        out.push(l);
    }
    if out.is_empty() { return Err("Die LAYERS-Tabelle ist leer".into()); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rundreise_und_beispiele() {
        for src in [include_str!("../scripts/06_clix_mini.lua"), include_str!("../scripts/07_aurora_borealis.lua"),
                    include_str!("../scripts/08_ambient_dream.lua"), include_str!("../scripts/09_butterfly_nebula.lua"),
                    include_str!("../scripts/10_heart_on_press.lua"), include_str!("../scripts/11_electricity.lua"),
                    include_str!("../scripts/12_diamond_thing.lua"), include_str!("../scripts/13_cherry_blossom.lua"),
                    include_str!("../scripts/14_batman.lua"), include_str!("../scripts/15_matrix.lua"),
                    include_str!("../scripts/16_lightning_strike.lua")] {
            let a = parse(src).unwrap();
            let b = parse(&generate(&a)).unwrap();
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().zip(&b) {
                assert_eq!((&x.fx, x.alpha, &x.cols, &x.keys, x.speed, x.width), (&y.fx, y.alpha, &y.cols, &y.keys, y.speed, y.width));
                assert_eq!(x.pause, y.pause);
                assert_eq!((x.once, x.fit, x.center, &x.start, &x.trigger, x.angle, x.split), (y.once, y.fit, y.center, &y.start, &y.trigger, y.angle, y.split));
            }
        }
        assert!(parse("print('x')").is_err());
    }

    /// Schreibt scripts/01-05 neu (nach Aenderungen an Engine oder builtin_presets): cargo test -- --ignored presets_schreiben
    #[test]
    #[ignore]
    fn presets_schreiben() {
        for (f, head, ls) in builtin_presets() {
            std::fs::write(format!("{}/scripts/{f}", env!("CARGO_MANIFEST_DIR")), generate_named(head, &ls)).unwrap();
        }
    }

    #[test]
    fn mitgelieferte_presets_sind_aktuell() {
        let files = [include_str!("../scripts/01_klick_welle.lua"), include_str!("../scripts/02_reaktiv.lua"),
                     include_str!("../scripts/03_regenbogen_welle.lua"), include_str!("../scripts/04_atmen.lua"),
                     include_str!("../scripts/05_deutschland.lua"), include_str!("../scripts/18_musik_wellen.lua"), include_str!("../scripts/19_system_anzeige.lua"), include_str!("../scripts/17_gamer.lua")];
        for ((_, head, ls), src) in builtin_presets().iter().zip(files) {
            assert_eq!(src.replace("\r\n", "\n"), generate_named(head, ls).replace("\r\n", "\n"), "scripts neu erzeugen: presets_schreiben");
            assert_eq!(parse(src).unwrap().len(), ls.len());
        }
    }

    #[test]
    fn presets_laufen_und_faerben_die_maus() {
        let keys: Vec<(String, f32, f32)> = (0..30).map(|i| (format!("k{i}"), (i % 10) as f32 + 0.5, (i / 10) as f32 + 0.5)).collect();
        let dir = std::env::temp_dir().join(format!("mk_preset_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (f, head, ls) in builtin_presets() {
            let p = dir.join(f);
            std::fs::write(&p, generate_named(head, &ls)).unwrap();
            let sc = crate::script::Script::load(&p, &keys, (10., 3.), Default::default()).unwrap();
            sc.call("on_start", ()).unwrap();
            sc.call("on_key_down", "k5").unwrap();
            for _ in 0..30 { sc.call("on_tick", 0.05).unwrap(); }
            let m = sc.io.borrow().mouse;
            if f == "05_deutschland.lua" { assert!(m[0][0] > 200 && m[0][2] < 50, "{f}: Mausrad {m:?}"); } // Mitte = rot
            if f == "17_gamer.lua" {
                assert!(m[0][0] > 200 && m[0][2] < 120, "{f}: Mausrad soll Lava zeigen {m:?}");
                sc.call("on_mouse_down", 1).unwrap();
                sc.call("on_tick", 0.02).unwrap();
                let w = sc.io.borrow().mouse;
                assert!(w[0].iter().all(|c| *c > 200), "{f}: Linksklick soll das Mausrad aufblitzen lassen {w:?}");
                assert!(w[1][2] < 120, "{f}: Logo bleibt beim Linksklick Lava {w:?}");
            }
            if f != "01_klick_welle.lua" { assert_ne!(m, [[0; 3]; 2], "{f}: Maus bleibt dunkel"); }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Echte Wellen: kuenstliche Frequenzbaender (nur im Test) lassen Basswellen aus der Mitte und Hoehenwellen laufen.
    #[test]
    fn musik_wellen_reagieren_auf_baender() {
        let keys: Vec<(String, f32, f32)> = (0..60).map(|i| (format!("k{i}"), (i % 15) as f32 + 0.5, (i / 15) as f32 + 0.5)).collect();
        let dir = std::env::temp_dir().join(format!("mk_music_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = include_str!("../scripts/18_musik_wellen.lua");
        let p = dir.join("18.lua");
        std::fs::write(&p, src).unwrap();
        let sc = crate::script::Script::load(&p, &keys, (15., 4.), Default::default()).unwrap();
        sc.call("on_start", ()).unwrap();
        let lit = |sc: &crate::script::Script| sc.io.borrow().frame.values().filter(|c| c.iter().any(|&v| v > 40)).count();
        // Stille: nichts ausser dem dunklen Grund
        sc.fake_audio(vec![0.0; 32]);
        for _ in 0..20 { sc.call("on_tick", 0.05).unwrap(); }
        assert_eq!(lit(&sc), 0, "Stille soll ruhig bleiben");
        // gleichmaessig lauter Ton ohne Schlag: kein Dauerfeuer ueber das Ende der Gewoehnung hinaus ist nicht noetig; ein Bass-Schlag nach Stille loest aus
        let mut bass = vec![0.0f32; 32]; for b in bass.iter_mut().take(8) { *b = 1.0; }
        sc.fake_audio(bass);
        let mut max_lit = 0;
        for _ in 0..8 { sc.call("on_tick", 0.05).unwrap(); max_lit = max_lit.max(lit(&sc)); }
        assert!(max_lit >= 4, "Bass-Schlag soll eine Welle starten ({max_lit})");
        // Equalizer: volle Baender = Balken bis oben, nur Bass = nur linke Spalten
        let all = vec![1.0f32; 32];
        sc.fake_audio(all);
        for _ in 0..4 { sc.call("on_tick", 0.05).unwrap(); }
        let io = sc.io.borrow();
        let bright = |id: &str| io.frame[id].iter().any(|&v| v > 100);
        assert!(bright("k0") && bright("k59"), "volle Baender sollen Balken in jeder Spalte zeigen");
        assert!(bright("k5") && bright("k50"), "Balken reichen vom unteren bis zum oberen Rand");
        drop(io);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Zustandsanzeige: der Balken fuellt sich von links nach rechts im Verhaeltnis zum Wert.
    #[test]
    fn zustandsanzeige_fuellt_balken() {
        let keys: Vec<(String, f32, f32)> = (1..=8).map(|i| (format!("f{i}"), i as f32 - 0.5, 0.5)).collect();
        let dir = std::env::temp_dir().join(format!("mk_meter_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut l = Layer::new("meter");
        l.cols = vec![[255, 255, 255, 100]];
        let p = dir.join("m.lua");
        std::fs::write(&p, generate(&[l])).unwrap();
        let sc = crate::script::Script::load(&p, &keys, (8., 1.), Default::default()).unwrap();
        sc.call("on_start", ()).unwrap();
        sc.fake_sys(Some(0.5), None);
        for _ in 0..40 { sc.call("on_tick", 0.05).unwrap(); }
        let lit: Vec<bool> = (1..=8).map(|i| sc.io.borrow().frame[&format!("f{i}")][0] > 150).collect();
        assert_eq!(lit, [true, true, true, true, false, false, false, false], "50 % = vier von acht Tasten");
        sc.fake_sys(Some(0.0), None);
        for _ in 0..60 { sc.call("on_tick", 0.05).unwrap(); }
        assert!(sc.io.borrow().frame.values().all(|c| c[0] < 60), "0 % = nur der schwache Rahmen");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn neue_ebenen_erzeugen_gueltiges_lua() {
        let ls: Vec<Layer> = EFFECTS.iter().map(|e| Layer::new(e.0)).collect();
        let src = generate(&ls);
        assert_eq!(parse(&src).unwrap().len(), ls.len());
    }
}
