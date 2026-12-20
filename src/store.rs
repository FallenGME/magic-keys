//! Profile (= Themes): Farben, Helligkeit, Effekt, Tasten-Umbelegungen und Makros in einer JSON-Datei pro Profil.
//! Dazu die globalen Einstellungen (aktives Profil, Programm-Regeln, Layout).
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Step { Keys(Vec<String>), Delay(u32) }

#[derive(Clone, Debug, PartialEq)]
pub struct Macro { pub name: String, pub steps: Vec<Step> }

#[derive(Clone, Debug, PartialEq)]
pub enum Action { Disable, Remap(String), Combo(Vec<String>), Macro(String) }

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub fav: bool,
    pub proto: String,            // "razer" | "isy": Farben gelten nur fuer dieses Geraet
    pub colors: Vec<String>,      // "#rrggbb" je LED-Slot
    pub bright: u32,
    pub effect: Option<String>,   // Lua-Quelltext des laufenden Effekts
    pub remaps: Vec<(String, Action)>,
    pub macros: Vec<Macro>,
}

fn step_json(s: &Step) -> Value { match s { Step::Keys(k) => json!({ "keys": k }), Step::Delay(d) => json!({ "delay": d }) } }
fn step_from(v: &Value) -> Option<Step> {
    if let Some(k) = v.get("keys").and_then(|k| k.as_array()) { return Some(Step::Keys(k.iter().filter_map(|x| x.as_str().map(String::from)).collect())); }
    v.get("delay").and_then(|d| d.as_u64()).map(|d| Step::Delay(d as u32))
}
fn action_json(a: &Action) -> Value {
    match a { Action::Disable => json!({ "t": "off" }), Action::Remap(k) => json!({ "t": "key", "v": k }), Action::Combo(k) => json!({ "t": "combo", "v": k }), Action::Macro(m) => json!({ "t": "macro", "v": m }) }
}
fn action_from(v: &Value) -> Option<Action> {
    Some(match v.get("t")?.as_str()? {
        "off" => Action::Disable,
        "key" => Action::Remap(v.get("v")?.as_str()?.to_string()),
        "combo" => Action::Combo(v.get("v")?.as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
        "macro" => Action::Macro(v.get("v")?.as_str()?.to_string()),
        _ => return None,
    })
}

impl Profile {
    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "fav": self.fav, "proto": self.proto, "colors": self.colors, "brightness": self.bright, "effect": self.effect,
            "remaps": self.remaps.iter().map(|(k, a)| json!({ "key": k, "action": action_json(a) })).collect::<Vec<_>>(),
            "macros": self.macros.iter().map(|m| json!({ "name": m.name, "steps": m.steps.iter().map(step_json).collect::<Vec<_>>() })).collect::<Vec<_>>() })
    }
    pub fn from_json(v: &Value) -> Option<Profile> {
        let name = v.get("name")?.as_str()?.to_string();
        Some(Profile {
            name, fav: v.get("fav").and_then(|x| x.as_bool()).unwrap_or(false),
            proto: v.get("proto").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            colors: v.get("colors").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            bright: v.get("brightness").and_then(|b| b.as_u64()).unwrap_or(100).min(100) as u32,
            effect: v.get("effect").and_then(|e| e.as_str()).map(String::from),
            remaps: v.get("remaps").and_then(|r| r.as_array()).map(|a| a.iter().filter_map(|r| Some((r.get("key")?.as_str()?.to_string(), action_from(r.get("action")?)?))).collect()).unwrap_or_default(),
            macros: v.get("macros").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|m| Some(Macro {
                name: m.get("name")?.as_str()?.to_string(),
                steps: m.get("steps")?.as_array()?.iter().filter_map(step_from).collect() })).collect()).unwrap_or_default(),
        })
    }
}

pub fn safe_name(n: &str) -> String {
    n.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect::<String>().trim().to_string()
}

pub fn path(dir: &Path, name: &str) -> PathBuf { dir.join(format!("{}.json", safe_name(name))) }

pub fn save(dir: &Path, p: &Profile) -> Result<(), String> {
    let _ = std::fs::create_dir_all(dir);
    std::fs::write(path(dir, &p.name), serde_json::to_string_pretty(&p.to_json()).unwrap()).map_err(|e| e.to_string())
}

