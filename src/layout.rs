//! Physische Tastenlayouts (deutsch/ISO) + vermutete Standard-Zuordnung Taste -> LED-Slot.
//! Slot = Spalte * 6 + Zeile. Die Standardwerte sind Vermutungen und werden im LED-Check korrigiert.
use crate::kb::Proto;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// Tastatur-Layout (nur fuer Razer waehlbar; die ISY-Tastatur ist deutsch/ISO).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { IsoDe, IsoUk, AnsiUs }
pub const KINDS: [(Kind, &str, &str); 3] = [(Kind::IsoDe, "iso-de", "ISO-DE"), (Kind::IsoUk, "iso-uk", "ISO-UK"), (Kind::AnsiUs, "ansi-us", "ANSI-US")];
static KIND: AtomicU8 = AtomicU8::new(0);
pub fn set_kind(k: Kind) { KIND.store(KINDS.iter().position(|x| x.0 == k).unwrap_or(0) as u8, Relaxed); }
pub fn kind() -> Kind { KINDS[KIND.load(Relaxed) as usize % 3].0 }
pub fn kind_from(id: &str) -> Kind { KINDS.iter().find(|k| k.1 == id).map_or(Kind::IsoDe, |k| k.0) }
pub fn kind_name(k: Kind) -> &'static str { KINDS.iter().find(|x| x.0 == k).map_or("ISO-DE", |x| x.2) }
pub fn kind_id(k: Kind) -> &'static str { KINDS.iter().find(|x| x.0 == k).map_or("iso-de", |x| x.1) }

pub struct Key { pub id: &'static str, pub label: &'static str, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub join: u8 } // join: 1 = oberer, 2 = unterer Teil einer L-foermigen Taste

/// Zeilen-DSL: "id:Label[:breite[:hoehe]]", "_:breite" = Luecke. id = GPUI-Tastenname (kleingeschrieben).
const ISY: &str = "\
escape:Esc _:0.25 f1:F1 f2:F2 f3:F3 f4:F4 _:0.25 f5:F5 f6:F6 f7:F7 f8:F8 _:0.25 f9:F9 f10:F10 f11:F11 f12:F12 _:0.25 delete:Entf
^:^ 1 2 3 4 5 6 7 8 9 0 ß ´ backspace:Backsp:2 home:Pos1
tab:Tab:1.5 q w e r t z u i o p ü + enter:Enter:1.5 pageup:Bild↑
capslock:Caps:1.75 a s d f g h j k l ö ä # ~enter::1.25 pagedown:Bild↓
lshift:Shift:1.25 <:< y x c v b n m ,:, .:. -:- rshift:Shift:1.75 up:↑
lctrl:Strg:1.25 lwin:Win:1.25 lalt:Alt:1.25 space:Space:6.25 ralt:AltGr:1.25 fn:Fn:1.25 _:0.5 left:← down:↓ right:→";

const RAZER: &str = "\
escape:Esc _:1 f1:F1 f2:F2 f3:F3 f4:F4 f5:F5 f6:F6 f7:F7 f8:F8 f9:F9 f10:F10 f11:F11 f12:F12 _:0.25 printscreen:Druck scrolllock:Rollen pause:Pause _:0.25 mprev:⏮ mplay:⏯ mnext:⏭ mmute:🔇
^:^ 1 2 3 4 5 6 7 8 9 0 ß ´ backspace:Backsp:2 _:0.25 insert:Einfg home:Pos1 pageup:Bild↑ _:0.25 numlock:Num n/:/ n*:* n-:-
tab:Tab:1.5 q w e r t z u i o p ü + enter:Enter:1.5 _:0.25 delete:Entf end:Ende pagedown:Bild↓ _:0.25 n7:7 n8:8 n9:9 n+:+:1:2
capslock:Caps:1.75 a s d f g h j k l ö ä # ~enter::1.25 _:0.25 _:3 _:0.25 n4:4 n5:5 n6:6
lshift:Shift:1.25 <:< y x c v b n m ,:, .:. -:- rshift:Shift:2.75 _:0.25 _:1 up:↑ _:1 _:0.25 n1:1 n2:2 n3:3 nenter:Enter:1:2
lctrl:Strg:1.25 lwin:Win:1.25 lalt:Alt:1.25 space:Space:6.25 ralt:AltGr:1.25 fn:Fn:1.25 menu:Menü:1.25 rctrl:Strg:1.25 _:0.25 left:← down:↓ right:→ _:0.25 n0:0:2 n.:,";

