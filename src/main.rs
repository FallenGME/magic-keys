//! RGB Studio - Per-Key-RGB fuer ISY IGK-6500, Razer Ornata V2 und ROCCAT Kone Pro Air (GPUI).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod anim;
mod devdb;
mod sysmon;
mod report;
mod generic;
mod audio;
mod editor;
mod appwatch;
mod input;
mod keyedit;
mod fxpanel;
mod pickers;
mod pages;
mod photo;
mod profiles;
mod store;
mod kb;
mod g15;
mod debug;
mod keys;
mod layout;
mod script;
mod updater;
mod sound;
mod soundpage;

use gpui::prelude::*;
use gpui::*;
use kb::{Candidate, Kb, Proto, Rgb, NLED};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// Farben (dunkles Studio-Design)
const BG: u32 = 0x121212;
const PANEL: u32 = 0x1c1c1c;
const PANEL2: u32 = 0x262626;
const ACCENT_TXT: u32 = 0x7aa2ff;
const LINE: u32 = 0x404040;
const TEXT: u32 = 0xf2f2f2;
const MUTED: u32 = 0x9d9d9d;
const ACCENT: u32 = 0x2f6bff;
const OK: u32 = 0x4cc38a;
const WARN: u32 = 0xe5946b;
const PALETTE: [u32; 18] = [0xff0000, 0xff4000, 0xff8000, 0xffc000, 0xffff00, 0x80ff00, 0x00ff00, 0x00ff80, 0x00ffff,
    0x0080ff, 0x0000ff, 0x4000ff, 0x8000ff, 0xff00ff, 0xff0080, 0xffffff, 0x808080, 0x402000];
static FINGERPRINT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
fn set_scale(v: f32) { SCALE.store(v.clamp(0.6, 2.0).to_bits(), std::sync::atomic::Ordering::Relaxed); }
/// Pixel mit Skalierung: alle Masse wachsen/schrumpfen mit der Fenstergroesse (Basis 1360x780).
pub(crate) fn sp(v: f32) -> Pixels { px(v * f32::from_bits(SCALE.load(std::sync::atomic::Ordering::Relaxed))) }
const UM: f32 = 33.0; // ... im LED-Check-Dialog

/// Nutzerdaten (Zuordnung, Profile, Scan-Log) liegen in %APPDATA%\RGB Studio - getrennt vom Programmordner
fn data_path(name: &str) -> String {
    let dir = std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("RGB Studio")).unwrap_or_else(|| ".".into());
    let _ = std::fs::create_dir_all(&dir);
    dir.join(name).to_string_lossy().into_owned()
}

const EXAMPLES: [(&str, &str); 19] = [
    ("01_klick_welle.lua", include_str!("../scripts/01_klick_welle.lua")),
    ("02_reaktiv.lua", include_str!("../scripts/02_reaktiv.lua")),
    ("03_regenbogen_welle.lua", include_str!("../scripts/03_regenbogen_welle.lua")),
    ("04_atmen.lua", include_str!("../scripts/04_atmen.lua")),
    ("05_deutschland.lua", include_str!("../scripts/05_deutschland.lua")),
    ("06_clix_mini.lua", include_str!("../scripts/06_clix_mini.lua")),
    ("07_aurora_borealis.lua", include_str!("../scripts/07_aurora_borealis.lua")),
    ("08_ambient_dream.lua", include_str!("../scripts/08_ambient_dream.lua")),
    ("09_butterfly_nebula.lua", include_str!("../scripts/09_butterfly_nebula.lua")),
    ("10_heart_on_press.lua", include_str!("../scripts/10_heart_on_press.lua")),
    ("11_electricity.lua", include_str!("../scripts/11_electricity.lua")),
    ("12_diamond_thing.lua", include_str!("../scripts/12_diamond_thing.lua")),
    ("13_cherry_blossom.lua", include_str!("../scripts/13_cherry_blossom.lua")),
    ("14_batman.lua", include_str!("../scripts/14_batman.lua")),
    ("15_matrix.lua", include_str!("../scripts/15_matrix.lua")),
    ("16_lightning_strike.lua", include_str!("../scripts/16_lightning_strike.lua")),
    ("17_gamer.lua", include_str!("../scripts/17_gamer.lua")),
    ("18_musik_wellen.lua", include_str!("../scripts/18_musik_wellen.lua")),
    ("19_system_anzeige.lua", include_str!("../scripts/19_system_anzeige.lua")),
];

const LOCK_CAPS: Rgb = [255, 140, 0];
const LOCK_NUM: Rgb = [0, 200, 255];

fn scripts_dir() -> PathBuf { let d = PathBuf::from(data_path("scripts")); let _ = std::fs::create_dir_all(&d); d }

/// SHA-256 frueherer, unveraendert ausgelieferter Beispiele: nur solche werden bei einem Update ersetzt.
const LEGACY: &[(&str, &str)] = &[
    // Entwicklungsstand vor v0.3.14 (Engine mit Equalizer, ohne Zustandsanzeige)
    ("01_klick_welle.lua", "f1a0d986455bfb908e16c9f946c8eff77367832a72731bae61518843b2b4ae85"),
    ("02_reaktiv.lua", "d5b9a552fc396c0aff9647e5598c959ba2029cf6a648f8fbfaa0a895b40b736f"),
    ("03_regenbogen_welle.lua", "f5597e8e57cd7f8e17d64eb4f17972d38c3b42c9eb7c981a576f11c7d98a7f75"),
    ("04_atmen.lua", "e1c0f604b8854b367d87d34722372ade1c65f5a835bffecd99609c35e9d80aa4"),
    ("05_deutschland.lua", "91062b6e141e6272d8cee7445b5288aabf01c9be8ad62f3e93375a70bac53b66"),
    ("17_gamer.lua", "2a5756361d10bc8c87337316060994fd8c8043712b8cd2f5d4acc4b316039da1"),
    ("18_musik_wellen.lua", "0b963ee84be8303ac2c8fa213fdf9009288fdc5039d46f14622c89f0404a45b9"),
    // v0.3.13: Engine ohne Equalizer, Musik-Wellen nur als Wellen
    ("01_klick_welle.lua", "69c90f0ce0c35b214e39695f364699185c2c4f0da7ad5eaf7546bf8df87e9a79"),
    ("02_reaktiv.lua", "397a23646cc0fb4a92357cef1cf79983cb64e0eae64f496ea415177023392676"),
    ("03_regenbogen_welle.lua", "2b354d07249ac398bbc699d2821609a5c8fb7b0a87d68fd9461035671783adbf"),
    ("04_atmen.lua", "634ae1f7df253ad3550c5019d9f6236b670b0deab5c8aee3e65f4dcb925a268a"),
    ("05_deutschland.lua", "5bbeded0872dc0aa283e5b336eab3c4c639fc56a3c7fba0f157bbb832d98e210"),
    ("17_gamer.lua", "783cb8d3931c9e7fe54a8b2a85d2ab3c4c390f14f54de99a2dbfe95950a1bbe9"),
    ("18_musik_wellen.lua", "292d5e34aeacfceb5d005f93f3a329a60c198939e7d657f706ef7f4f317bd861"),
    // v0.3.12: Engine ohne Musik-Wellen
    ("01_klick_welle.lua", "9d824553920ceeae5b16472c5d4c1608ca961dbeac8b6c1e8b74dcfeadd72c66"),
    ("02_reaktiv.lua", "aac1bb5b66a8ec7df266af966bdb9fd590522768c68a203bc3b24b5bca971138"),
    ("03_regenbogen_welle.lua", "62fedd7032a58c92f0c55bf4e3897668b85ab881c5313e3dc4ae3a48f8866607"),
    ("04_atmen.lua", "1f89734b16a348552217e284d96d1cd9e719735c7e7ed04c176731ebc4420114"),
    ("05_deutschland.lua", "1eb65a6d5c1be8d8ed3fc20c45a232a3c903e9a1816c75509f3b7bd8a43ebe69"),
    ("17_gamer.lua", "772bb963124d48399fa6a7b487713ba247bcece0862d11b61312cc4543b3c6b3"),
    // v0.3.9: Engine ohne eigene Maus-Leuchtflaechen und Mausklicks
    ("01_klick_welle.lua", "6b1f9e6d583c3d896b06a1dad69e3e2f9994693f06c2ce0a25fbfb570953cd55"),
    ("02_reaktiv.lua", "32ddc2dad28a5e78ed5204f7d4ca77cb1b00ef85e9942e6fcc675a242ae9c385"),
    ("03_regenbogen_welle.lua", "f5600af0ad6948fb47dfa09898e83d9491fc6e2926b980db0226c9ed5fa4ee2f"),
    ("04_atmen.lua", "47768a2d9112bdda70aa4e1f6daaafbfbd3446a3d740ca622ed9740657997a26"),
    ("05_deutschland.lua", "81115e5e4a3572ed220963a30ad74d58af7d6519bde6a7faecff4092ad2f6c79"),
    // v0.3.5: Chroma-Effekte mit doppelten Ebenen (Regionen zweier Tastaturen, eine davon verschoben)
    ("06_clix_mini.lua", "116dd0bd556caf52cc58256fba361c3cb280968982c48292aef03c7186511c23"),
    ("07_aurora_borealis.lua", "c56126597bd5231822b098bc7e4cee87a0a79fcf5fc880ea80689dbf45ac4da4"),
    ("08_ambient_dream.lua", "40822e57ee599a353d3c01e924e5921e98e21d4f13d5adcee82468275c10bfc6"),
    ("09_butterfly_nebula.lua", "32310760b9d27be7d408d0b553f46480ba79bff794ea4b8a9f564838e8cabdb0"),
    ("10_heart_on_press.lua", "83cbc406a3593df6fd7ab3fb6ad16da3775dc8913e7bc599b0d19236d9dd4c2e"),
    ("11_electricity.lua", "a5ebda13bd4ec3d40a529388b16eaaece25867b23e3ad2a61b3c586b834c43c0"),
    ("12_diamond_thing.lua", "406fa750db73c6595bd28dc301e88429403664156302155ba9e1f26efaab2bc6"),
    ("13_cherry_blossom.lua", "78e0728e0a6cdf15693dfe2be69e8fc1858b1323b2d57ac30867574873e13ae8"),
    ("14_batman.lua", "0d85fb7bf7f015443d8d556da449467966dd006aa858f8fc4308dd4618910bb6"),
    // Zwischenstand vor v0.3.5 (Engine ohne Wellen-Pause)
    ("01_klick_welle.lua", "11b6c1339a0725fc009d68b31cd48f41534b2c7775e0c9af557008ce35246702"),
    ("02_reaktiv.lua", "22c7d44728feaaa799710c6ec5dce0db940bda4db72d80c2a714918ca9ef63b4"),
    ("03_regenbogen_welle.lua", "67bd9fdd526cb21329b4f6640c7a78b910438750636f3e03fcb15745c65f4824"),
    ("04_atmen.lua", "ea261c51e387c677f6359dd7a092b984fb08b43a3e7823d56e1007a9eec57459"),
    ("05_deutschland.lua", "abbc849d9bc463ae9cd28dc846598454ce877c6d3bb39b591df6d927ea7c1041"),
    ("06_clix_mini.lua", "a9ea97117184ec2fe6a5562cdbfa9abc74fe122a184d7240e9216ea07a01ddee"),
    ("07_aurora_borealis.lua", "8143f0b4b7ed0d690fbdbdb6a90e2202f60ce40268e6df98bf59c13bcaf4d4dc"),
    ("08_ambient_dream.lua", "e31058b4296191de4c118288b4aaacfea2488faff32d77bfce6fe1c1e0f17b64"),
    ("09_butterfly_nebula.lua", "16e4996246ab48b2fef77581e475195275f2110a8778912b4f13c0380802611b"),
    ("10_heart_on_press.lua", "b7ea31f29f0693bb4d1cb1982b77a2369a46425d170b71c5e1b8ed4b6712d82c"),
    ("11_electricity.lua", "5400fda309f3941f200130f9264fbd89fb2571fd94dba7a90c161f6e71d31845"),
    ("12_diamond_thing.lua", "df0e371251c14df5c667a03b2f93487e2e26ed3f88311ddd6291fd7c1262f564"),
    ("13_cherry_blossom.lua", "75fb7ae2d17da1be3863b63c9f169123b591528929bfa34528a4956f007dab43"),
    ("14_batman.lua", "e633149e64d9ff31ac0096984598b54ddf34c8311ccdb24268d5c5ffe25ba62f"),
    // v0.3.4: Engine ohne echtes Audio, Farbrad, Formanpassung, Einmal-Ablauf
    ("01_klick_welle.lua", "ef859aab8828aa988b4f64fc4c5b6cf32ca795d6e87dfb1b0830aa7ec2f18a5a"),
    ("02_reaktiv.lua", "a2216d99d76dc5027224badae313b8f273a42a7bb880b33366a6b757cc33a400"),
    ("03_regenbogen_welle.lua", "ed30d4eaa6374c74ea754fc2715426be888ca7e3a71f1f536ab88d5777713dcd"),
    ("04_atmen.lua", "bbb6056831933192831894646ef3e762df06ac9f1b990d0d9e0ecfee987485d3"),
    ("05_deutschland.lua", "adc36071b94d8d1a40f652a41841994598572a34eaddc5ad68e79918f7378ba8"),
    // Chroma-Effekte bis v0.3.4: Zellen dreier Razer-Tastaturen vermischt (verzerrte Formen), Audio simuliert
    ("06_clix_mini.lua", "ac64781ca1d2b2f14edc9e2a374d0d169d168abc7d38d2caf88166aac10b3fe8"),
    ("07_aurora_borealis.lua", "6255cdd9f099192eb54ae72966ac8e3c54be1692703647e30c77deca544d6da9"),
    ("08_ambient_dream.lua", "893c280aaf6f84bcde2687a7b3a6b6de045a2d62ced5371dbf2947dc424da70d"),
    ("09_butterfly_nebula.lua", "e8d46bd2fb7117e622b8970eddeb982b6677825b5e0b510e7b64d70192424c10"),
    // Code-Fassungen vor den Animation-Presets (jetzt Ebenen, im Editor visuell bearbeitbar)
    ("01_klick_welle.lua", "2596f5638573bc5b7ae81c9e092fa64e32c1dfb0f3698395d7224c3a469a26eb"),
    ("02_reaktiv.lua", "d91ff9819fa187a8cec4f278cfb475d846a8c9169294f54cf94665003a11b1f4"),
    ("03_regenbogen_welle.lua", "5820b3c3ba3aadae1e650e3386cb47fc7a44871d862b113924dd961f4bd80de5"),
    ("04_atmen.lua", "a73112c150f5935615c933d1f7e947c1a2b622542dbf1f3e3b483a1341a47783"),
    ("05_deutschland.lua", "da8ad28cdce2982e9390a8913f7f1b2a05a4aca01be7070c0066a0dd5cbb12be"),
    ("05_deutschland.lua", "8790a74a0a9e10c37be11404436e58bc91ca0d3bd63f5d5d942a61fad831f8ed"),
    ("05_deutschland.lua", "bc62f08d71ac28bea745d228702c35c78c50a0eb8a1193d6e59b7c06cd15ef1e"),
];

