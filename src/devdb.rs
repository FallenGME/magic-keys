//! Gerätetabelle: welche Modelle zu welcher Protokollfamilie gehören. Die mitgelieferte Tabelle steht in
//! `devices/geraete.json` (wird eingebaut); eigene Einträge stehen in `geraete_eigene.json` im Datenordner.
//! Ein neues Modell einer bekannten Familie braucht so keinen Code. Eigene Einträge gelten immer als „ungetestet“,
//! solange dort nicht ausdrücklich etwas anderes steht – "Unterstützt" gibt es erst nach einer Prüfung auf echter Hardware.
use serde_json::Value;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family { Sino, Razer, RoccatMouse, LogiG810 }

impl Family {
    fn parse(s: &str) -> Option<Family> {
        Some(match s { "sino" => Family::Sino, "razer" => Family::Razer, "roccat_maus" => Family::RoccatMouse, "logi_g810" => Family::LogiG810, _ => return None })
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub family: Family,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    /// Ehrliche Einstufung: Unterstützt / Teilweise getestet / Noch nicht getestet
    pub status: &'static str,
    pub rows: u8,
    pub cols: u8,
    pub iface: Option<i32>,
    pub usage_page: Option<u16>,
    pub own: bool,
}

const EMBEDDED: &str = include_str!("../devices/geraete.json");

fn hex16(v: &Value) -> Option<u16> { u16::from_str_radix(v.as_str()?.trim().trim_start_matches("0x"), 16).ok() }

/// Liest eine Tabelle. `own` = aus der Nutzerdatei (Standard-Status dann "ungetestet"). Fehler pro Eintrag landen in `errs`.
fn parse(src: &str, own: bool, errs: &mut Vec<String>) -> Vec<Entry> {
    let doc: Value = match serde_json::from_str(src) { Ok(v) => v, Err(e) => { errs.push(format!("JSON: {e}")); return vec![] } };
    let list = doc.get("geraete").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut out = vec![];
    for (i, e) in list.iter().enumerate() {
        let fam = e.get("familie").and_then(|v| v.as_str()).and_then(Family::parse);
        let (vid, pid) = (e.get("vid").and_then(hex16), e.get("pid").and_then(hex16));
        let name = e.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let (Some(family), Some(vid), Some(pid)) = (fam, vid, pid) else { errs.push(format!("Eintrag {}: Familie, vid oder pid unlesbar", i + 1)); continue };
        if name.is_empty() { errs.push(format!("Eintrag {}: Name fehlt", i + 1)); continue; }
        let status = match e.get("status").and_then(|v| v.as_str()).unwrap_or("ungetestet") {
            "getestet" => "Unterstützt", "teilweise" => "Teilweise getestet", _ => "Noch nicht getestet",
        };
        let num = |k: &str, d: u8| e.get(k).and_then(|v| v.as_u64()).filter(|n| (1..=40).contains(n)).map_or(d, |n| n as u8);
        out.push(Entry { family, vid, pid, name, status, rows: num("zeilen", 6), cols: num("spalten", 22),
            iface: e.get("schnittstelle").and_then(|v| v.as_i64()).map(|n| n as i32), usage_page: e.get("usage_page").and_then(hex16), own });
    }
    out
}

/// Alle Einträge: mitgelieferte, dann eigene (ein eigener Eintrag mit gleicher Familie+vid+pid ersetzt den mitgelieferten).
pub fn all() -> &'static [Entry] {
    static T: OnceLock<Vec<Entry>> = OnceLock::new();
    T.get_or_init(|| {
        let mut errs = vec![];
        let mut v = parse(EMBEDDED, false, &mut errs);
        if let Ok(s) = std::fs::read_to_string(crate::data_path("geraete_eigene.json")) {
            for e in parse(&s, true, &mut errs) {
                v.retain(|x| !(x.family == e.family && x.vid == e.vid && x.pid == e.pid));
                v.push(e);
            }
        }
        v
    })
}

pub fn find(family: Family, vid: u16, pid: u16) -> Option<&'static Entry> { all().iter().find(|e| e.family == family && e.vid == vid && e.pid == pid) }
pub fn find_any(vid: u16, pid: u16) -> Option<&'static Entry> { all().iter().find(|e| e.vid == vid && e.pid == pid) }
pub fn of_family(family: Family) -> impl Iterator<Item = &'static Entry> { all().iter().filter(move |e| e.family == family) }

#[cfg(test)]
mod tests {
    use super::{parse, Family, EMBEDDED};

    #[test]
    fn mitgelieferte_tabelle_ist_gueltig() {
        let mut errs = vec![];
        let v = parse(EMBEDDED, false, &mut errs);
        assert!(errs.is_empty(), "{errs:?}");
        assert!(v.len() >= 28);
        let mut seen = std::collections::HashSet::new();
        for e in &v { assert!(seen.insert((e.vid, e.pid, e.name.clone())), "doppelt: {} {:04X}", e.name, e.pid); }
        // auf echter Hardware geprueft: genau diese beiden Tastaturen
        let tested: Vec<_> = v.iter().filter(|e| e.status == "Unterstützt").map(|e| e.name.as_str()).collect();
        assert_eq!(tested, ["ISY IGK-6500", "Razer Ornata V2"]);
        let k = v.iter().find(|e| e.pid == 0x0258).unwrap();
        assert_eq!((k.family, k.rows, k.cols), (Family::Razer, 5, 15));
        let m = v.iter().find(|e| e.pid == 0x2C92).unwrap();
        assert_eq!((m.iface, m.usage_page), (Some(1), Some(0xFF13)));
    }

    #[test]
    fn eigene_eintraege_sind_standardmaessig_ungetestet() {
        let mut errs = vec![];
        let v = parse(r#"{"geraete":[{"familie":"razer","vid":"1532","pid":"0x0300","name":"Razer Neu"},
            {"familie":"gibtsnicht","vid":"1","pid":"2","name":"X"},{"familie":"razer","vid":"zz","pid":"2","name":"Y"},{"familie":"razer","vid":"1","pid":"2","name":""}]}"#, true, &mut errs);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].pid, v[0].status, v[0].own, v[0].rows, v[0].cols), (0x0300, "Noch nicht getestet", true, 6, 22));
        assert_eq!(errs.len(), 3);
        assert!(parse("kaputt", true, &mut vec![]).is_empty());
    }
}
