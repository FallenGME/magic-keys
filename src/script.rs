//! Lua-Skripting: Skripte faerben Tasten programmatisch und reagieren auf Tastendruecke.
//! Abgesichert: nur base/table/string/math/utf8/coroutine (kein io/os/require/debug), Zeitlimit pro Callback.
use crate::kb::Rgb;
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Value, VmState};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

pub const CALLBACK_LIMIT: Duration = Duration::from_millis(150);

#[derive(Default)]
pub struct Io {
    pub frame: HashMap<String, Rgb>,
    pub mouse: [Rgb; 2],
    pub ids: Vec<String>,
    pub pos: HashMap<String, (f32, f32)>,
    pub size: (f32, f32),
    pub down: HashSet<String>,
    pub log: Vec<String>,
    pub want_audio: bool,          // Skript hat audio.* benutzt -> Loopback starten
    pub audio_ok: bool,
    pub audio_level: f32,
    pub audio_bands: Vec<f32>,
    pub want_sys: bool,            // Skript hat sys.* benutzt -> Systemwerte lesen
    pub sys_cpu: Option<f32>,
    pub sys_vol: Option<f32>,
}

pub struct Script {
    lua: Lua,
    pub io: Rc<RefCell<Io>>,
    pub name: String,
    pub path: PathBuf,
    mtime: Option<SystemTime>,
    deadline: Rc<Cell<Instant>>,
    audio: RefCell<Option<crate::audio::Audio>>,
    audio_failed: Cell<bool>,
    last_audio: Cell<Instant>,
    sys: RefCell<Option<crate::sysmon::SysMon>>,
    sys_fake: Cell<bool>,
}

fn num(v: &Value) -> Option<f64> {
    match v { Value::Integer(i) => Some(*i as f64), Value::Number(n) => Some(*n), _ => None }
}
fn c8(f: f64) -> u8 { f.clamp(0.0, 255.0) as u8 }

/// "#rrggbb" | r,g,b | {r,g,b}
fn parse_color(v: &[Value]) -> Option<Rgb> {
    match v {
        [Value::String(s)] => {
            let s = s.to_str().ok()?; let s = s.trim_start_matches('#');
            let p = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
            Some([p(0)?, p(2)?, p(4)?])
        }
        [Value::Table(t)] => Some([c8(t.get::<f64>(1).ok()?), c8(t.get::<f64>(2).ok()?), c8(t.get::<f64>(3).ok()?)]),
        [r, g, b, ..] => Some([c8(num(r)?), c8(num(g)?), c8(num(b)?)]),
        _ => None,
    }
}