const RAZER_US: &str = "\
escape:Esc _:1 f1:F1 f2:F2 f3:F3 f4:F4 f5:F5 f6:F6 f7:F7 f8:F8 f9:F9 f10:F10 f11:F11 f12:F12 _:0.25 printscreen:Druck scrolllock:Rollen pause:Pause _:0.25 mprev:⏮ mplay:⏯ mnext:⏭ mmute:🔇
`:` 1 2 3 4 5 6 7 8 9 0 -:- =:= backspace:Backsp:2 _:0.25 insert:Einfg home:Pos1 pageup:Bild↑ _:0.25 numlock:Num n/:/ n*:* n-:-
tab:Tab:1.5 q w e r t y u i o p [:[ ]:] \\:\\:1.5 _:0.25 delete:Entf end:Ende pagedown:Bild↓ _:0.25 n7:7 n8:8 n9:9 n+:+:1:2
capslock:Caps:1.75 a s d f g h j k l ;:; ':' enter:Enter:2.25 _:0.25 _:3 _:0.25 n4:4 n5:5 n6:6
lshift:Shift:2.25 z x c v b n m ,:, .:. /:/ rshift:Shift:2.75 _:0.25 _:1 up:↑ _:1 _:0.25 n1:1 n2:2 n3:3 nenter:Enter:1:2
lctrl:Strg:1.25 lwin:Win:1.25 lalt:Alt:1.25 space:Space:6.25 ralt:AltGr:1.25 fn:Fn:1.25 menu:Menü:1.25 rctrl:Strg:1.25 _:0.25 left:← down:↓ right:→ _:0.25 n0:0:2 n.:,";

const RAZER_UK: &str = "\
escape:Esc _:1 f1:F1 f2:F2 f3:F3 f4:F4 f5:F5 f6:F6 f7:F7 f8:F8 f9:F9 f10:F10 f11:F11 f12:F12 _:0.25 printscreen:Druck scrolllock:Rollen pause:Pause _:0.25 mprev:⏮ mplay:⏯ mnext:⏭ mmute:🔇
`:` 1 2 3 4 5 6 7 8 9 0 -:- =:= backspace:Backsp:2 _:0.25 insert:Einfg home:Pos1 pageup:Bild↑ _:0.25 numlock:Num n/:/ n*:* n-:-
tab:Tab:1.5 q w e r t y u i o p [:[ ]:] enter:Enter:1.5 _:0.25 delete:Entf end:Ende pagedown:Bild↓ _:0.25 n7:7 n8:8 n9:9 n+:+:1:2
capslock:Caps:1.75 a s d f g h j k l ;:; ':' #:# ~enter::1.25 _:0.25 _:3 _:0.25 n4:4 n5:5 n6:6
lshift:Shift:1.25 \\:\\ z x c v b n m ,:, .:. /:/ rshift:Shift:2.75 _:0.25 _:1 up:↑ _:1 _:0.25 n1:1 n2:2 n3:3 nenter:Enter:1:2
lctrl:Strg:1.25 lwin:Win:1.25 lalt:Alt:1.25 space:Space:6.25 ralt:AltGr:1.25 fn:Fn:1.25 menu:Menü:1.25 rctrl:Strg:1.25 _:0.25 left:← down:↓ right:→ _:0.25 n0:0:2 n.:,";

/// ISY: Entf und < | > funktionieren, waren aber nicht hinterlegt. Fest eingetragen (Sinowealth-Matrix: Spalte*6+Zeile,
/// Entf = TKL-Entf-Platz 86 wie Pos1/Bild auf den TKL-Plaetzen 91/97/98; ISO-< = erster freier Platz der Shift-Reihe 70).
/// Gilt auch, wenn eine alte gespeicherte Zuordnung diese Tasten noch als "ohne LED" fuehrt.
pub const FORCED: &[(&str, usize)] = &[("delete", 86), ("<", 70)];