pub fn load_all(dir: &Path) -> Vec<Profile> {
    let mut v: Vec<Profile> = std::fs::read_dir(dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| serde_json::from_str::<Value>(&std::fs::read_to_string(p).ok()?).ok().and_then(|j| Profile::from_json(&j))).collect()).unwrap_or_default();
    v.sort_by(|a, b| b.fav.cmp(&a.fav).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

pub fn import(file: &Path) -> Result<Profile, String> {
    let j: Value = serde_json::from_str(&std::fs::read_to_string(file).map_err(|e| e.to_string())?).map_err(|e| format!("Keine gültige Profil-Datei: {e}"))?;
    Profile::from_json(&j).ok_or_else(|| "Keine gültige Profil-Datei (Name fehlt)".to_string())
}

// ---------- Globale Einstellungen ----------
#[derive(Clone, Debug, Default)]
pub struct Rule { pub exe: String, pub profile: String }

#[derive(Clone, Debug)]
pub struct Settings {
    pub active: String,
    pub default: String,
    pub auto_switch: bool,
    pub rules: Vec<Rule>, // Reihenfolge = Prioritaet
    pub layout: String,   // "iso-de" | "iso-uk" | "ansi-us"
    pub lock_caps: bool,  // Feststelltaste leuchtet in fester Farbe, solange sie aktiv ist
    pub lock_num: bool,   // dasselbe fuer Num
    pub kb_look: String,  // Tastaturfarbe in der Ansicht: "auto" (nach Modell) | "white" | "black"
    pub sound_on: bool,   // Tastaturgeraeusche abspielen
    pub sound_hide: bool, // Geraeusche ueber ein eigenes Ausgabegeraet statt ueber das Standardgeraet (Stream-Aufnahme) spielen
    pub sound_dev: String, // gewaehltes Ausgabegeraet ("" = keines gewaehlt)
    pub sound_vol: u32,   // Lautstaerke 10..100 %
}

impl Default for Settings {
    fn default() -> Self { Settings { active: "Standard".into(), default: "Standard".into(), auto_switch: false, rules: vec![], layout: "iso-de".into(), lock_caps: false, lock_num: false, kb_look: "auto".into(), sound_on: false, sound_hide: true, sound_dev: String::new(), sound_vol: 60 } }
}

impl Settings {
    pub fn load(file: &str) -> Settings {
        let mut s = Settings::default();
        let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return s };
        if let Some(x) = v.get("active").and_then(|x| x.as_str()) { s.active = x.into(); }
        if let Some(x) = v.get("default").and_then(|x| x.as_str()) { s.default = x.into(); }
        if let Some(x) = v.get("auto_switch").and_then(|x| x.as_bool()) { s.auto_switch = x; }
        if let Some(x) = v.get("layout").and_then(|x| x.as_str()) { s.layout = x.into(); }
        if let Some(x) = v.get("lock_caps").and_then(|x| x.as_bool()) { s.lock_caps = x; }
        if let Some(x) = v.get("lock_num").and_then(|x| x.as_bool()) { s.lock_num = x; }
        if let Some(x) = v.get("kb_look").and_then(|x| x.as_str()) { if matches!(x, "auto" | "white" | "black") { s.kb_look = x.into(); } }
        if let Some(x) = v.get("sound_on").and_then(|x| x.as_bool()) { s.sound_on = x; }
        if let Some(x) = v.get("sound_hide").and_then(|x| x.as_bool()) { s.sound_hide = x; }
        if let Some(x) = v.get("sound_dev").and_then(|x| x.as_str()) { s.sound_dev = x.into(); }
        if let Some(x) = v.get("sound_vol").and_then(|x| x.as_u64()) { s.sound_vol = (x as u32).clamp(10, 100); }
        if let Some(r) = v.get("rules").and_then(|r| r.as_array()) {
            s.rules = r.iter().filter_map(|r| Some(Rule { exe: r.get("exe")?.as_str()?.to_lowercase(), profile: r.get("profile")?.as_str()?.into() })).collect();
        }
        s
    }
    pub fn save(&self, file: &str) {
        let v = json!({ "active": self.active, "default": self.default, "auto_switch": self.auto_switch, "layout": self.layout, "lock_caps": self.lock_caps, "lock_num": self.lock_num, "kb_look": self.kb_look, "sound_on": self.sound_on, "sound_hide": self.sound_hide, "sound_dev": self.sound_dev, "sound_vol": self.sound_vol,
            "rules": self.rules.iter().map(|r| json!({ "exe": r.exe, "profile": r.profile })).collect::<Vec<_>>() });
        let _ = std::fs::write(file, serde_json::to_string_pretty(&v).unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geraeusch_und_farbeinstellungen_rundreise() {
        let d = Settings::default();
        assert!(d.sound_hide && !d.sound_on && d.kb_look == "auto", "Stream-Ausschluss standardmaessig an");
        let f = std::env::temp_dir().join("rgbstudio_set_test.json");
        let f = f.to_string_lossy().to_string();
        let mut s = Settings::default();
        s.sound_hide = false; s.sound_on = true; s.sound_dev = "Kopfhörer".into(); s.sound_vol = 80; s.kb_look = "black".into();
        s.save(&f);
        let l = Settings::load(&f);
        assert!(!l.sound_hide && l.sound_on && l.sound_dev == "Kopfhörer" && l.sound_vol == 80 && l.kb_look == "black");
        let _ = std::fs::remove_file(&f);
    }
    #[test]
    fn profil_rundreise() {
        let p = Profile { name: "Test".into(), fav: true, proto: "razer".into(), colors: vec!["#ff0000".into()], bright: 40, effect: Some("x".into()),
            remaps: vec![("a".into(), Action::Remap("b".into())), ("c".into(), Action::Combo(vec!["lctrl".into(), "v".into()])), ("d".into(), Action::Disable)],
            macros: vec![Macro { name: "M".into(), steps: vec![Step::Keys(vec!["lctrl".into(), "c".into()]), Step::Delay(50)] }] };
        let q = Profile::from_json(&p.to_json()).unwrap();
        assert_eq!((q.name, q.fav, q.bright, q.remaps, q.macros), (p.name, p.fav, p.bright, p.remaps, p.macros));
    }
}