fn hsv(h: f64, s: f64, v: f64) -> Rgb {
    let h = h.rem_euclid(1.0);
    let f = |n: f64| { let k = (n + h * 6.0) % 6.0; v * (1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0 };
    [c8(f(5.0)), c8(f(3.0)), c8(f(1.0))]
}

impl Script {
    /// `keys`: (id, x-Mitte, y-Mitte) aller Tasten; `base`: aktuelle Farben, mit denen das Skript startet.
    pub fn load(path: &Path, keys: &[(String, f32, f32)], size: (f32, f32), base: HashMap<String, Rgb>) -> Result<Script, String> {
        let src = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let lua = Lua::new_with(StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8 | StdLib::COROUTINE, LuaOptions::new()).map_err(|e| e.to_string())?;
        let io = Rc::new(RefCell::new(Io { frame: base, ids: keys.iter().map(|k| k.0.clone()).collect(),
            pos: keys.iter().map(|k| (k.0.clone(), (k.1, k.2))).collect(), size, ..Default::default() }));
        let deadline = Rc::new(Cell::new(Instant::now() + CALLBACK_LIMIT * 20)); // Laden darf etwas laenger dauern
        let e = |e: mlua::Error| e.to_string();
        {
            let dl = deadline.clone();
            lua.set_hook(HookTriggers::new().every_nth_instruction(2000), move |_, _| {
                if Instant::now() > dl.get() { Err(mlua::Error::runtime("Zeitlimit überschritten (Endlosschleife?)")) } else { Ok(VmState::Continue) }
            }).map_err(e)?;
            let g = lua.globals();
            for n in ["dofile", "loadfile", "load", "require", "collectgarbage"] { g.set(n, Value::Nil).map_err(e)?; }

            let leds = lua.create_table().map_err(e)?;
            let i = io.clone();
            leds.set("set", lua.create_function(move |_, (k, rest): (String, mlua::Variadic<Value>)| {
                if let Some(c) = parse_color(&rest) { let mut io = i.borrow_mut(); if io.pos.contains_key(&k) { io.frame.insert(k, c); } }
                Ok(())
            }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            leds.set("get", lua.create_function(move |_, k: String| {
                let c = i.borrow().frame.get(&k).copied().unwrap_or([0; 3]); Ok((c[0], c[1], c[2]))
            }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            leds.set("fill", lua.create_function(move |_, rest: mlua::Variadic<Value>| {
                if let Some(c) = parse_color(&rest) { let mut io = i.borrow_mut(); let ids = io.ids.clone(); for k in ids { io.frame.insert(k, c); } }
                Ok(())
            }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            leds.set("clear", lua.create_function(move |_, ()| { i.borrow_mut().frame.clear(); Ok(()) }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            leds.set("keys", lua.create_function(move |lua, ()| lua.create_sequence_from(i.borrow().ids.clone())).map_err(e)?).map_err(e)?;
            let i = io.clone();
            leds.set("pos", lua.create_function(move |_, k: String| Ok(i.borrow().pos.get(&k).copied().unwrap_or((0.0, 0.0)))).map_err(e)?).map_err(e)?;
            let i = io.clone();
            leds.set("size", lua.create_function(move |_, ()| Ok(i.borrow().size)).map_err(e)?).map_err(e)?;
            // Vorlage fuer "fit"-Ebenen: Tastenmitten der Razer-Volltastatur (id -> {x, y}), Breite, Hoehe
            leds.set("ref", lua.create_function(|lua, ()| {
                let (keys, w, h) = crate::layout::reference();
                let t = lua.create_table()?;
                for (id, x, y) in keys { t.set(id, vec![x, y])?; }
                Ok((t, w, h))
            }).map_err(e)?).map_err(e)?;
            g.set("leds", leds).map_err(e)?;

            let mouse = lua.create_table().map_err(e)?;
            let i = io.clone();
            mouse.set("set", lua.create_function(move |_, (n, rest): (usize, mlua::Variadic<Value>)| { // 1 = Mausrad, 2 = Logo
                if let (Some(c), true) = (parse_color(&rest), (1..=2).contains(&n)) { i.borrow_mut().mouse[n - 1] = c; }
                Ok(())
            }).map_err(e)?).map_err(e)?;
            g.set("mouse", mouse).map_err(e)?;

            let kbd = lua.create_table().map_err(e)?;
            let i = io.clone();
            kbd.set("is_down", lua.create_function(move |_, k: String| Ok(i.borrow().down.contains(&k))).map_err(e)?).map_err(e)?;
            g.set("keyboard", kbd).map_err(e)?;

            // Echter Audio-Pegel (was Windows gerade abspielt); 0, solange nichts laeuft oder kein Loopback moeglich ist
            let au = lua.create_table().map_err(e)?;
            let i = io.clone();
            au.set("level", lua.create_function(move |_, ()| { let mut io = i.borrow_mut(); io.want_audio = true; Ok(io.audio_level) }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            au.set("band", lua.create_function(move |_, f: f64| {
                let mut io = i.borrow_mut(); io.want_audio = true;
                let b = &io.audio_bands;
                if b.is_empty() { return Ok(0.0); }
                let x = f.clamp(0.0, 1.0) * (b.len() - 1) as f64;
                let (j, k) = (x.floor() as usize, x.fract());
                Ok(b[j] as f64 * (1.0 - k) + b[(j + 1).min(b.len() - 1)] as f64 * k)
            }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            au.set("available", lua.create_function(move |_, ()| { let mut io = i.borrow_mut(); io.want_audio = true; Ok(io.audio_ok) }).map_err(e)?).map_err(e)?;
            g.set("audio", au).map_err(e)?;

            // Systemwerte (0..1): CPU-Last und Lautstaerke des Standard-Ausgabegeraets; nil, solange nicht lesbar
            let sy = lua.create_table().map_err(e)?;
            let i = io.clone();
            sy.set("cpu", lua.create_function(move |_, ()| { let mut io = i.borrow_mut(); io.want_sys = true; Ok(io.sys_cpu) }).map_err(e)?).map_err(e)?;
            let i = io.clone();
            sy.set("volume", lua.create_function(move |_, ()| { let mut io = i.borrow_mut(); io.want_sys = true; Ok(io.sys_vol) }).map_err(e)?).map_err(e)?;
            g.set("sys", sy).map_err(e)?;

            let color = lua.create_table().map_err(e)?;
            color.set("hsv", lua.create_function(|_, (h, s, v): (f64, Option<f64>, Option<f64>)| {
                let c = hsv(h, s.unwrap_or(1.0), v.unwrap_or(1.0)); Ok((c[0], c[1], c[2]))
            }).map_err(e)?).map_err(e)?;
            g.set("color", color).map_err(e)?;

            let t0 = Instant::now();
            g.set("time", lua.create_function(move |_, ()| Ok(t0.elapsed().as_secs_f64())).map_err(e)?).map_err(e)?;
            let i = io.clone();
            g.set("print", lua.create_function(move |_, args: mlua::Variadic<Value>| {
                let line = args.iter().map(|v| match v { Value::String(s) => s.to_string_lossy().to_string(), Value::Nil => "nil".into(),
                    other => num(other).map(|n| n.to_string()).unwrap_or_else(|| format!("{other:?}")) }).collect::<Vec<_>>().join(" ");
                let mut io = i.borrow_mut(); io.log.push(line); if io.log.len() > 40 { io.log.remove(0); }
                Ok(())
            }).map_err(e)?).map_err(e)?;
        }
        lua.load(&src).set_name(path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).exec().map_err(e)?;
        let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        Ok(Script { lua, io, name, path: path.to_path_buf(), mtime: std::fs::metadata(path).and_then(|m| m.modified()).ok(), deadline,
            audio: RefCell::new(None), audio_failed: Cell::new(false), last_audio: Cell::new(Instant::now()), sys: RefCell::new(None), sys_fake: Cell::new(false) })
    }

    /// Ruft eine globale Lua-Funktion auf (fehlt sie, passiert nichts). Fehler = Skript wird vom Aufrufer gestoppt.
    pub fn call<A: mlua::IntoLuaMulti>(&self, name: &str, args: A) -> Result<(), String> {
        if name == "on_tick" { self.update_audio(); self.update_sys(); }
        let f: Option<Function> = self.lua.globals().get(name).ok();
        if let Some(f) = f {
            self.deadline.set(Instant::now() + CALLBACK_LIMIT);
            f.call::<()>(args).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(())
    }

    fn update_sys(&self) {
        if !self.io.borrow().want_sys || self.sys_fake.get() { return; }
        let mut s = self.sys.borrow_mut();
        if s.is_none() { *s = Some(crate::sysmon::SysMon::start()); }
        if let Some(m) = s.as_ref() { let mut io = self.io.borrow_mut(); io.sys_cpu = m.cpu(); io.sys_vol = m.volume(); }
    }

    /// Nur fuer Tests: feste Systemwerte statt echter Messung.
    #[cfg(test)]
    pub fn fake_sys(&self, cpu: Option<f32>, vol: Option<f32>) {
        self.sys_fake.set(true);
        let mut io = self.io.borrow_mut();
        io.want_sys = true; io.sys_cpu = cpu; io.sys_vol = vol;
    }

    fn update_audio(&self) {
        if !self.io.borrow().want_audio { return; }
        let mut a = self.audio.borrow_mut();
        if a.is_none() && !self.audio_failed.get() {
            match crate::audio::Audio::start() {
                Ok(x) => *a = Some(x),
                Err(e) => { self.audio_failed.set(true); let mut io = self.io.borrow_mut(); io.log.push(format!("Audio nicht verfügbar: {e}")); }
            }
        }
        let dt = self.last_audio.get().elapsed().as_secs_f32().min(0.2);
        self.last_audio.set(Instant::now());
        if let Some(x) = a.as_mut() {
            let (lvl, bands) = x.analyze(dt);
            let mut io = self.io.borrow_mut();
            io.audio_ok = true; io.audio_level = lvl; io.audio_bands = bands.to_vec();
        }
    }

    /// Nur fuer Tests: feste Frequenzbaender statt echtem Loopback.
    #[cfg(test)]
    pub fn fake_audio(&self, bands: Vec<f32>) {
        self.audio_failed.set(true);
        let mut io = self.io.borrow_mut();
        io.want_audio = true; io.audio_ok = true; io.audio_bands = bands;
    }

    pub fn changed(&self) -> bool {
        std::fs::metadata(&self.path).and_then(|m| m.modified()).ok() != self.mtime
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Vec<(String, f32, f32)> { ["a", "s", "d", "enter"].iter().enumerate().map(|(i, k)| (k.to_string(), i as f32 * 1.0, 0.5)).collect() }
    fn load(src: &str) -> Result<Script, String> {
        let p = std::env::temp_dir().join(format!("rgbstudio_test_{:?}.lua", std::thread::current().id())); // pro Test-Thread eindeutig
        std::fs::write(&p, src).unwrap();
        Script::load(&p, &keys(), (4.0, 1.0), HashMap::new())
    }

    #[test]
    fn beispiele_laufen() {
        for (n, src) in [("klick", include_str!("../scripts/01_klick_welle.lua")), ("reaktiv", include_str!("../scripts/02_reaktiv.lua")),
                         ("regenbogen", include_str!("../scripts/03_regenbogen_welle.lua")), ("atmen", include_str!("../scripts/04_atmen.lua")),
                         ("deutschland", include_str!("../scripts/05_deutschland.lua")),
                         ("clix", include_str!("../scripts/06_clix_mini.lua")), ("aurora", include_str!("../scripts/07_aurora_borealis.lua")),
                         ("ambient", include_str!("../scripts/08_ambient_dream.lua")), ("butterfly", include_str!("../scripts/09_butterfly_nebula.lua"))] {
            let s = load(src).unwrap_or_else(|e| panic!("{n}: {e}"));
            s.call("on_start", ()).unwrap();
            s.call("on_key_down", "a").unwrap();
            for _ in 0..20 { s.call("on_tick", 0.03).unwrap_or_else(|e| panic!("{n}: {e}")); }
            assert!(!s.io.borrow().frame.is_empty() || n == "klick", "{n}: kein Frame");
        }
    }

    const CHROMA: [(&str, &str); 11] = [("clix", include_str!("../scripts/06_clix_mini.lua")), ("aurora", include_str!("../scripts/07_aurora_borealis.lua")),
        ("ambient", include_str!("../scripts/08_ambient_dream.lua")), ("butterfly", include_str!("../scripts/09_butterfly_nebula.lua")),
        ("heart", include_str!("../scripts/10_heart_on_press.lua")), ("electricity", include_str!("../scripts/11_electricity.lua")),
        ("diamond", include_str!("../scripts/12_diamond_thing.lua")), ("cherry", include_str!("../scripts/13_cherry_blossom.lua")),
        ("batman", include_str!("../scripts/14_batman.lua")), ("matrix", include_str!("../scripts/15_matrix.lua")),
        ("lightning", include_str!("../scripts/16_lightning_strike.lua"))];

    fn layout_keys(p: crate::kb::Proto) -> (Vec<(String, f32, f32)>, (f32, f32)) {
        let l = crate::layout::build_with(p, crate::layout::Kind::IsoDe);
        (l.keys.iter().filter(|k| !k.label.is_empty()).map(|k| (k.id.to_string(), k.x + k.w / 2.0, k.y + k.h / 2.0)).collect(), (l.w, l.h))
    }

    /// Farbwechsel ueber einen Effekt: schon der erste Frame (on_start + on_tick(0)) muss die NEUE Farbe zeigen,
    /// nicht den alten Grundzustand (sonst springt die Tastatur kurz auf die vorige Farbe zurueck).
    #[test]
    fn erster_frame_zeigt_neue_farbe_nicht_alte() {
        let mut l = crate::anim::Layer::new("static");
        l.cols = vec![[0, 0, 255, 100]];
        let p = std::env::temp_dir().join("rgbstudio_erstframe.lua");
        std::fs::write(&p, crate::anim::generate(&[l])).unwrap();
        let (ks, size) = layout_keys(crate::kb::Proto::Sino);
        let base: HashMap<String, Rgb> = ks.iter().map(|k| (k.0.clone(), [255, 0, 0])).collect(); // alte Farbe: Rot
        let s = Script::load(&p, &ks, size, base).unwrap();
        s.call("on_start", ()).unwrap();
        s.call("on_tick", 0.0f64).unwrap();
        let f = s.io.borrow();
        assert!(ks.iter().all(|k| f.frame.get(&k.0).is_some_and(|c| c[2] > 200 && c[0] < 40)), "erster Frame muss Blau sein, nicht das alte Rot");
    }

    #[test]
    fn chroma_effekte_auf_razer_und_isy() {
        for proto in [crate::kb::Proto::Razer, crate::kb::Proto::Sino] {
            let (ks, size) = layout_keys(proto);
            for (n, src) in CHROMA {
                let p = std::env::temp_dir().join(format!("rgbstudio_chroma_{n}_{proto:?}.lua"));
                std::fs::write(&p, src).unwrap();
                let s = Script::load(&p, &ks, size, HashMap::new()).unwrap();
                s.call("on_key_down", "g").unwrap();
                let t0 = Instant::now();
                let mut lit = 0;
                for i in 0..90 {
                    if i % 30 == 0 { s.call("on_key_down", "g").unwrap(); s.call("on_key_up", "g").unwrap(); }
                    s.call("on_tick", 0.03).unwrap_or_else(|e| panic!("{n}: {e}"));
                    lit = lit.max(s.io.borrow().frame.values().filter(|c| c.iter().any(|&v| v > 8)).count());
                }
                let ms = t0.elapsed().as_millis();
                assert!(lit > 5, "{n} ({proto:?}): nur {lit} Tasten leuchten");
                println!("{n} ({proto:?}): {:.2} ms pro Tick", ms as f64 / 90.0);
                assert!(ms < 2000, "{n} ({proto:?}): 90 Ticks brauchen {ms} ms");
            }
        }
    }

    #[test]
    fn herz_erscheint_nur_nach_tastendruck() {
        let (ks, size) = layout_keys(crate::kb::Proto::Sino);
        let p = std::env::temp_dir().join("rgbstudio_heart.lua");
        std::fs::write(&p, CHROMA[4].1).unwrap();
        let s = Script::load(&p, &ks, size, HashMap::new()).unwrap();
        let red = |s: &Script| s.io.borrow().frame.values().filter(|c| c[0] > 150 && c[1] < 40 && c[2] < 40).count();
        for _ in 0..20 { s.call("on_tick", 0.03).unwrap(); }
        assert_eq!(red(&s), 0, "Herz schon ohne Tastendruck sichtbar");
        s.call("on_key_down", "a").unwrap();
        let mut seen = 0;
        for _ in 0..30 { s.call("on_tick", 0.03).unwrap(); seen = seen.max(red(&s)); }
        assert!(seen >= 3, "Herz erscheint nicht ({seen} rote Tasten)");
        for _ in 0..200 { s.call("on_tick", 0.03).unwrap(); }
        assert_eq!(red(&s), 0, "Herz verschwindet nicht wieder");
    }

    #[test]
    fn ereignis_ebenen_reagieren() {
        use crate::anim::{generate, Layer};
        let l = crate::layout::build(crate::kb::Proto::Razer);
        let ks: Vec<(String, f32, f32)> = l.keys.iter().map(|k| (k.id.to_string(), k.x + k.w / 2.0, k.y + k.h / 2.0)).collect();
        let run = |trigger: &str, target: &str, mode: &str, f: &dyn Fn(&Script), check: &dyn Fn(usize, bool, bool)| {
            let mut ev = Layer::new("event"); ev.trigger = trigger.into(); ev.target = target.into(); ev.mode = mode.into(); ev.every = 1;
            let p = std::env::temp_dir().join(format!("rgbstudio_ev_{trigger}_{target}_{mode}.lua"));
            std::fs::write(&p, generate(&[ev])).unwrap();
            let s = Script::load(&p, &ks, (l.w, l.h), HashMap::new()).unwrap();
            s.call("on_tick", 0.0).unwrap();
            f(&s);
            for _ in 0..3 { s.call("on_tick", 0.03).unwrap_or_else(|e| panic!("{trigger}: {e}")); }
            let io = s.io.borrow();
            let lit = io.frame.values().filter(|c| c.iter().any(|&v| v > 8)).count();
            check(lit, io.frame.get("g").map_or(false, |c| c.iter().any(|&v| v > 8)), io.frame.get("h").map_or(false, |c| c.iter().any(|&v| v > 8)));
        };
        run("keydown", "self", "fade", &|s| s.call("on_key_down", "g").unwrap(), &|n, g, h| { assert_eq!(n, 1); assert!(g && !h); });
        run("keydown", "all", "fade", &|s| s.call("on_key_down", "g").unwrap(), &|n, _, _| assert!(n > 60, "alle: {n}"));
        run("keydown", "row", "fade", &|s| s.call("on_key_down", "g").unwrap(), &|n, g, h| { assert!(n > 5 && n < 30 && g && h, "row {n}"); });
        run("keydown", "near", "fade", &|s| s.call("on_key_down", "g").unwrap(), &|n, g, _| assert!(g && n > 3 && n < 25, "near {n}"));
        run("keyup", "self", "fade", &|s| { s.call("on_key_down", "g").unwrap(); s.call("on_key_up", "g").unwrap() }, &|n, g, _| assert!(g && n == 1));
        run("hold", "self", "fade", &|s| s.call("on_key_down", "g").unwrap(), &|n, g, _| assert!(g && n == 1));
        run("hold", "self", "fade", &|s| { s.call("on_key_down", "g").unwrap(); s.call("on_tick", 0.03).unwrap(); s.call("on_key_up", "g").unwrap() }, &|n, _, _| assert_eq!(n, 0));
        run("toggle", "self", "fade", &|s| s.call("on_key_down", "g").unwrap(), &|n, g, _| assert!(g && n == 1));
        run("toggle", "self", "fade", &|s| { s.call("on_key_down", "g").unwrap(); s.call("on_tick", 0.03).unwrap(); s.call("on_key_down", "g").unwrap() }, &|n, _, _| assert_eq!(n, 0));
        run("start", "all", "fade", &|_| {}, &|n, _, _| assert!(n > 60));
        run("interval", "all", "fade", &|s| { for _ in 0..40 { s.call("on_tick", 0.03).unwrap(); } }, &|n, _, _| assert!(n > 60));
        run("keydown", "self", "solid", &|s| s.call("on_key_down", "g").unwrap(), &|n, g, _| assert!(g && n == 1));
    }

    #[test]
    fn set_get_und_farbformate() {
        let s = load("function on_tick(dt) leds.set('a', 10, 20, 300); leds.set('s', '#ff8000'); leds.set('d', {1,2,3}); leds.set('nix', 1,1,1) end").unwrap();
        s.call("on_tick", 0.0).unwrap();
        let io = s.io.borrow();
        assert_eq!(io.frame["a"], [10, 20, 255]);
        assert_eq!(io.frame["s"], [255, 128, 0]);
        assert_eq!(io.frame["d"], [1, 2, 3]);
        assert!(!io.frame.contains_key("nix"));
    }

    #[test]
    fn endlosschleife_wird_abgebrochen() {
        let s = load("function on_tick(dt) while true do end end").unwrap();
        let t = Instant::now();
        let e = s.call("on_tick", 0.0).unwrap_err();
        assert!(e.contains("Zeitlimit"), "{e}");
        assert!(t.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn sandbox() {
        let s = load("function on_start() assert(os == nil and io == nil and debug == nil and require == nil and dofile == nil and load == nil) end").unwrap();
        s.call("on_start", ()).unwrap();
        assert!(load("os.execute('calc')").is_err());
    }

    #[test]
    fn fehler_in_callback_wird_gemeldet() {
        let s = load("function on_key_down(k) error('kaputt') end").unwrap();
        assert!(s.call("on_key_down", "a").unwrap_err().contains("kaputt"));
        assert!(load("das ist kein lua").is_err());
    }
}