/// Standard-Slots. ISY: "id=slot"; Razer: "id=zeile,spalte" (Vermutung aus der Razer-Matrix, im LED-Check pruefen)
const ISY_DEF: &str = "escape=0 f1=12 f2=18 f3=24 f4=30 f5=36 f6=42 f7=48 f8=54 f9=60 f10=66 f11=72 f12=78 ^=1 1=7 2=13 3=19 4=25 5=31 6=37 7=43 8=49 9=55 0=61 ß=67 ´=73 backspace=79 home=91 \
tab=2 q=8 w=14 e=20 r=26 t=32 z=38 u=44 i=50 o=56 p=62 ü=68 +=74 enter=81 pageup=97 capslock=3 a=9 s=15 d=21 f=27 g=33 h=39 j=45 k=51 l=57 ö=63 ä=69 #=75 pagedown=98 \
lshift=4 <=70 y=10 x=16 c=22 v=28 b=34 n=40 m=46 ,=52 .=58 -=64 rshift=82 up=94 lctrl=5 lwin=11 lalt=17 space=35 ralt=53 fn=59 left=89 down=95 right=101 delete=86";

const RAZER_DEF: &str = "escape=0,1 f1=0,3 f2=0,4 f3=0,5 f4=0,6 f5=0,7 f6=0,8 f7=0,9 f8=0,10 f9=0,11 f10=0,12 f11=0,13 f12=0,14 printscreen=0,15 scrolllock=0,16 pause=0,17 mprev=0,18 mplay=0,19 mnext=0,20 mmute=0,21 \
^=1,1 1=1,2 2=1,3 3=1,4 4=1,5 5=1,6 6=1,7 7=1,8 8=1,9 9=1,10 0=1,11 ß=1,12 ´=1,13 backspace=1,14 insert=1,15 home=1,16 pageup=1,17 numlock=1,18 n/=1,19 n*=1,20 n-=1,21 \
tab=2,1 q=2,2 w=2,3 e=2,4 r=2,5 t=2,6 z=2,7 u=2,8 i=2,9 o=2,10 p=2,11 ü=2,12 +=2,13 delete=2,15 end=2,16 pagedown=2,17 n7=2,18 n8=2,19 n9=2,20 n+=2,21 \
capslock=3,1 a=3,2 s=3,3 d=3,4 f=3,5 g=3,6 h=3,7 j=3,8 k=3,9 l=3,10 ö=3,11 ä=3,12 #=3,13 enter=3,14 n4=3,18 n5=3,19 n6=3,20 \
lshift=4,1 <=4,2 y=4,3 x=4,4 c=4,5 v=4,6 b=4,7 n=4,8 m=4,9 ,=4,10 .=4,11 -=4,12 rshift=4,14 up=4,16 n1=4,18 n2=4,19 n3=4,20 nenter=4,21 \
lctrl=5,1 lwin=5,2 lalt=5,3 space=5,7 ralt=5,11 fn=5,12 menu=5,13 rctrl=5,14 left=5,15 down=5,16 right=5,17 n0=5,18 n.=5,20";

pub struct Layout { pub keys: Vec<Key>, pub w: f32, pub h: f32 }

pub fn build(proto: Proto) -> Layout { build_with(proto, kind()) }