/// Fehlende Beispiel-Skripte anlegen. Vorhandene werden nie ueberschrieben - ausser sie sind noch exakt die alte
/// ausgelieferte Fassung (dann gibt es die verbesserte Version); eigene Aenderungen bleiben also immer erhalten.
fn ensure_examples() {
    use sha2::{Digest, Sha256};
    let d = scripts_dir();
    for (n, src) in EXAMPLES {
        let p = d.join(n);
        let outdated = std::fs::read(&p).ok().is_some_and(|b| {
            let h: String = Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect();
            LEGACY.iter().any(|(ln, lh)| *ln == n && *lh == h)
        });
        if !p.exists() || outdated { let _ = std::fs::write(p, src); }
    }
}

/// Tasten zum Schreiben/Spielen: als Helligkeits-Taste ungeeignet, weil sie ueberall in Windows wirken
/// (sonst wird z. B. mit jedem getippten X dunkler, bis alles aus ist).
fn typing_key(id: &str) -> bool {
    id.chars().count() == 1 || matches!(id, "space" | "enter" | "backspace" | "tab" | "capslock" | "lshift" | "rshift" | "lctrl" | "lalt" | "lwin" | "escape")
}

fn spawn_hidden(prog: &str, args: &[&str]) { let _ = std::process::Command::new(prog).args(args).creation_flags(0x0800_0000).spawn(); }

