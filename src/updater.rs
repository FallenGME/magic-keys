//! Auto-Update ueber GitHub Releases. HTTP per curl.exe (liegt in Windows 10/11), Pruefsumme per SHA-256.
//! Ablauf: neueste Release abfragen -> bei neuerer Version Exe laden -> SHA-256 gegen die .sha256-Datei der Release
//! pruefen -> "bereit". Erst auf Klick (oder RGB_STUDIO_AUTOUPDATE=1) wird die laufende Exe ersetzt und neu gestartet.
use sha2::{Digest, Sha256};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const OWNER: &str = "FallenGME";
const REPO: &str = "rgb-studio";
const ASSET: &str = "rgb-studio.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub enum State { Idle, Checking, UpToDate, Downloading(String), Ready(String, PathBuf), Failed(String) }
pub type Shared = Arc<Mutex<State>>;

pub fn shared() -> Shared { Arc::new(Mutex::new(State::Idle)) }

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let o = Command::new("curl.exe").args(["-sSL", "--fail", "--max-time", "180", "-A", "rgb-studio-updater"]).args(args)
        .creation_flags(0x0800_0000) // kein Konsolenfenster
        .output().map_err(|e| format!("curl.exe nicht startbar: {e}"))?;
    if o.status.success() { Ok(o.stdout) } else { Err(format!("Download fehlgeschlagen ({})", o.status)) }
}

fn ver(s: &str) -> Vec<u64> { s.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect() }
fn newer(tag: &str) -> bool { ver(tag) > ver(VERSION) }

fn exe_path() -> Result<PathBuf, String> { std::env::current_exe().map_err(|e| e.to_string()) }
fn side(exe: &Path, suffix: &str) -> PathBuf { let mut n = exe.file_name().unwrap().to_os_string(); n.push(suffix); exe.with_file_name(n) }

/// Reste eines frueheren Updates aufraeumen (beim Start)
pub fn cleanup() {
    if let Ok(exe) = exe_path() { let _ = std::fs::remove_file(side(&exe, ".old")); }
}

fn run() -> Result<State, String> {
    let url = format!("https://api.github.com/repos/{OWNER}/{REPO}/releases/latest");
    let rel: serde_json::Value = serde_json::from_slice(&curl(&[&url])?).map_err(|e| e.to_string())?;
    let tag = rel["tag_name"].as_str().ok_or("keine Release gefunden")?.to_string();
    if !newer(&tag) { return Ok(State::UpToDate); }
    let prefix = format!("https://github.com/{OWNER}/{REPO}/releases/download/");
    let find = |name: &str| rel["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name))
        .and_then(|x| x["browser_download_url"].as_str()).filter(|u| u.starts_with(&prefix)).map(String::from);
    let (exe_url, sum_url) = (find(ASSET).ok_or("Release ohne rgb-studio.exe")?, find(&format!("{ASSET}.sha256")).ok_or("Release ohne .sha256-Datei")?);
    let want = String::from_utf8_lossy(&curl(&[&sum_url])?).split_whitespace().next().unwrap_or("").to_lowercase();
    let dest = side(&exe_path()?, ".new");
    curl(&[&exe_url, "-o", &dest.to_string_lossy()])?;
    let bytes = std::fs::read(&dest).map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != want || bytes.len() < 1_000_000 || &bytes[..2] != b"MZ" {
        let _ = std::fs::remove_file(&dest);
        return Err("Pruefsumme stimmt nicht - Update verworfen".into());
    }
    Ok(State::Ready(tag, dest))
}

/// Startet die Pruefung im Hintergrund (tut nichts, wenn schon eine laeuft/bereit ist).
pub fn start(st: &Shared) {
    { let mut g = st.lock().unwrap(); if matches!(*g, State::Checking | State::Downloading(_) | State::Ready(..)) { return; } *g = State::Checking; }
    let st = st.clone();
    std::thread::spawn(move || {
        let r = run();
        *st.lock().unwrap() = r.unwrap_or_else(State::Failed);
    });
}

/// Ersetzt die laufende Exe durch die geladene und startet sie. Danach muss die App beenden.
pub fn apply(new: &Path) -> Result<(), String> {
    let exe = exe_path()?;
    let old = side(&exe, ".old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("Umbenennen fehlgeschlagen: {e}"))?; // laufende Exe darf umbenannt werden
    if let Err(e) = std::fs::rename(new, &exe) { let _ = std::fs::rename(&old, &exe); return Err(format!("Ersetzen fehlgeschlagen: {e}")); }
    Command::new(&exe).spawn().map_err(|e| format!("Neustart fehlgeschlagen: {e}"))?;
    Ok(())
}

/// Prueft alle 30 s im Hintergrund. Billig: nur die Weiterleitung von github.com/.../releases/latest wird gelesen
/// (kein API-Limit); erst bei neuerer Version laeuft die volle Pruefung samt Download.
pub fn watch(st: &Shared) {
    let st = st.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        if matches!(*st.lock().unwrap(), State::Checking | State::Downloading(_) | State::Ready(..)) { continue; }
        let url = format!("https://github.com/{OWNER}/{REPO}/releases/latest");
        let o = Command::new("curl.exe").args(["-sS", "-o", "NUL", "-w", "%{redirect_url}", "--max-time", "15", "-A", "rgb-studio-updater", &url])
            .creation_flags(0x0800_0000).output();
        if let Ok(o) = o {
            let tag = String::from_utf8_lossy(&o.stdout).rsplit('/').next().unwrap_or("").trim().to_string();
            if newer(&tag) { start(&st); }
        }
    });
}