/// Tastenmitten der Razer-Volltastatur (ISO-DE) - Vorlage, auf der die Chroma-Effekte entworfen wurden.
pub fn reference() -> (Vec<(&'static str, f32, f32)>, f32, f32) {
    let l = build_with(Proto::Razer, Kind::IsoDe);
    (l.keys.iter().filter(|k| !k.label.is_empty()).map(|k| (k.id, k.x + k.w / 2.0, k.y + k.h / 2.0)).collect(), l.w, l.h)
}

pub fn build_with(proto: Proto, kind: Kind) -> Layout {
    let src = if !proto.full_layout() { ISY } else { match kind { Kind::IsoDe => RAZER, Kind::IsoUk => RAZER_UK, Kind::AnsiUs => RAZER_US } };
    let (mut keys, mut maxw) = (vec![], 0f32);
    let mut y = 0f32;
    for (ri, row) in src.lines().enumerate() {
        y = ri as f32 + if ri > 0 { 0.4 } else { 0.0 }; // Abstand unter der F-Reihe
        let mut x = 0f32;
        for tok in row.split_whitespace() {
            let p: Vec<&str> = tok.splitn(4, ':').collect();
            let w: f32 = p.get(if p[0] == "_" { 1 } else { 2 }).and_then(|v| v.parse().ok()).unwrap_or(1.0);
            let h: f32 = p.get(3).and_then(|v| v.parse().ok()).unwrap_or(1.0);
            if p[0] != "_" {
                let cont = p[0].starts_with('~');
                let id: &'static str = Box::leak(p[0].trim_start_matches('~').to_string().into_boxed_str());
                let raw = if cont { "" } else { p.get(1).copied().unwrap_or(p[0]) };
                let up = if raw.chars().count() == 1 && raw != "ß" { raw.to_uppercase() } else { raw.to_string() };
                let label: &'static str = Box::leak(up.into_boxed_str());
                if cont { if let Some(prev) = keys.iter_mut().rev().find(|k: &&mut Key| k.id == id) { prev.join = 1; } }
                keys.push(Key { id, label, x, y, w, h, join: if cont { 2 } else { 0 } });
            }
            x += w;
        }
        maxw = maxw.max(x);
    }
    if proto.logi() { keys.retain(|k| k.label.is_empty() || usage(k.id).is_some()); } // Medientasten/Fn hat die G-Serie nicht
    if proto == Proto::LogiTkl { // TKL: ohne Ziffernblock
        keys.retain(|k| k.id != "numlock" && !(k.id.starts_with('n') && k.id.len() > 1));
        maxw = keys.iter().map(|k| k.x + k.w).fold(0., f32::max);
    }
    Layout { keys, w: maxw, h: y + 1.0 }
}

/// USB-HID-Tastencode (Seite 7) der Taste mit dieser Layout-ID - so adressiert Logitech die LEDs. Je nach Layout liegen Buchstaben/Zeichen anders.
pub fn usage(id: &str) -> Option<u8> {
    let de = kind() == Kind::IsoDe;
    Some(match id {
        "a" => 0x04, "b" => 0x05, "c" => 0x06, "d" => 0x07, "e" => 0x08, "f" => 0x09, "g" => 0x0A, "h" => 0x0B, "i" => 0x0C, "j" => 0x0D,
        "k" => 0x0E, "l" => 0x0F, "m" => 0x10, "n" => 0x11, "o" => 0x12, "p" => 0x13, "q" => 0x14, "r" => 0x15, "s" => 0x16, "t" => 0x17,
        "u" => 0x18, "v" => 0x19, "w" => 0x1A, "x" => 0x1B,
        "y" => if de { 0x1D } else { 0x1C }, "z" => if de { 0x1C } else { 0x1D },
        "1" => 0x1E, "2" => 0x1F, "3" => 0x20, "4" => 0x21, "5" => 0x22, "6" => 0x23, "7" => 0x24, "8" => 0x25, "9" => 0x26, "0" => 0x27,
        "enter" => 0x28, "escape" => 0x29, "backspace" => 0x2A, "tab" => 0x2B, "space" => 0x2C,
        "^" | "`" => 0x35, "ß" | "-" if !de || id == "ß" => 0x2D, "´" | "=" => 0x2E, "ü" | "[" => 0x2F, "+" | "]" => 0x30,
        "ö" | ";" => 0x33, "ä" | "'" => 0x34, "#" => 0x32, "\\" => if kind() == Kind::IsoUk { 0x64 } else { 0x31 }, "<" => 0x64,
        "," => 0x36, "." => 0x37, "/" => 0x38,
        "-" => 0x38, // deutsches Layout: Bindestrich auf der Slash-Position
        "capslock" => 0x39, "f1" => 0x3A, "f2" => 0x3B, "f3" => 0x3C, "f4" => 0x3D, "f5" => 0x3E, "f6" => 0x3F, "f7" => 0x40, "f8" => 0x41,
        "f9" => 0x42, "f10" => 0x43, "f11" => 0x44, "f12" => 0x45, "printscreen" => 0x46, "scrolllock" => 0x47, "pause" => 0x48,
        "insert" => 0x49, "home" => 0x4A, "pageup" => 0x4B, "delete" => 0x4C, "end" => 0x4D, "pagedown" => 0x4E,
        "right" => 0x4F, "left" => 0x50, "down" => 0x51, "up" => 0x52,
        "numlock" => 0x53, "n/" => 0x54, "n*" => 0x55, "n-" => 0x56, "n+" => 0x57, "nenter" => 0x58,
        "n1" => 0x59, "n2" => 0x5A, "n3" => 0x5B, "n4" => 0x5C, "n5" => 0x5D, "n6" => 0x5E, "n7" => 0x5F, "n8" => 0x60, "n9" => 0x61, "n0" => 0x62, "n." => 0x63,
        "menu" => 0x65,
        "lctrl" => 0xE0, "lshift" => 0xE1, "lalt" => 0xE2, "lwin" => 0xE3, "rctrl" => 0xE4, "rshift" => 0xE5, "ralt" => 0xE6, "rwin" => 0xE7,
        _ => return None,
    })
}

pub fn defaults(proto: Proto) -> Vec<(&'static str, usize)> {
    let razer = proto.full_layout();
    let logi = proto.logi();
    (if !razer { ISY_DEF } else { match kind() { Kind::IsoDe => RAZER_DEF, Kind::IsoUk => RAZER_UK_DEF, Kind::AnsiUs => RAZER_US_DEF } }).split_whitespace().filter_map(|t| {
        let (id, v) = t.rsplit_once('=')?;
        let slot = if razer { let (r, c) = v.split_once(',')?; c.parse::<usize>().ok()? * 6 + r.parse::<usize>().ok()? } else { v.parse().ok()? };
        let slot = if logi { usage(id)? as usize } else { slot };
        Some((id, slot))
    }).collect()
}

const RAZER_US_DEF: &str = "`=1,1 -=1,12 ==1,13 y=2,7 [=2,12 ]=2,13 \\=2,14 ;=3,11 '=3,12 z=4,3 /=4,12 escape=0,1 f1=0,3 f2=0,4 f3=0,5 f4=0,6 f5=0,7 f6=0,8 f7=0,9 f8=0,10 f9=0,11 f10=0,12 f11=0,13 f12=0,14 printscreen=0,15 scrolllock=0,16 pause=0,17 mprev=0,18 mplay=0,19 mnext=0,20 mmute=0,21 1=1,2 2=1,3 3=1,4 4=1,5 5=1,6 6=1,7 7=1,8 8=1,9 9=1,10 0=1,11 backspace=1,14 insert=1,15 home=1,16 pageup=1,17 numlock=1,18 n/=1,19 n*=1,20 n-=1,21 tab=2,1 q=2,2 w=2,3 e=2,4 r=2,5 t=2,6 u=2,8 i=2,9 o=2,10 p=2,11 delete=2,15 end=2,16 pagedown=2,17 n7=2,18 n8=2,19 n9=2,20 n+=2,21 capslock=3,1 a=3,2 s=3,3 d=3,4 f=3,5 g=3,6 h=3,7 j=3,8 k=3,9 l=3,10 enter=3,14 n4=3,18 n5=3,19 n6=3,20 lshift=4,1 x=4,4 c=4,5 v=4,6 b=4,7 n=4,8 m=4,9 ,=4,10 .=4,11 rshift=4,14 up=4,16 n1=4,18 n2=4,19 n3=4,20 nenter=4,21 lctrl=5,1 lwin=5,2 lalt=5,3 space=5,7 ralt=5,11 fn=5,12 menu=5,13 rctrl=5,14 left=5,15 down=5,16 right=5,17 n0=5,18 n.=5,20";
const RAZER_UK_DEF: &str = "`=1,1 -=1,12 ==1,13 y=2,7 [=2,12 ]=2,13 ;=3,11 '=3,12 #=3,13 \\=4,2 z=4,3 /=4,12 escape=0,1 f1=0,3 f2=0,4 f3=0,5 f4=0,6 f5=0,7 f6=0,8 f7=0,9 f8=0,10 f9=0,11 f10=0,12 f11=0,13 f12=0,14 printscreen=0,15 scrolllock=0,16 pause=0,17 mprev=0,18 mplay=0,19 mnext=0,20 mmute=0,21 1=1,2 2=1,3 3=1,4 4=1,5 5=1,6 6=1,7 7=1,8 8=1,9 9=1,10 0=1,11 backspace=1,14 insert=1,15 home=1,16 pageup=1,17 numlock=1,18 n/=1,19 n*=1,20 n-=1,21 tab=2,1 q=2,2 w=2,3 e=2,4 r=2,5 t=2,6 u=2,8 i=2,9 o=2,10 p=2,11 delete=2,15 end=2,16 pagedown=2,17 n7=2,18 n8=2,19 n9=2,20 n+=2,21 capslock=3,1 a=3,2 s=3,3 d=3,4 f=3,5 g=3,6 h=3,7 j=3,8 k=3,9 l=3,10 enter=3,14 n4=3,18 n5=3,19 n6=3,20 lshift=4,1 x=4,4 c=4,5 v=4,6 b=4,7 n=4,8 m=4,9 ,=4,10 .=4,11 rshift=4,14 up=4,16 n1=4,18 n2=4,19 n3=4,20 nenter=4,21 lctrl=5,1 lwin=5,2 lalt=5,3 space=5,7 ralt=5,11 fn=5,12 menu=5,13 rctrl=5,14 left=5,15 down=5,16 right=5,17 n0=5,18 n.=5,20";

#[cfg(test)]
mod tests {
    use super::*;
    /// Tests, die die globale Layout-Art umstellen, duerfen nicht parallel laufen.
    static KIND_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    #[ignore]
    fn dump_layouts() {
        let _g = KIND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (name, proto, k) in [("isy", Proto::Sino, Kind::IsoDe), ("razer_de", Proto::Razer, Kind::IsoDe), ("razer_us", Proto::Razer, Kind::AnsiUs)] {
            set_kind(k);
            let l = build(proto);
            let v: Vec<String> = l.keys.iter().map(|k| format!("[{:?},{},{},{},{},{}]", k.id, k.x, k.y, k.w, k.h, k.join)).collect();
            std::fs::write(std::env::temp_dir().join(format!("layout_{name}.json")), format!("[{}]", v.join(","))).unwrap();
        }
        set_kind(Kind::IsoDe);
    }

    #[test]
    fn g515_tkl_ohne_ziffernblock() {
        let _g = KIND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_kind(Kind::IsoDe);
        let full = build(Proto::Logitech);
        let tkl = build(Proto::LogiTkl);
        let n = |l: &Layout| l.keys.iter().filter(|k| !k.label.is_empty()).count();
        assert!(tkl.keys.iter().all(|k| k.id != "numlock" && k.id != "n5" && k.id != "nenter"));
        assert!(tkl.keys.iter().any(|k| k.id == "n") && tkl.keys.iter().any(|k| k.id == "right"));
        assert_eq!(n(&full) - n(&tkl), 17, "genau der Ziffernblock fehlt");
        assert!(tkl.w < full.w - 3.0, "schmaler: {} statt {}", tkl.w, full.w);
    }

    #[test]
    fn logitech_tastencodes_eindeutig_und_vollstaendig() {
        let _g = KIND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (k, id, _) in KINDS {
            set_kind(k);
            let l = build(Proto::Logitech);
            let def = defaults(Proto::Logitech);
            let mut seen = std::collections::HashMap::new();
            for (kid, s) in &def { assert!(*s <= 0xE7, "{id}: {kid} -> {s:#x}"); if let Some(o) = seen.insert(*s, *kid) { panic!("{id}: Code {s:#x} doppelt ({kid}, {o})"); } }
            let fehlt: Vec<&str> = l.keys.iter().filter(|k| !k.label.is_empty() && !def.iter().any(|d| d.0 == k.id)).map(|k| k.id).collect();
            println!("{id}: {} Tasten, ohne Logitech-LED: {fehlt:?}", def.len());
            assert!(def.len() > 95, "{id}: nur {} Tasten", def.len());
        }
        set_kind(Kind::IsoDe);
    }

    #[test]
    fn alle_layouts_haben_zuordnung_und_passende_breite() {
        let _g = KIND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (k, id, _) in KINDS {
            set_kind(k);
            let l = build(Proto::Razer);
            let def: std::collections::HashMap<_, _> = defaults(Proto::Razer).into_iter().collect();
            for key in l.keys.iter().filter(|k| k.join != 2 && !k.label.is_empty()) {
                assert!(def.contains_key(key.id), "{id}: Taste {} ohne Standard-Slot", key.id);
            }
            // jede Zeile der Haupttastatur ist 15 Einheiten breit -> gleiche Gesamtbreite wie ISO-DE
            assert!((l.w - 22.5).abs() < 0.01, "{id}: Breite {}", l.w);
            // ein Slot darf nur einmal vergeben sein
            let mut seen = std::collections::HashSet::new();
            for (kid, s) in defaults(Proto::Razer) { assert!(seen.insert(s), "{id}: Slot {s} doppelt ({kid})"); }
        }
        set_kind(Kind::IsoDe);
    }
}