fn hex(c: u32) -> Rgb { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
fn rgb_u(c: Rgb) -> u32 { ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32 }
/// Mischung: t = Anteil von `a`, Rest `b`.
fn mixc(a: Rgb, b: Rgb, t: f32) -> Rgba { let m = |i: usize| (a[i] as f32 * t + b[i] as f32 * (1.0 - t)) as u8; fill([m(0), m(1), m(2)]) }
/// Einheitliche Inhaltskarte (alle Tabs): abgerundet, dezenter Rand.
fn ui_card() -> Div { div().flex().flex_col().gap_3().p_4().rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(LINE)) }
fn fill(c: Rgb) -> Rgba { rgb(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32) }
fn hsv(h: f32) -> Rgb {
    let f = |n: f32| { let k = (n + h * 6.0) % 6.0; ((1.0 - k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0) as u8 };
    [f(5.0), f(3.0), f(1.0)]
}
fn lum(c: Rgb) -> u32 { (c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) / 10 }

struct Studio {
    focus: FocusHandle,
    kb: Option<Kb>,
    mouse: Option<Kb>,
    dbg: debug::Dbg, // Debug-Tab: Diagnose, Tests, Konsole
    g15: Option<g15::G15>, // Logitech G15/G11: kein RGB, nur Beleuchtungsstufen und M-LEDs
    cands: Vec<Candidate>,
    others: Vec<generic::GDev>,          // Tastaturen/Maeuse ohne Lichtsteuerung
    gsel: usize,                         // gewaehltes Geraet davon (Seite 4)
    gscan: Option<generic::GScan>,       // Einscan-Assistent laeuft
    rep_text: String,                    // Seite 5 „Gerät melden“: fertiger Bericht
    rep_busy: bool,
    rep_shared: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    gpoll: Option<keys::Poller>,         // Live-Tasten fuer das Modell (nur solange sichtbar)
    gdown: std::collections::HashSet<String>,
    gmouse: [bool; 5],
    gmodels: HashMap<String, generic::GModel>,
    gswap: bool,                         // self.layout zeigt gerade ein eingescanntes Modell
    layout: layout::Layout,
    proto: Proto,
    map: HashMap<&'static str, usize>, // Taste -> LED-Slot
    colors: Vec<Rgb>,
    mcolors: [Rgb; 2],
    cur: Rgb,
    bkeys: [Option<String>; 2], // Helligkeits-Tasten: [dunkler, heller]
    bsel: Option<usize>,       // wartet auf einen Klick im Diagramm
    just_bound: bool,
    bright: u32, // globale Helligkeit in Prozent (Software-Skalierung der gesendeten Farben)
    rainbow: Option<f32>,
    menu: bool,
    modal: bool,
    sel: Option<&'static str>,
    slot: usize,
    test: bool,
    auto: Option<(usize, Instant)>,
    mods: Modifiers,
    status: String,
    locks: (bool, bool),               // zuletzt gelesener Zustand von Caps und Num (nur gepflegt, solange die Anzeige an ist)
    toast: Option<(String, Instant)>,   // Hinweis unten, verschwindet nach ein paar Sekunden (statt fester Statusleiste)
    toast_src: String,
    upd: updater::Shared,
    upd_seen: updater::State,
    scripts: Vec<PathBuf>,
    script: Option<script::Script>,
    poller: Option<keys::Poller>,
    smodal: bool,
    amine: bool,                 // Animation-Tab: "Meine Animationen" statt Library
    rname: Option<PathBuf>,      // eigene Animation wird gerade umbenannt
    sdel: Option<PathBuf>,       // Loeschen bestaetigen
    smsg: (String, bool), // Text, ist Fehler
    amodal: bool,
    alayers: Vec<anim::Layer>,
    asel: usize,
    aname: String,
    amsg: (String, bool),
    apick: u8,          // Editor: 0 = Ebene bearbeiten, 1 = Effekt fuer neue Ebene waehlen, 2 = Effekt wechseln
    acol: bool,         // Farbwaehler bearbeitet gerade eine Farbe der Ebene
    aload: bool,        // Editor: Vorlagen-Liste offen
    alib: Vec<PathBuf>, // im Editor ladbare Skripte (beim Oeffnen der Liste ermittelt)
    last_tick: Instant,
    last_check: Instant,
    // Profile / Themes / Programm-Regeln
    set: store::Settings,
    profs: Vec<store::Profile>,
    remaps: Vec<(String, store::Action)>,
    only_free: bool,
    last_key: (String, bool), // LED-Check: zuletzt empfangene Taste, im Layout gefunden?
    macros: Vec<store::Macro>,
    fid: Option<&'static str>, // aktives Textfeld
    ftext: String,
    cmodal: bool,
    hsv: (f32, f32, f32),
    pmodal: bool,
    pname: String,
    aexe: String,
    apps: Vec<String>,
    fg_exe: String,
    // Tasten & Makros
    kmodal: bool,
    ksel: Option<String>,
    kmode: keyedit::KMode,
    kpend: Vec<String>,
    msel: Option<usize>,
    mdelay: u32,
    paused: bool,
    // Effekte
    emodal: bool,
    eff: fxpanel::Eff,
    fp_seen: u64,
    // Seiten: 0 = Home, 1 = Tastatur, 2 = Maus; sect: 0 = Beleuchtung, 1 = Geraeteeinstellungen
    page: u8,
    sect: u8,
    // Tastaturgeraeusche
    snd: Option<sound::Player>,
    snd_poll: Option<keys::Poller>,
    snd_key: Option<Option<String>>, // Ausgabegeraet, mit dem der Player gestartet wurde
    snd_devs: Vec<String>,
    snd_def: String,
    snd_err: String,
}

impl Studio {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut s = Studio { focus: cx.focus_handle(), kb: None, mouse: None, g15: None, dbg: Default::default(), cands: vec![], others: vec![], gsel: 0, gscan: None, rep_text: String::new(), rep_busy: false, rep_shared: Default::default(), gpoll: None, gdown: Default::default(), gmouse: [false; 5], gmodels: generic::load_models(), gswap: false, layout: layout::build(Proto::Sino),
            proto: Proto::Sino, map: HashMap::new(), colors: vec![[0; 3]; NLED], mcolors: [[0; 3]; 2], cur: [255, 0, 0], bkeys: [None, None], bsel: None, just_bound: false, bright: 100, rainbow: None,
            menu: false, modal: false, sel: None, slot: 0, test: false, auto: None, mods: Modifiers::default(), status: String::new(), locks: (false, false), toast: None, toast_src: String::new(),
            upd: updater::shared(), upd_seen: updater::State::Idle,
            scripts: vec![], script: None, poller: None, smodal: false, amine: false, rname: None, sdel: None, smsg: (String::new(), false), amodal: false, alayers: vec![], asel: 0, aname: String::new(), amsg: (String::new(), false), apick: 0, acol: false, aload: false, alib: vec![], last_tick: Instant::now(), last_check: Instant::now(),
            set: store::Settings::load(&data_path("einstellungen.json")), profs: vec![], remaps: vec![], only_free: true, last_key: (String::new(), true), macros: vec![], fid: None, ftext: String::new(),
            cmodal: false, hsv: (0., 1., 1.), pmodal: false, pname: String::new(), aexe: String::new(), apps: vec![], fg_exe: String::new(),
            kmodal: false, ksel: None, kmode: keyedit::KMode::None, kpend: vec![], msel: None, mdelay: 100, paused: false,
            emodal: false, eff: fxpanel::Eff::default(), fp_seen: 0, page: 0, sect: 0, snd: None, snd_poll: None, snd_key: None, snd_devs: vec![], snd_def: String::new(), snd_err: String::new() };
        s.load_bkeys();
        s.sound_sync(); // gespeicherte Geraeusch-Einstellung wiederherstellen
        input::start();
        std::thread::spawn(|| loop { // Ein-/Ausstecken erkennen: alle paar Sekunden nur die Geraeteliste vergleichen, nichts senden
            FINGERPRINT.store(kb::fingerprint(), std::sync::atomic::Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(2500));
        });
        appwatch::start();
        layout::set_kind(layout::kind_from(&s.set.layout));
        s.set_proto(Proto::Sino);
        s.connect();
        updater::cleanup();
        ensure_examples();
        s.refresh_scripts();
        s.smodal = std::env::args().any(|a| a == "scripts" || a == "mine"); // Debug: Dialog direkt oeffnen
        s.amine = std::env::args().any(|a| a == "mine");
        s.init_profiles();
        if let Some(n) = std::env::args().find_map(|a| a.strip_prefix("anim=").map(String::from)) { // Debug: Editor mit Skript oeffnen
            if let Some(p) = s.scripts.iter().find(|p| p.file_stem().is_some_and(|f| f.to_string_lossy() == n)).cloned() { s.editor_open(); s.editor_load_pub(&p); }
        }
        if std::env::args().any(|a| a == "page1") { s.page = 1; }
        if std::env::args().any(|a| a == "page2") { s.page = 2; }
        if std::env::args().any(|a| a == "page3") { s.page = 3; }
        if std::env::args().any(|a| a == "page5") { s.page = 5; }
        if std::env::args().any(|a| a == "repgo") { s.report_start(); }
        if std::env::args().any(|a| a == "g15") && s.g15.is_none() { s.g15 = Some(g15::G15::demo()); } // Debug: G15-Ansicht ohne Geraet (sendet nichts)
        if std::env::args().any(|a| a == "sect6") { s.open_sect(6); } // Debug-Tab direkt oeffnen
        if std::env::args().any(|a| a == "dbgrun") { s.dbg_run(); }
        if std::env::args().any(|a| a == "dbgkeys") { s.dbg_start_keys(false); }
        if std::env::args().any(|a| a == "sect1") { s.sect = 1; }
        if std::env::args().any(|a| a == "sect7") { s.open_sect(7); }
        if std::env::args().any(|a| a == "isy") { // Debug: ISY-Ansicht ohne angeschlossene ISY (sendet nichts), mit Regenbogen links
            s.kb = None; s.set_proto(Proto::Sino); s.page = 1; DEBUG_ISY.store(true, std::sync::atomic::Ordering::Relaxed);
            let ks: Vec<_> = s.layout.keys.iter().filter_map(|k| s.map.get(k.id).map(|&sl| (sl, k.x))).collect();
            for (sl, x) in ks { if x < 9. { s.colors[sl] = hsv(x / 9.); } }
            if std::env::args().any(|a| a == "led") { s.modal = true; s.sel = Some("<"); s.slot = s.free_slot(0, 0); }
        }
        if std::env::args().any(|a| a == "orn") { // Debug: Ornata-Ansicht ohne Geraet (sendet nichts), ganze Tastatur im Regenbogen
            s.kb = None; s.set_proto(Proto::Razer); s.page = 1; DEBUG_ORN.store(true, std::sync::atomic::Ordering::Relaxed);
            let ks: Vec<_> = s.layout.keys.iter().filter_map(|k| s.map.get(k.id).map(|&sl| (sl, k.x))).collect();
            for (sl, x) in ks { s.colors[sl] = hsv((x / 23.).fract()); }
        }
        if std::env::args().any(|a| a == "all") { let ks: Vec<_> = s.layout.keys.iter().filter_map(|k| s.map.get(k.id).map(|&sl| (sl, k.x))).collect(); for (sl, x) in ks { s.colors[sl] = hsv((x / 23.).fract()); } }
        if let Some(l) = std::env::args().find_map(|a| a.strip_prefix("look=").map(String::from)) { s.set.kb_look = l; } // Debug: weiss/schwarz erzwingen (nicht gespeichert)
        if let Some(n) = std::env::args().find_map(|a| a.strip_prefix("run=").map(String::from)) { // Debug/Autostart: run=<Skriptname>
            if let Some(p) = s.scripts.iter().find(|p| p.file_stem().is_some_and(|f| f.to_string_lossy() == n)).cloned() { s.start_script(&p); }
        }
        if std::env::args().any(|a| a == "profiles") { s.pmodal = true; s.apps = appwatch::running(); }
        if std::env::args().any(|a| a == "keysedit") { s.kmodal = true; }
        if std::env::args().any(|a| a == "effects") { s.emodal = true; }
        if std::env::args().any(|a| a == "genfake") { // Debug: Geraete ohne Lichtsteuerung vortaeuschen (sendet nichts)
            s.others.push(generic::GDev { key: (0x1234, 0x0001), name: "Beispiel Tastatur".into(), kind: generic::GKind::Kb, buttons: 0, wheel: false });
            s.others.push(generic::GDev { key: (0x1234, 0x0002), name: "Beispiel Maus".into(), kind: generic::GKind::Mouse, buttons: 7, wheel: true });
            if std::env::args().any(|a| a == "genmodel") { s.gmodels.insert("1234:0001".into(), generic::GModel { numpad: false, frow: true, arrows: true, iso: true }); } // nur im Speicher
        }
        if let Some(n) = std::env::args().find_map(|a| a.strip_prefix("gen=").and_then(|v| v.parse::<usize>().ok())) { if n < s.others.len() { s.gen_open(n); } } // Debug: Geraet ohne Lichtsteuerung
        if std::env::args().any(|a| a == "apick") { s.apick = 1; } // Debug: Effekt-Auswahl im Editor
        if std::env::args().any(|a| a == "picker") { s.cmodal = true; }
        if std::env::args().any(|a| a == "autoscan") { s.page = 1; s.modal = true; s.auto = Some((0, Instant::now() + Duration::from_secs(600))); }
        updater::start(&s.upd);
        updater::watch(&s.upd);
        s.modal = s.modal || std::env::args().any(|a| a == "--modal" || a == "modal"); // Debug: Dialog direkt oeffnen
        cx.spawn(async move |this, cx| loop { // Takt: Regenbogen, Auto-Scan-Timeout, Verbindungs-Check
            cx.background_executor().timer(Duration::from_millis(25)).await;
            if this.update(cx, |t, cx| t.tick(cx)).is_err() { break; }
        }).detach();
        s
    }

    // ---------- Geraete ----------
    fn file(&self, base: &str) -> String {
        let suffix = if self.proto.full_layout() && layout::kind() != layout::Kind::IsoDe { format!("_{}", layout::kind_id(layout::kind())) } else { String::new() };
        data_path(&format!("{base}_{}{suffix}.json", match self.proto { Proto::Razer => "razer", Proto::Logitech | Proto::LogiTkl => "logi", _ => "isy" }))
    }

    fn set_layout(&mut self, k: layout::Kind) {
        let colors = self.colors.clone();
        layout::set_kind(k);
        self.set.layout = layout::kind_id(k).to_string();
        self.save_settings();
        self.set_proto(self.proto);
        self.colors = colors;
        self.rebuild_input();
        self.push();
    }

    fn set_proto(&mut self, p: Proto) {
        self.proto = p;
        self.layout = layout::build(p);
        self.map = layout::defaults(p).into_iter().collect();
        self.colors = vec![[0; 3]; NLED];
        if let Some(o) = std::fs::read_to_string(self.file("map")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
            for k in &self.layout.keys {
                match o.get(k.id).and_then(|v| v.as_i64()) { Some(v) if v >= 0 => { self.map.insert(k.id, v as usize); } Some(_) => { self.map.remove(k.id); } None => {} }
            }
        }
        if !p.full_layout() { // ISY: fest hinterlegte Tasten, falls noch ohne LED und der Platz frei ist
            for &(id, s) in layout::FORCED {
                if let Some(k) = self.layout.keys.iter().find(|k| k.id == id) {
                    if !self.map.contains_key(k.id) && !self.map.values().any(|&v| v == s) { self.map.insert(k.id, s); }
                }
            }
        }
    }

    fn connect(&mut self) {
        self.kb = None;
        self.mouse = None;
        self.g15 = None;
        if self.gswap { self.layout = layout::build(self.proto); self.gswap = false; }
        let (cands, others, mut rep) = kb::scan();
        let (g15, grep) = g15::find();
        rep.push_str(&grep);
        let _ = std::fs::write(data_path("scan.txt"), &rep);
        // eine G15 hat kein RGB: sie laeuft neben der Tastatur als eigenes Geraet und taucht nicht als "nicht unterstuetzt" auf
        let others: Vec<generic::GDev> = others.into_iter().filter(|o| g15.is_none() || !(o.key.0 == 0x046D && (o.key.1 & 0xFFF0) == 0xC220)).collect();
        let best = |mouse: bool| cands.iter().filter(|c| c.model.is_some() && (c.proto == Proto::Mouse) == mouse)
            .max_by_key(|c| (c.strict, c.known, c.key.1 == 0x2C92)).map(Kb::open); // Kabel vor Dongle
        let mut msg = vec![];
        match best(false) {
            Some(Ok(k)) => { msg.push(format!("{} verbunden", k.name)); if k.proto != self.proto { self.set_proto(k.proto); } self.kb = Some(k); }
            Some(Err(e)) => msg.push(format!("Tastatur-Fehler: {e}")),
            None => msg.push(if others.iter().any(|o| o.kind == generic::GKind::Kb) { "Tastatur ohne Lichtsteuerung erkannt – Modell unter Home".into() } else { "keine Tastatur gefunden".into() }),
        }
        match best(true) { Some(Ok(k)) => { msg.push(format!("{} verbunden", k.name)); self.mouse = Some(k); } Some(Err(e)) => msg.push(format!("Maus-Fehler: {e}")), None => {} }
        if let Some(g) = g15 {
            msg.retain(|m| m != "keine Tastatur gefunden");
            msg.push(format!("{} verbunden (nur Beleuchtungsstufen, kein RGB)", g.name));
            self.g15 = Some(g);
        }
        let caps: Vec<serde_json::Value> = [self.kb.as_ref(), self.mouse.as_ref()].into_iter().flatten().map(|k| serde_json::json!({
            "name": k.name, "status": k.status, "leds": k.nled,
            "funktionen": k.proto.caps(k.status).iter().map(|c| serde_json::json!({ "name": c.0, "status": c.1, "hinweis": c.2 })).collect::<Vec<_>>() })).collect();
        let _ = std::fs::write(data_path("geraete.json"), serde_json::to_string_pretty(&caps).unwrap_or_default()); // Gerätefähigkeiten merken
        for c in &cands { let l = format!("Schnittstelle erkannt: {} ({:04X}:{:04X}, {:?}){}", c.name, c.key.0, c.key.1, c.proto, if c.model.is_some() { "" } else { " – antwortet nicht" }); self.dlog(debug::Cat::Schnittstelle, l); }
        for m in &msg { let m = m.clone(); self.dlog(debug::Cat::Geraet, m); }
        self.dbg.info.clear();
        for o in &others { let l = format!("Ohne Lichtsteuerung erkannt: {} ({:04X}:{:04X})", o.name, o.key.0, o.key.1); self.dlog(debug::Cat::Geraet, l); }
        self.cands = cands;
        self.others = others;
        if self.page == 4 { if self.gsel < self.others.len() { let i = self.gsel; let sect = self.sect; self.gen_open(i); self.sect = sect; } else { self.page = 0; } }
        self.status = msg.join("  ·  ");
        self.toast_src = self.status.clone(); // Verbindungsstand zeigt Home, keine Einblendung
        self.push();
    }

    fn open(&mut self, i: usize) {
        let c = &self.cands[i];
        match Kb::open(c) {
            Ok(k) if k.proto == Proto::Mouse => { self.mouse = Some(k); }
            Ok(k) => { self.kb = None; if k.proto != self.proto { self.set_proto(k.proto); } self.kb = Some(k); }
            Err(e) => { self.status = format!("Fehler: {e}"); return; }
        }
        self.push();
    }

    fn frame(&self) -> Vec<Rgb> {
        let mut f = vec![[0u8; 3]; NLED];
        if self.test { if self.slot < NLED { f[self.slot] = [255; 3]; } return f; }
        if let Some(c) = self.dbg_color() { for k in &self.layout.keys { if let Some(&s) = self.map.get(k.id) { f[s] = c; } } return f; } // Debug: Testfarbe
        if let Some((s, _)) = self.auto { if s < NLED { f[s] = [255; 3]; } return f; }
        if let Some(sc) = &self.script { // Skript hat Vorrang vor gemalten Farben
            let io = sc.io.borrow();
            for k in &self.layout.keys { if let Some(&s) = self.map.get(k.id) { f[s] = io.frame.get(k.id).copied().unwrap_or([0; 3]); } }
            self.lock_overlay(&mut f);
            return f;
        }
        for k in &self.layout.keys {
            if let Some(&s) = self.map.get(k.id) {
                f[s] = match self.rainbow { Some(t) => hsv((t + k.x / self.layout.w).fract()), None => self.colors[s] };
            }
        }
        self.lock_overlay(&mut f);
        f
    }

    /// Caps/Num: die Taste leuchtet in fester Farbe, solange die Feststellung aktiv ist (liegt ueber Farben und Animationen).
    fn lock_overlay(&self, f: &mut [Rgb]) {
        for (id, on, col) in [("capslock", self.set.lock_caps && self.locks.0, LOCK_CAPS), ("numlock", self.set.lock_num && self.locks.1, LOCK_NUM)] {
            if on { if let Some(&s) = self.map.get(id) { f[s] = col; } }
        }
    }

    fn push(&self) {
        // Test/Auto-Scan immer volle Helligkeit, damit die einzelne LED sichtbar bleibt
        let b = if self.test || self.auto.is_some() { 100 } else { self.dbg_bright().unwrap_or(self.bright) };
        let dim = |c: Rgb| -> Rgb { [(c[0] as u32 * b / 100) as u8, (c[1] as u32 * b / 100) as u8, (c[2] as u32 * b / 100) as u8] };
        if let Some(k) = &self.kb { k.set(&self.frame().into_iter().map(dim).collect::<Vec<_>>()); }
        if let Some(m) = &self.mouse { let mc = self.dbg_color().map(|c| [c, c]).unwrap_or_else(|| self.script.as_ref().map_or(self.mcolors, |s| s.io.borrow().mouse)); m.set(&[dim(mc[0]), dim(mc[1])]); }
    }

    fn key_color(&self, id: &str) -> Rgb {
        let f = self.map.get(id).map(|&s| self.frame()[s]);
        f.unwrap_or([0; 3])
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut dirty = self.script_tick();
        self.sound_tick();
        if self.set.lock_caps || self.set.lock_num { // nur dann lesen (billig: zwei Abfragen pro Takt)
            let l = keys::locks();
            if l != self.locks { self.locks = l; self.push(); dirty = true; }
        }
        if self.status != self.toast_src {
            self.toast_src = self.status.clone();
            self.toast = (!self.status.is_empty()).then(|| (self.status.clone(), Instant::now()));
            dirty = true;
        }
        if self.toast.as_ref().is_some_and(|(_, t0)| t0.elapsed() > Duration::from_secs(4)) { self.toast = None; dirty = true; }
        if let Some(t) = self.rainbow.as_mut() { *t = (*t + 0.002).fract(); self.push(); dirty = true; }
        if let Some((s, t0)) = self.auto { if t0.elapsed() > Duration::from_millis(3000) { self.auto_next(s); dirty = true; } }
        if self.kb.as_ref().is_some_and(|k| k.dead.load(std::sync::atomic::Ordering::Relaxed)) {
            self.kb = None; self.status = "Tastatur-Verbindung verloren – oben neu suchen".into(); dirty = true;
            self.dlog(debug::Cat::Geraet, "Verbindung getrennt: Tastatur");
        }
        if self.mouse.as_ref().is_some_and(|k| k.dead.load(std::sync::atomic::Ordering::Relaxed)) { self.mouse = None; dirty = true; self.dlog(debug::Cat::Geraet, "Verbindung getrennt: Maus"); }
        if let Some(g) = self.g15.as_mut() { dirty |= g.poll(); if g.dead { self.g15 = None; self.dlog(debug::Cat::Geraet, "Verbindung getrennt: G15"); } }
        dirty |= self.dbg_tick();
        dirty |= self.gen_tick();
        dirty |= self.report_tick();
        for e in input::drain() {
            self.bright = if e == input::UP { (self.bright + 10).min(100) } else { self.bright.saturating_sub(10).max(10) }; // per Taste nie ganz aus
            self.status = format!("Helligkeit {} %", self.bright);
            self.push(); dirty = true;
        }
        let fp = FINGERPRINT.load(std::sync::atomic::Ordering::Relaxed);
        if fp != 0 && fp != self.fp_seen && !self.modal && self.auto.is_none() {
            if self.fp_seen != 0 { self.connect(); dirty = true; }
            self.fp_seen = fp;
        }
        if let Some(exe) = appwatch::changed() { self.on_foreground(exe); dirty = true; }
        let u = self.upd.lock().unwrap().clone();
        if u != self.upd_seen {
            self.upd_seen = u.clone();
            dirty = true;
            match u {
                // nur melden, wenn der Nutzer die Pruefung selbst angestossen hat (Startpruefung bleibt still)
                updater::State::Failed(e) if self.status.starts_with("Suche") => self.status = format!("Update-Prüfung: {e}"),
                updater::State::UpToDate if self.status.starts_with("Suche") => self.status = format!("Version {} ist aktuell", updater::VERSION),
                updater::State::Ready(..) if std::env::var("RGB_STUDIO_AUTOUPDATE").is_ok() => self.install_update(cx),
                _ => {}
            }
        }
        if dirty { cx.notify(); }
    }

    // ---------- Lua-Skripte ----------
    fn refresh_scripts(&mut self) {
        let mut v: Vec<PathBuf> = std::fs::read_dir(scripts_dir()).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "lua")).collect()).unwrap_or_default();
        v.sort();
        self.scripts = v;
    }

    fn start_script(&mut self, path: &Path) {
        self.script = None;
        self.poller = None;
        let keys: Vec<(String, f32, f32)> = self.layout.keys.iter().filter(|k| k.join != 2 && self.map.contains_key(k.id))
            .map(|k| (k.id.to_string(), k.x + k.w / 2., k.y + k.h / 2.)).collect();
        let base: HashMap<String, Rgb> = self.layout.keys.iter().filter_map(|k| self.map.get(k.id).map(|&s| (k.id.to_string(), self.colors[s]))).collect();
        match script::Script::load(path, &keys, (self.layout.w, self.layout.h), base) {
            Ok(sc) => {
                sc.io.borrow_mut().mouse = self.mcolors;
                match sc.call("on_start", ()) {
                    Ok(_) => {
                        self.smsg = (String::new(), false); // "Läuft: …" steht schon oben im Animation-Tab
                        self.rainbow = None;
                        self.last_tick = Instant::now();
                        self.poller = Some(keys::Poller::start_with_mouse());
                        // Ersten Frame der Animation sofort berechnen: sonst wuerde zuerst der alte Grundzustand (die vorher gemalten
                        // Farben) an die Tastatur gehen und die neue Farbe spraenge kurz auf die vorige zurueck.
                        let _ = sc.call("on_tick", 0.0f64);
                        self.script = Some(sc);
                    }
                    Err(e) => self.smsg = (e, true),
                }
            }
            Err(e) => self.smsg = (e, true),
        }
        self.push();
    }

    fn stop_script(&mut self) {
        if self.script.take().is_some() { self.smsg = ("Skript gestoppt".into(), false); }
        self.poller = None;
        self.push();
    }

    fn script_tick(&mut self) -> bool {
        let Some(sc) = self.script.take() else { return false };
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64().min(0.25);
        self.last_tick = now;
        let mut err = None;
        if let Some(p) = &self.poller {
            for (k, down) in p.drain() {
                let r = if let Some(n) = keys::MOUSE_IDS.iter().position(|m| *m == k) {
                    sc.call(if down { "on_mouse_down" } else { "on_mouse_up" }, n + 1) // fehlt in aelteren Skripten: nichts passiert
                } else {
                    { let mut io = sc.io.borrow_mut(); if down { io.down.insert(k.clone()); } else { io.down.remove(&k); } }
                    sc.call(if down { "on_key_down" } else { "on_key_up" }, k)
                };
                if let Err(e) = r { err = Some(e); break; }
            }
        }
        if err.is_none() { if let Err(e) = sc.call("on_tick", dt) { err = Some(e); } }
        if let Some(line) = sc.io.borrow().log.last() { if !self.smsg.1 { self.smsg = (format!("print: {line}"), false); } }
        if let Some(e) = err {
            self.smsg = (format!("Skript gestoppt – {e}"), true);
            self.poller = None;
            self.push();
            return true;
        }
        let mut reload = None;
        if now.duration_since(self.last_check) > Duration::from_millis(500) {
            self.last_check = now;
            if sc.changed() { reload = Some(sc.path.clone()); }
        }
        self.script = Some(sc);
        match reload { Some(p) => self.start_script(&p), None => self.push() } // Hot-Reload nach dem Speichern
        true
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        let st = self.upd.lock().unwrap().clone();
        if let updater::State::Ready(_, path) = st {
            self.kb = None; self.mouse = None; self.g15 = None; // Geraete sauber schliessen, bevor die neue Instanz startet
            match updater::apply(&path) {
                Ok(_) => cx.quit(),
                Err(e) => { self.status = format!("Update fehlgeschlagen: {e}"); self.connect(); }
            }
        }
    }

    // ---------- Malen ----------
    // ---------- Helligkeits-Tasten ----------
    fn load_bkeys(&mut self) {
        let v: Option<Vec<Option<String>>> = std::fs::read_to_string(data_path("helligkeit_tasten.json")).ok().and_then(|s| serde_json::from_str(&s).ok());
        if let Some(v) = v { for i in 0..2 { if let Some(Some(id)) = v.get(i) { if !typing_key(id) { self.apply_bkey(i, Some(id.clone())); } } } }
    }
    fn apply_bkey(&mut self, which: usize, id: Option<String>) {
        input::bind(which, id.as_deref().and_then(keys::vk_of).unwrap_or(0));
        self.bkeys[which] = id;
    }
    fn bind_key(&mut self, id: &str) {
        let Some(which) = self.bsel.take() else { return };
        self.just_bound = true;
        if keys::vk_of(id).is_none() { self.status = "Diese Taste ist für Windows nicht erkennbar (z. B. Fn) – bitte eine andere wählen".into(); return; }
        if typing_key(id) { self.status = "Diese Taste brauchst du zum Schreiben oder Spielen – nimm z. B. Pause, Rollen, F-Tasten oder den Ziffernblock".into(); return; }
        let other = self.bkeys[1 - which].clone();
        if other.as_deref() == Some(id) { self.status = "Heller und dunkler brauchen verschiedene Tasten".into(); return; }
        self.apply_bkey(which, Some(id.to_string()));
        let _ = std::fs::write(data_path("helligkeit_tasten.json"), serde_json::to_string(&self.bkeys).unwrap());
        let label = self.layout.keys.iter().find(|k| k.id == id).map_or(id, |k| k.label);
        self.status = format!("{} per Taste „{label}“", if which == input::UP { "Heller" } else { "Dunkler" });
    }

    /// Klick auf eine Taste: faerben, oder bei einer Taste ohne LED-Slot direkt die LED-Suche fuer sie oeffnen.
    fn press(&mut self, id: &'static str) {
        if self.bsel.is_none() && !self.map.contains_key(id) && self.kb.is_some() {
            self.sel = Some(id); self.modal = true; self.auto = None;
            self.slot = self.free_slot(self.slot, 0); self.test = true; self.push();
            return;
        }
        self.paint(id, false);
    }

    /// Naechster LED-Slot ab `from` (dir: +1/-1, 0 = from selbst pruefen), der keiner anderen Taste gehoert.
    fn free_slot(&self, from: usize, dir: isize) -> usize {
        let n = self.kb.as_ref().map_or(NLED, |k| k.nled);
        let used: std::collections::HashSet<usize> = self.map.iter().filter(|(k, _)| Some(**k) != self.sel).map(|(_, &s)| s).collect();
        let mut s = from as isize;
        for i in 0..n as isize {
            if i > 0 || dir != 0 { s = (s + if dir == 0 { 1 } else { dir }).rem_euclid(n as isize); }
            if !used.contains(&(s as usize)) { return s as usize; }
        }
        from
    }

    fn paint(&mut self, id: &'static str, clear: bool) {
        if self.bsel.is_some() { if !clear { self.bind_key(id); } return; }
        if self.just_bound { return; } // Ziehen nach dem Zuweisen soll nicht malen
        if self.script.is_some() { return; } // waehrend ein Skript laeuft, faerbt das Skript
        let Some(&s) = self.map.get(id) else { return };
        let c = if clear { [0; 3] } else { self.cur };
        if self.colors[s] == c && self.rainbow.is_none() { return; }
        self.colors[s] = c;
        self.rainbow = None;
        self.push();
    }

    // ---------- LED-Check / Auto-Scan ----------
    fn assign(&mut self, id: &'static str, slot: usize) {
        self.map.retain(|_, v| *v != slot);
        self.map.insert(id, slot);
    }
    fn auto_next(&mut self, s: usize) {
        let n = self.kb.as_ref().map_or(NLED, |k| k.nled);
        if s + 1 >= n { self.auto = None; self.status = "Auto-Scan fertig – Zuordnung prüfen und speichern".into(); }
        else { self.auto = Some((s + 1, Instant::now())); self.slot = s + 1; }
        self.push();
    }
    fn save_map(&mut self) {
        let m: serde_json::Map<_, _> = self.layout.keys.iter()
            .map(|k| (k.id.to_string(), serde_json::Value::from(self.map.get(k.id).map_or(-1, |&v| v as i64)))).collect();
        self.status = match std::fs::write(self.file("map"), serde_json::Value::Object(m).to_string()) {
            Ok(_) => format!("Zuordnung gespeichert ({})", self.file("map")), Err(e) => format!("Fehler: {e}") };
    }
    fn auto_key(&mut self, id: &str) {
        let found = self.layout.keys.iter().find(|k| k.id == id).map(|k| (k.id, k.label));
        self.last_key = (found.map_or(id.to_string(), |k| k.1.to_string()), found.is_some());
        let Some((k, _)) = found else { return };
        match self.auto {
            Some((s, _)) => { self.assign(k, s); self.auto_next(s); }
            // ohne Auto-Scan: gedrueckte Taste im Diagramm auswaehlen (zeigt, dass sie erkannt wird)
            None if self.modal => { self.sel = Some(k); if let Some(&s) = self.map.get(k) { self.slot = s; if self.test { self.push(); } } }
            None => {}
        }
    }
    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if let Some(p) = std::env::var_os("MK_KEYLOG") { // Diagnose: empfangene Tasten protokollieren
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "key={:?} char={:?} auto={:?}", ev.keystroke.key, ev.keystroke.key_char, self.auto.map(|a| a.0)); }
        }
        if self.field_key(ev) { cx.notify(); return; }
        if self.auto.is_none() && !self.modal { return; }
        let ks = &ev.keystroke;
        let mut id = ks.key.to_lowercase();
        if id == "space" || id == " " { id = "space".into(); }
        if id == "printscreen" || id == "sysrq" { id = "printscreen".into(); }
        self.auto_key(&id);
        cx.notify();
    }
    fn on_mods(&mut self, ev: &ModifiersChangedEvent, cx: &mut Context<Self>) {
        let (old, new) = (self.mods, ev.modifiers);
        self.mods = new;
        if self.auto.is_none() && !self.modal { return; }
        let pick = |a: &'static str, b: &'static str, this: &Self| if this.map.get(a).is_some_and(|&s| Some(s) == this.auto.map(|x| x.0)) || !this.map.contains_key(a) { a } else { b };
        if new.control && new.alt && !(old.control && old.alt) { self.auto_key("ralt"); } // AltGr = Strg + Alt
        else if new.shift && !old.shift { let id = pick("lshift", "rshift", self); self.auto_key(id); }
        else if new.control && !old.control { let id = pick("lctrl", "rctrl", self); self.auto_key(id); }
        else if new.alt && !old.alt { self.auto_key("lalt"); }
        else if new.platform && !old.platform { self.auto_key("lwin"); }
        cx.notify();
    }

    // ---------- UI-Bausteine ----------
    fn btn(&self, id: impl Into<ElementId>, label: &str, primary: bool) -> Stateful<Div> {
        div().id(id).px_3().py_1().rounded_md().border_1().flex().items_center().gap_2().border_color(rgb(if primary { ACCENT } else { LINE }))
            .bg(rgb(if primary { ACCENT } else { PANEL2 })).text_size(sp(13.)).text_color(rgb(if primary { 0xffffff } else { TEXT })).cursor_pointer()
            .hover(|s| s.bg(rgb(if primary { 0x2459d6 } else { 0x252a33 }))).child(label.to_string())
    }

    fn key_label(&self, id: &str) -> String { self.layout.keys.iter().find(|k| k.id == id).map_or(id.to_string(), |k| k.label.to_string()) }

    fn keyboard(&self, cx: &mut Context<Self>, u: f32, modal: bool) -> Div {
        let lay = &self.layout;
        let mut d = div().relative().w(sp(lay.w * u)).h(sp(lay.h * u));
        for (i, k) in lay.keys.iter().enumerate() {
            let id = k.id;
            let slot = self.map.get(id).copied();
            let c = self.key_color(id);
            let on = lum(c) > 0 || c != [0, 0, 0];
            let selected = modal && self.sel == Some(id);
            let light = self.proto == Proto::Sino; // ISY: helle Tastatur
            let (face, edge, text, glow) = if modal { (if on { fill(c) } else { rgb(PANEL2) }, if slot.is_none() { 0x4a3a30 } else { LINE }, if on && lum(c) > 120 { rgb(0x111111) } else { rgb(TEXT) }, None) }
                else if light { (if on { mixc(c, [245, 245, 248], 0.30) } else { rgb(0xf1f1f4) }, if on { rgb_u(c) } else { 0xd0d0d6 }, rgb(0x3a3a42), on.then_some(c)) }
                else { (if on { mixc(c, [17, 17, 17], 0.20) } else { rgb(0x181818) }, if on { rgb_u(c) } else { 0x2e2e2e }, if on { mixc(c, [255, 255, 255], 0.55) } else { rgb(0xa8a8a8) }, on.then_some(c)) };
            let tcol = if modal { if on { text } else { rgb(MUTED) } } else { text };
            let mut e = div().id(("key", i + if modal { 1000 } else { 0 })).absolute().left(sp(k.x * u)).top(sp(k.y * u - if k.join == 2 { 1. } else { 0. }))
                .w(sp(k.w * u - 3. - if k.join == 2 { 1. } else { 0. })).h(sp(k.h * u - 3. + if k.join == 1 { 3. } else if k.join == 2 { 1. } else { 0. })).rounded(sp(5.)).border_1()
                .when(k.join == 1, |d| d.border_b_0().rounded_br_none()).when(k.join == 2, |d| d.border_t_0().rounded_tl_none().rounded_tr_none())
                .border_color(rgb(if selected { ACCENT } else if slot.is_none() && !modal { 0x6a4a30 } else { edge }))
                .bg(face).flex().flex_col().items_center().justify_center()
                .text_size(sp(if k.label.chars().count() > 4 { if modal { 8.5 } else { 10. } } else if modal { 11. } else { 12. })).text_color(tcol).cursor_pointer()
                .when(selected, |d| d.border_2())
                .child(key_face(k, if modal { 11. } else { 13. }, tcol));
            if modal {
                if let (Some(s), false) = (slot, k.label.is_empty()) { e = e.child(div().text_size(sp(8.)).opacity(0.7).child(format!("{s}"))); }
                e = e.on_click(cx.listener(move |t, _, _, cx| {
                    // Auto-Scan: Klick auf die leuchtende Taste weist den aktuellen Slot zu (falls Windows die Taste nicht meldet)
                    if let Some((s, _)) = t.auto { t.assign(id, s); t.last_key = (format!("{} (angeklickt)", t.key_label(id)), true); t.auto_next(s); cx.notify(); return; }
                    t.sel = Some(id); if let Some(&s) = t.map.get(id) { t.slot = s; if t.test { t.push(); } } cx.notify(); }));
            } else {
                e = e.on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.just_bound = false; t.press(id); cx.notify(); }))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.paint(id, true); cx.notify(); }))
                    .on_mouse_move(cx.listener(move |t, ev: &MouseMoveEvent, _, cx| {
                        match ev.pressed_button { Some(MouseButton::Left) => t.paint(id, false), Some(MouseButton::Right) => t.paint(id, true), _ => return }
                        cx.notify();
                    }));
            }
            if let (Some(g), 0) = (glow, k.join) { // Leuchtschein hinter der Taste (ohne Schatten-Effekt, der am Rand Artefakte zeigt)
                let mut h: Hsla = fill(g).into(); h.a = 0.32;
                d = d.child(div().absolute().left(sp(k.x * u - 3.)).top(sp(k.y * u - 3.)).w(sp(k.w * u + 3.)).h(sp(k.h * u + 3.)).rounded(sp(8.)).bg(h));
            }
            d = d.child(e);
            if k.join == 1 { // unteren Rand des ueberstehenden Teils der L-Taste nachziehen
                if let Some(b) = lay.keys.iter().find(|b| b.id == id && b.join == 2) {
                    d = d.child(div().absolute().left(sp(k.x * u + 5.)).top(sp((k.y + k.h) * u - 1.)).w(sp((b.x - k.x) * u - 5.)).h(sp(1.))
                        .bg(rgb(if selected { ACCENT } else if slot.is_none() { 0x4a3a30 } else { LINE })));
                }
            }
        }
        d
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let ok = self.kb.is_some() || self.mouse.is_some() || self.g15.is_some();
        let mut names: Vec<String> = [self.kb.as_ref(), self.mouse.as_ref()].into_iter().flatten().map(|k| k.name.clone()).collect();
        if let Some(g) = &self.g15 { names.push(g.name.to_string()); }
        let label = if names.is_empty() { "Kein Gerät".to_string() } else { names.join(" + ") };
        let wc = |id: &'static str, glyph: &'static str, area: WindowControlArea, hot: u32| {
            div().id(id).w(sp(46.)).h_full().flex().items_center().justify_center()
                .hover(move |s| s.bg(rgb(hot))).window_control_area(area).child(icon(glyph, 14., TEXT))
        };
        div().flex().items_center().h(sp(52.)).pl_5().border_b_1().border_color(rgb(LINE))
            .child(div().h_full().flex().items_center().pr_3().window_control_area(WindowControlArea::Drag)
                .child(div().text_size(sp(17.)).font_weight(FontWeight::BOLD).child("Magic Keys")))
            .child(div().id("tabhome").h_full().px_3().flex().items_center().cursor_pointer().text_size(sp(14.)).text_color(rgb(if self.page == 0 { 0xffffff } else { MUTED }))
                    .border_b_2().border_color(rgb(if self.page == 0 { 0xffffff } else { BG })).hover(|s| s.text_color(rgb(0xffffff))).child("Home")
                    .on_click(cx.listener(|t, _, _, cx| { t.go_home(); cx.notify(); })))
            .child(div().h_full().flex_1().window_control_area(WindowControlArea::Drag))
            .child(div().flex().items_center().gap_3().pr_3()
                .child(div().flex().items_center().gap_1()
                    .child(div().size(sp(8.)).rounded_full().bg(rgb(if ok { OK } else { WARN })))
                    .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(if ok { "USB verbunden" } else { "USB getrennt" })))
                .child(self.btn("menu", &label, false).child(icon("icons/chevron.svg", 12., MUTED)).on_click(cx.listener(|t, _, _, cx| { t.menu = !t.menu; cx.notify(); })))
                .child(self.btn("scan", "Scannen", true).on_click(cx.listener(|t, _, _, cx| { t.connect(); t.menu = false; cx.notify(); }))))
            .child(div().flex().h_full()
                .child(wc("wmin", "icons/minimize.svg", WindowControlArea::Min, 0x2e2e2e))
                .child(wc("wmax", "icons/maximize.svg", WindowControlArea::Max, 0x2e2e2e))
                .child(wc("wcls", "icons/close.svg", WindowControlArea::Close, 0xc42b1c)))
    }

    fn update_banner(&self, cx: &mut Context<Self>) -> Div {
        let (text, ready) = match &self.upd_seen {
            updater::State::Downloading(v) => (format!("Update {v} wird geladen …"), false),
            updater::State::Ready(v, _) => (format!("Update {v} ist bereit (aktuell {})", updater::VERSION), true),
            _ => return div(),
        };
        div().flex().items_center().justify_between().px_5().py_2().bg(rgb(0x14233f)).border_b_1().border_color(rgb(LINE))
            .child(div().text_size(sp(13.)).child(text))
            .when(ready, |d| d.child(self.btn("upd", "Jetzt neu starten & aktualisieren", true).on_click(cx.listener(|t, _, _, cx| t.install_update(cx)))))
    }

    fn menu_panel(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().absolute().top(sp(54.)).right(sp(20.)).w(sp(430.)).p_1().rounded_lg().bg(rgb(PANEL)).border_1()
            .border_color(rgb(LINE)).shadow_lg().flex().flex_col().occlude();
        let active: Vec<String> = [self.kb.as_ref(), self.mouse.as_ref()].into_iter().flatten().map(|k| k.name.clone()).collect();
        for (i, c) in self.cands.iter().enumerate() {
            let on = active.contains(&c.name);
            let usable = c.model.is_some();
            let note = if !usable { "  (antwortet nicht)" } else if !c.strict { "  (abweichende Firmware)" } else { "" };
            let kind = if c.proto == Proto::Mouse { "Maus" } else { "Tastatur" };
            list = list.child(div().id(("dev", i)).flex().items_center().gap_2().px_3().py_2().rounded_md().text_size(sp(13.))
                .text_color(rgb(if usable { TEXT } else { MUTED })).when(usable, |d| d.cursor_pointer().hover(|s| s.bg(rgb(PANEL2))))
                .child(div().w(sp(16.)).text_color(rgb(OK)).child(if on { "✓" } else { "" }))
                .child(div().flex_1().child(format!("{}{note}", c.name)))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("{kind} · {}", c.status)))
                .on_click(cx.listener(move |t, _, _, cx| { if t.cands[i].model.is_some() { t.open(i); t.menu = false; cx.notify(); } })));
        }
        for (i, o) in self.others.iter().enumerate() {
            let kind = if o.kind == generic::GKind::Mouse { "Maus" } else { "Tastatur" };
            list = list.child(div().id(("gdev", i)).flex().items_center().gap_2().px_3().py_2().rounded_md().text_size(sp(13.)).cursor_pointer().hover(|s| s.bg(rgb(PANEL2)))
                .child(div().w(sp(16.)))
                .child(div().flex_1().child(o.name.clone()))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("{kind} · ohne Lichtsteuerung")))
                .on_click(cx.listener(move |t, _, _, cx| { t.gen_open(i); cx.notify(); })));
        }
        list = list.child(div().h(sp(1.)).my_1().bg(rgb(LINE)));
        for k in [self.kb.as_ref(), self.mouse.as_ref()].into_iter().flatten() {
            list = list.child(div().px_3().pt_1().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("Fähigkeiten – {}", k.name)));
            for (f, st, note) in k.proto.caps(k.status) {
                let col = match st { "Unterstützt" => OK, "Nicht unterstützt" => WARN, _ => MUTED };
                list = list.child(div().flex().items_center().gap_2().px_3().text_size(sp(12.))
                    .child(div().w(sp(150.)).child(f)).child(div().w(sp(120.)).text_color(rgb(col)).child(st)).child(div().flex_1().text_size(sp(10.)).text_color(rgb(MUTED)).child(note)));
            }
        }
        if let Some(g) = &self.g15 {
            list = list.child(div().px_3().pt_1().text_size(sp(11.)).text_color(rgb(MUTED)).child(format!("Fähigkeiten – {} (verbunden)", g.name)));
            for (f, st, note) in g.caps() {
                let col = match st { "Unterstützt" => OK, "Nicht unterstützt" => WARN, _ => MUTED };
                list = list.child(div().flex().items_center().gap_2().px_3().text_size(sp(12.))
                    .child(div().w(sp(150.)).child(f)).child(div().w(sp(120.)).text_color(rgb(col)).child(st)).child(div().flex_1().text_size(sp(10.)).text_color(rgb(MUTED)).child(note)));
            }
        }
        list.child(div().h(sp(1.)).my_1().bg(rgb(LINE)))
            .child(div().id("report").px_3().py_2().rounded_md().text_size(sp(13.)).cursor_pointer().hover(|s| s.bg(rgb(PANEL2))).child("Gerät melden …")
                .on_click(cx.listener(|t, _, _, cx| { t.page = 5; t.menu = false; cx.notify(); })))
            .child(div().id("recheck").px_3().py_2().rounded_md().text_size(sp(13.)).cursor_pointer().hover(|s| s.bg(rgb(PANEL2)))
                .child(format!("Nach Updates suchen (v{})", updater::VERSION))
                .on_click(cx.listener(|t, _, _, cx| { t.menu = false; t.status = "Suche nach Updates …".into(); updater::start(&t.upd); cx.notify(); })))
            .child(div().id("rescan").px_3().py_2().rounded_md().text_size(sp(13.)).cursor_pointer().hover(|s| s.bg(rgb(PANEL2))).child("Neu suchen")
                .on_click(cx.listener(|t, _, _, cx| { t.connect(); t.menu = false; cx.notify(); })))
    }

    fn controls(&self, cx: &mut Context<Self>, mouse: bool) -> Div {
        let card = |title: &str, sub: &str| -> Div {
            ui_card().when(!mouse, |c| c.flex_1())
                .child(div().flex().flex_col().gap_1()
                    .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                    .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(sub.to_string())))
        };
        let mut sw = div().flex().flex_wrap().gap_1().w(sp(232.));
        for (i, p) in PALETTE.iter().enumerate() {
            let c = *p;
            sw = sw.child(div().id(("sw", i)).size(sp(26.)).rounded_md().bg(rgb(c)).border_1()
                .border_color(rgb(if hex(c) == self.cur { 0xffffff } else { LINE })).cursor_pointer()
                .on_click(cx.listener(move |t, _, _, cx| { t.cur = hex(c); cx.notify(); })));
        }
        div().flex().flex_wrap().items_stretch().w_full().gap_4()
            .child(card("Farbe", "Farbe wählen, dann Tasten im Diagramm anklicken").child(div().flex().items_center().gap_4()
                .child(div().id("curbox").size(sp(54.)).rounded_lg().bg(fill(self.cur)).border_1().border_color(rgb(LINE)).cursor_pointer().flex().items_end().justify_center().pb_1()
                    .text_size(sp(9.)).text_color(rgb(if lum(self.cur) > 120 { 0x111111 } else { 0xffffff })).child("Farbwähler")
                    .on_click(cx.listener(|t, _, _, cx| { t.hsv = pickers::rgb_to_hsv(t.cur); t.cmodal = true; cx.notify(); })))
                .child(sw)
                ))
            .when(!mouse, |d| d.child(card("Helligkeit", "Dimmt alle Tasten gleichmäßig").child(div().flex().flex_col().gap_2().text_size(sp(12.)).text_color(rgb(MUTED))
                .child(div().flex().items_center().gap_2()
                    .child(div().w(sp(62.)).child("Helligkeit"))
                    .child(self.btn("brm", "−", false).on_click(cx.listener(|t, _, _, cx| { t.bright = t.bright.saturating_sub(10); t.push(); cx.notify(); })))
                    .child(div().w(sp(70.)).h(sp(8.)).rounded_full().bg(rgb(LINE)).child(div().h_full().rounded_full().w(sp(70. * self.bright as f32 / 100.)).bg(rgb(ACCENT))))
                    .child(self.btn("brp", "+", false).on_click(cx.listener(|t, _, _, cx| { t.bright = (t.bright + 10).min(100); t.push(); cx.notify(); })))
                    .child(div().w(sp(36.)).child(format!("{} %", self.bright))))
                .child(div().flex().gap_1()
                    .child(self.btn("bdn", &match (self.bsel, &self.bkeys[0]) { (Some(0), _) => "Taste anklicken …".to_string(), (_, Some(k)) => format!("Dunkler: {}", self.key_label(k)), _ => "Dunkler: Taste wählen".into() }, self.bsel == Some(0))
                        .on_click(cx.listener(|t, _, _, cx| { t.bsel = if t.bsel == Some(0) { None } else { Some(0) }; cx.notify(); })))
                    .child(self.btn("bup", &match (self.bsel, &self.bkeys[1]) { (Some(1), _) => "Taste anklicken …".to_string(), (_, Some(k)) => format!("Heller: {}", self.key_label(k)), _ => "Heller: Taste wählen".into() }, self.bsel == Some(1))
                        .on_click(cx.listener(|t, _, _, cx| { t.bsel = if t.bsel == Some(1) { None } else { Some(1) }; cx.notify(); }))))
                .child(div().w(sp(250.)).text_size(sp(11.)).text_color(rgb(MUTED)).child("Helligkeit per Taste: Button klicken, dann die Taste im Diagramm anklicken. Skaliert nur die gesendeten Farben.")))))
            .when(!mouse, |d| d.child(card("Schnellzonen", "Färbt eine Tastengruppe mit der gewählten Farbe").child({
                let mut g = div().flex().flex_wrap().gap_2().w(sp(300.));
                for (i, z) in pages::ZONES.iter().enumerate() {
                    let z: &'static str = z;
                    g = g.child(self.btn(("zone", i), z, false).on_click(cx.listener(move |t, _, _, cx| { t.zone_paint(z); cx.notify(); })));
                }
                g = g.child(self.btn("clear", "Alle aus", false).on_click(cx.listener(|t, _, _, cx| { t.rainbow = None; t.colors = vec![[0; 3]; NLED]; t.mcolors = [[0; 3]; 2]; t.push(); cx.notify(); })))
                    .child(self.btn("rb", if self.rainbow.is_some() { "Regenbogen aus" } else { "Regenbogen" }, self.rainbow.is_some())
                        .on_click(cx.listener(|t, _, _, cx| { t.rainbow = if t.rainbow.is_some() { None } else { Some(0.) }; t.push(); cx.notify(); })))
                    .child(self.btn("save", "Profil speichern", false).on_click(cx.listener(|t, _, _, cx| { t.save_active(); t.status = format!("Profil „{}“ gespeichert", t.set.active); cx.notify(); })));
                g
            })))
    }

    fn mouse_card(&self, cx: &mut Context<Self>) -> Div {
        let cols = self.script.as_ref().map_or(self.mcolors, |s| s.io.borrow().mouse);
        let zone = |id: &'static str, i: usize, cx: &mut Context<Self>| {
            div().id(id).size_full().rounded_full().bg(fill(cols[i])).cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.mcolors[i] = t.cur; t.push(); cx.notify(); }))
                .on_mouse_down(MouseButton::Right, cx.listener(move |t, _: &MouseDownEvent, _, cx| { t.mcolors[i] = [0; 3]; t.push(); cx.notify(); }))
                .into_any_element()
        };
        let body = if self.mouse.is_some() {
            div().flex().flex_col().gap_3().items_center()
                .child(self.mouse_model(1.15, 5, true, Some(zone("z0", 0, cx)), Some(zone("z1", 1, cx))))
                .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).text_center().child("Mausrad und Logo anklicken färbt · Rechtsklick löscht"))
                .child(self.btn("mboth", "Beide färben", false).on_click(cx.listener(|t, _, _, cx| { t.mcolors = [t.cur; 2]; t.push(); cx.notify(); })))
        } else { div().text_size(sp(12.)).text_color(rgb(MUTED)).child("Keine Maus verbunden") };
        ui_card().w(sp(230.))
            .child(div().text_size(sp(13.)).font_weight(FontWeight::SEMIBOLD).child(self.mouse.as_ref().map_or("Maus".to_string(), |m| m.name.clone())))
            .child(body)
    }

    fn is_builtin(p: &Path) -> bool { p.file_name().is_some_and(|n| EXAMPLES.iter().any(|(e, _)| n.to_string_lossy() == *e)) }

    /// Eigene Animation umbenennen (Enter im Namensfeld oder "Übernehmen").
    pub(crate) fn rename_commit(&mut self) {
        let Some(old) = self.rname.take() else { return };
        let name: String = self.ftext.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect::<String>().replace(' ', "_");
        if name.is_empty() { self.smsg = ("Name darf nicht leer sein".into(), true); return; }
        let new = old.with_file_name(format!("{name}.lua"));
        if new == old { return; }
        if new.exists() || Self::is_builtin(&new) { self.smsg = (format!("„{}“ gibt es schon", name.replace('_', " ")), true); return; }
        match std::fs::rename(&old, &new) {
            Ok(_) => {
                let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if self.aname == stem(&old) { self.aname = stem(&new); }
                if self.script.as_ref().is_some_and(|s| s.path == old) { self.start_script(&new); }
                self.smsg = (format!("Umbenannt in „{}“", pages::preset_name(&new)), false);
            }
            Err(e) => self.smsg = (format!("Umbenennen fehlgeschlagen: {e}"), true),
        }
        self.refresh_scripts();
    }

    fn delete_anim(&mut self, p: &Path) {
        if self.script.as_ref().is_some_and(|s| s.path == p) { self.stop_script(); }
        match std::fs::remove_file(p) {
            Ok(_) => {
                if p.file_stem().is_some_and(|s| s.to_string_lossy() == self.aname) { self.aname.clear(); }
                self.smsg = (format!("„{}“ gelöscht", pages::preset_name(p)), false);
            }
            Err(e) => self.smsg = (format!("Löschen fehlgeschlagen: {e}"), true),
        }
        self.sdel = None;
        self.refresh_scripts();
    }

    /// Animation Library (mitgelieferte Animationen) bzw. "Meine Animationen" (eigene Dateien im Animations-Ordner).
    fn scripts_panel(&self, cx: &mut Context<Self>, mine: bool) -> Div {
        let items: Vec<&PathBuf> = self.scripts.iter().filter(|p| Self::is_builtin(p) != mine).collect();
        let mut list = div().grid().grid_cols(if items.len() > 4 && !mine { 2 } else { 1 }).gap_2();
        for (i, p) in items.iter().enumerate() {
            let p: &PathBuf = p;
            let src = std::fs::read_to_string(p).unwrap_or_default();
            let visual = src.contains("local LAYERS");
            let desc = src.lines().next().and_then(|l| l.strip_prefix("--")).map(|l| l.trim().to_string()).unwrap_or_default();
            let desc = desc.split_once(": ").map_or(desc.clone(), |(_, d)| d.to_string());
            let desc = if desc.starts_with("Mit dem Animations-Editor") { "Im Editor erstellt".to_string() } else { desc };
            let running = self.script.as_ref().is_some_and(|s| s.path == *p);
            let (p1, p2, p3) = (p.clone(), p.clone(), p.clone());
            let mut btns = div().flex().flex_wrap().justify_end().gap_2()
                .child(self.btn(("srun", i), if running { "Stopp" } else { "Abspielen" }, !running).on_click(cx.listener(move |t, _, _, cx| {
                    if running { t.stop_script(); } else { t.start_script(&p2); } cx.notify(); })));
            if visual {
                btns = btns.child(self.btn(("sedit", i), if mine { "Bearbeiten" } else { "Als Kopie bearbeiten" }, false).on_click(cx.listener(move |t, _, _, cx| {
                    t.set_anim_sub(3); t.editor_load_pub(&p1); cx.notify(); })));
            }
            if mine {
                let (pr, pd, pdel) = (p.clone(), p.clone(), p.clone());
                let renaming = self.rname.as_ref() == Some(p);
                let confirm = self.sdel.as_ref() == Some(p);
                btns = btns.child(self.btn(("scode", i), "Code öffnen", false).on_click(cx.listener(move |_, _, _, _| {
                        spawn_hidden("notepad.exe", &[&p3.to_string_lossy()]); })))
                    .child(self.btn(("sren", i), "Umbenennen", renaming).on_click(cx.listener(move |t, _, window, cx| {
                        t.rname = Some(pr.clone()); t.sdel = None; t.fid = Some("rname"); t.ftext = pages::preset_name(&pr); window.focus(&t.focus, cx); cx.notify(); })))
                    .child(if confirm {
                        self.btn(("sdel", i), "Wirklich löschen?", false).bg(rgb(0x5a2620)).border_color(rgb(WARN))
                            .on_click(cx.listener(move |t, _, _, cx| { t.delete_anim(&pdel); cx.notify(); }))
                    } else {
                        self.btn(("sdel", i), "Löschen", false).on_click(cx.listener(move |t, _, _, cx| { t.sdel = Some(pd.clone()); t.rname = None; cx.notify(); }))
                    });
            } else if !visual {
                btns = btns.child(self.btn(("scode", i), "Code öffnen", false).on_click(cx.listener(move |_, _, _, _| {
                    spawn_hidden("notepad.exe", &[&p3.to_string_lossy()]); })));
            }
            let name_el = if mine && self.rname.as_ref() == Some(p) {
                div().flex().items_center().gap_2().child(self.field(cx, "rname", &pages::preset_name(p), "Neuer Name", 220.))
                    .child(self.btn(("sok", i), "Übernehmen", true).on_click(cx.listener(|t, _, _, cx| { t.fid = None; t.rename_commit(); cx.notify(); })))
            } else { div().text_size(sp(13.)).child(pages::preset_name(p)) };
            list = list.child(div().flex().items_center().justify_between().gap_3().px_3().py_2().rounded_md().bg(rgb(PANEL2)).border_1()
                .border_color(rgb(if running { OK } else { LINE }))
                .child(div().flex().items_center().gap_3().min_w_0().flex_1()
                    .child(div().size(sp(8.)).flex_none().rounded_full().bg(rgb(if running { OK } else { LINE })))
                    .child(div().flex().flex_col().min_w_0()
                        .child(name_el)
                        .child(div().text_size(sp(11.)).text_color(rgb(MUTED)).child(if visual { desc } else { format!("{desc} · nur als Code bearbeitbar") }))))
                .child(btns));
        }
        if items.is_empty() {
            list = list.child(div().text_size(sp(13.)).text_color(rgb(MUTED)).child(if mine {
                "Noch keine eigenen Animationen. Im Editor bauen oder eine Library-Animation „Als Kopie bearbeiten“ – gespeichert landet sie hier."
            } else { "Die Library ist leer. „Library wiederherstellen“ legt die mitgelieferten Animationen wieder an." }));
        }
        let mut head = div().flex().flex_wrap().gap_2()
            .child(self.btn("sstop", "Animation stoppen", false).on_click(cx.listener(|t, _, _, cx| { t.stop_script(); cx.notify(); })));
        head = if mine {
            head.child(self.btn("sfolder", "Ordner öffnen", false).on_click(cx.listener(|_, _, _, _| { spawn_hidden("explorer.exe", &[&scripts_dir().to_string_lossy()]); })))
                .child(self.btn("snew", "+ Neue Animation", true).on_click(cx.listener(|t, _, _, cx| {
                    t.alayers = vec![anim::Layer::new("wave")]; t.asel = 0; t.aname.clear(); t.set_anim_sub(3); cx.notify(); })))
        } else {
            head.child(self.btn("sreload", "Library wiederherstellen", false).on_click(cx.listener(|t, _, _, cx| { ensure_examples(); t.refresh_scripts(); cx.notify(); })))
        };
        let panel = ui_card()
            .child(div().flex().flex_wrap().items_center().justify_between().gap_2()
                .child(div().text_size(sp(14.)).font_weight(FontWeight::SEMIBOLD).child(if mine { "Meine Animationen" } else { "Animation Library" }))
                .child(head))
            .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child(if mine {
                "Deine gespeicherten Animationen. „Code öffnen“ zeigt das Lua-Skript im Editor von Windows – Änderungen dort gelten beim nächsten Abspielen."
            } else {
                "Mitgelieferte Animationen. „Als Kopie bearbeiten“ öffnet sie im Editor – ohne Code; gespeichert wird die Kopie unter „Meine Animationen“. Animationen reagieren auch auf Tastendrücke in anderen Fenstern, solange Magic Keys läuft."
            }))
            .when(!self.smsg.0.is_empty(), |d| d.child(div().text_size(sp(12.)).text_color(rgb(if self.smsg.1 { WARN } else { OK })).child(self.smsg.0.clone())))
            .child(list);
        self.host(panel)
    }

    fn modal_panel(&self, cx: &mut Context<Self>) -> Div {
        let n = self.kb.as_ref().map_or(NLED, |k| k.nled);
        let sel_label = self.sel.and_then(|id| self.layout.keys.iter().find(|k| k.id == id)).map_or("–", |k| k.label);
        let progress = self.auto.map(|(s, _)| format!("Auto-Scan: LED {} von {n} leuchtet – drücke diese Taste oder klicke sie im Diagramm an (3 s warten = überspringen)", s + 1));
        let panel = div().w(sp(self.layout.w * UM + 60.)).min_w(sp(640.)).p_5().rounded_xl().bg(rgb(PANEL)).border_1().border_color(rgb(LINE))
            .flex().flex_col().gap_4().occlude()
            .child(div().flex().justify_between().items_center()
                .child(div().text_size(sp(19.)).font_weight(FontWeight::BOLD).child("LED-Positionen prüfen"))
                .child(self.btn("mclose", "✕", false).on_click(cx.listener(|t, _, _, cx| { t.modal = false; t.test = false; t.auto = None; t.push(); cx.notify(); }))))
            .when(self.sel.is_some_and(|id| !self.map.contains_key(id)), |d| d.child(div().p_3().rounded_lg().bg(rgb(0x1d2a1f)).border_1().border_color(rgb(OK)).text_size(sp(13.))
                .child(format!("„{sel_label}“ hat noch keine LED. Auf die Tastatur schauen und „Nächster Slot“ klicken, bis diese Taste leuchtet – dann „Taste zuweisen“. Leuchtet sie bei keinem freien Slot, „Nur freie: aus“ schalten: ihre LED ist dann gerade einer anderen Taste zugeordnet."))))
            .child(div().text_size(sp(13.)).text_color(rgb(MUTED)).child("Taste im Diagramm wählen, dann einen LED-Slot testen. Leuchtet die falsche Taste, Slot ändern und zuweisen. Oder „Auto-Scan“: die leuchtende Taste einfach drücken."))
            .child(div().p_4().rounded_lg().bg(rgb(BG)).border_1().border_color(rgb(LINE)).child(self.keyboard(cx, UM, true)))
            .child(div().flex().flex_wrap().items_center().justify_between().gap_3()
                .child(div().flex().flex_col().gap_1()
                    .child(div().text_size(sp(13.)).whitespace_nowrap().child(format!("Gewählte Taste: {sel_label}")))
                    .child(div().text_size(sp(11.)).whitespace_nowrap().text_color(rgb(if self.last_key.1 { MUTED } else { WARN })).child(match &self.last_key {
                        (k, _) if k.is_empty() => "Taste auf der Tastatur drücken, um sie hier zu wählen".to_string(),
                        (k, true) => format!("Zuletzt erkannt: {k}"),
                        (k, false) => format!("Erkannt: „{k}“ – nicht im Layout, Taste im Diagramm anklicken"),
                    })))
                .child(div().flex().flex_wrap().items_center().gap_2()
                    .child(div().text_size(sp(12.)).text_color(rgb(MUTED)).child("LED-Slot"))
                    .child(div().w(sp(64.)).py_1().rounded_md().border_1().border_color(rgb(LINE)).bg(rgb(BG)).text_center().child(format!("{}", self.slot)))
                    .child(self.btn("sprev", "Vorheriger Slot", false).on_click(cx.listener(move |t, _, _, cx| { t.slot = if t.only_free { t.free_slot(t.slot, -1) } else { (t.slot + n - 1) % n }; t.push(); cx.notify(); })))
                    .child(self.btn("snext", "Nächster Slot", false).on_click(cx.listener(move |t, _, _, cx| { t.slot = if t.only_free { t.free_slot(t.slot, 1) } else { (t.slot + 1) % n }; t.push(); cx.notify(); })))
                    .child(self.btn("sfree", if self.only_free { "Nur freie: an" } else { "Nur freie: aus" }, false).on_click(cx.listener(|t, _, _, cx| { t.only_free = !t.only_free; cx.notify(); })))
                    .child(self.btn("stest", if self.test { "Test aus" } else { "LED testen" }, true).on_click(cx.listener(|t, _, _, cx| { t.test = !t.test; t.push(); cx.notify(); })))
                    .child(self.btn("sassign", "Taste zuweisen", false).on_click(cx.listener(|t, _, _, cx| {
                        if let Some(id) = t.sel { let s = t.slot; t.assign(id, s); t.save_map(); t.status = format!("{} → LED {s} zugewiesen und gespeichert", t.key_label(id)); t.push(); } cx.notify(); })))))
            .child(div().text_size(sp(12.)).text_color(rgb(if progress.is_some() { OK } else { MUTED }))
                .child(progress.unwrap_or_else(|| "„LED testen“ klicken, wenn du auf die Tastatur schaust. Manche Slots haben keine physische LED.".into())))
            .child(div().flex().justify_end().gap_2()
                .child(self.btn("sdef", "Standard-Zuordnung", false).on_click(cx.listener(|t, _, _, cx| {
                    t.map = layout::defaults(t.proto).into_iter().collect(); t.push(); cx.notify(); })))
                .child(self.btn("sauto", if self.auto.is_some() { "Auto-Scan stoppen" } else { "Auto-Scan" }, false).on_click(cx.listener(|t, _, window, cx| {
                    if t.auto.is_some() { t.auto = None; } else { t.test = false; t.auto = Some((0, Instant::now())); t.slot = 0; window.focus(&t.focus, cx); }
                    t.push(); cx.notify(); })))
                .child(self.btn("sclose", "Schließen / Test beenden", false).on_click(cx.listener(|t, _, _, cx| { t.modal = false; t.test = false; t.auto = None; t.push(); cx.notify(); })))
                .child(self.btn("ssave", "Zuordnung speichern", true).on_click(cx.listener(|t, _, _, cx| { t.save_map(); cx.notify(); }))));
        div().absolute().size_full().bg(rgba(0x000000b8)).flex().items_center().justify_center().occlude().child(panel)
    }
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vw: f32 = w.viewport_size().width.into();
        let vh: f32 = w.viewport_size().height.into();
        set_scale((vw / 1360.).min(vh / 810.));
        // Abstaende (p_4, gap_2 ...) sind rem-basiert: mitskalieren, damit der ganze Tab immer ins Fenster passt
        w.set_rem_size(sp(16.));
        // LED-Check offen: Tastendruecke sollen ankommen (Taste druecken = Taste waehlen)
        if self.modal && !self.focus.is_focused(w) { w.focus(&self.focus, cx); }
        if (self.amodal || self.emodal || self.kmodal || self.smodal) && self.page != 1 { self.page = 1; self.menu = false; }
        div().id("root").size_full().relative().bg(rgb(BG)).text_color(rgb(TEXT)).flex().flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|t, ev: &KeyDownEvent, _, cx| t.on_key(ev, cx)))
            .on_modifiers_changed(cx.listener(|t, ev: &ModifiersChangedEvent, _, cx| t.on_mods(ev, cx)))
            .child(self.header(cx))
            .child(self.update_banner(cx))
            .child(match (self.page, self.kb.is_some(), self.mouse.is_some()) {
                (1, k, _) if k || DEBUG_ISY.load(std::sync::atomic::Ordering::Relaxed) || DEBUG_ORN.load(std::sync::atomic::Ordering::Relaxed) => self.device_page(cx, false),
                (2, _, true) => self.device_page(cx, true),
                (3, _, _) if self.g15.is_some() => self.device_page(cx, false),
                (4, _, _) if self.gsel < self.others.len() => self.device_page(cx, false),
                (5, _, _) => self.report_page(cx),
                _ => self.home(cx),
            })
            .when_some(self.toast.as_ref().map(|t| t.0.clone()), |d, msg| d.child(div().absolute().bottom(sp(18.)).left_0().right_0().flex().justify_center()
                .child(div().px_4().py_2().rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(LINE)).text_size(sp(12.)).text_color(rgb(TEXT)).child(msg))))
            .when(self.menu, |d| d.child(self.menu_panel(cx)))
            .when(self.modal, |d| d.child(self.modal_panel(cx)))
            .when(self.pmodal, |d| d.child(self.profiles_panel(cx)))
            .when(self.cmodal, |d| d.child(self.color_panel(cx)))
    }
}

struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let b: &'static [u8] = match path {
            "icons/minimize.svg" => include_bytes!("../assets/icons/minimize.svg"),
            "icons/maximize.svg" => include_bytes!("../assets/icons/maximize.svg"),
            "icons/restore.svg" => include_bytes!("../assets/icons/restore.svg"),
            "icons/close.svg" => include_bytes!("../assets/icons/close.svg"),
            "icons/plus.svg" => include_bytes!("../assets/icons/plus.svg"),
            "icons/chevron.svg" => include_bytes!("../assets/icons/chevron.svg"),
            "icons/media-prev.svg" => include_bytes!("../assets/icons/media-prev.svg"),
            "icons/media-play.svg" => include_bytes!("../assets/icons/media-play.svg"),
            "icons/media-next.svg" => include_bytes!("../assets/icons/media-next.svg"),
            "icons/media-mute.svg" => include_bytes!("../assets/icons/media-mute.svg"),
            _ => return Ok(None),
        };
        Ok(Some(std::borrow::Cow::Borrowed(b)))
    }
    fn list(&self, _path: &str) -> Result<Vec<SharedString>> { Ok(vec![]) }
}

pub(crate) static DEBUG_ISY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) static DEBUG_ORN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Symbol fuer Tasten, deren Zeichen ein Emoji waere (Medien/Lautstaerke).
pub(crate) fn key_icon(id: &str) -> Option<&'static str> {
    match id { "mprev" => Some("icons/media-prev.svg"), "mplay" => Some("icons/media-play.svg"), "mnext" => Some("icons/media-next.svg"), "mmute" => Some("icons/media-mute.svg"), _ => None }
}
/// Beschriftung einer Taste: Symbol (in Farbe col) oder Text.
pub(crate) fn key_face(k: &layout::Key, size: f32, col: Rgba) -> AnyElement {
    match key_icon(k.id) { Some(p) => svg().path(p).size(sp(size)).flex_none().text_color(col).into_any_element(), None => div().whitespace_nowrap().child(k.label).into_any_element() }
}
/// Symbol aus den eingebetteten SVGs (Farbe = text_color).
pub(crate) fn icon(name: &'static str, size: f32, color: u32) -> Svg { svg().path(name).size(sp(size)).flex_none().text_color(rgb(color)) }

fn main() {
    gpui_platform::application().with_assets(Assets).run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1360.), px(780.)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions { title: Some("Magic Keys".into()), appears_transparent: true, ..Default::default() }), window_min_size: Some(size(px(960.), px(560.))), ..Default::default() },
            |window, cx| { let v = cx.new(|cx| Studio::new(cx)); let f = v.read(cx).focus.clone(); window.focus(&f, cx); v },
        ).detach_and_log_err(cx);
        cx.activate(true);
    });
}
