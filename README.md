# RGB Studio

Kleine Per-Key-RGB-Steuerung für Windows, gebaut mit Rust und [GPUI](https://crates.io/crates/gpui).

| Gerät | Protokoll | Stand |
|---|---|---|
| Razer Ornata V2 (`1532:025d`) | Razer Chroma (Extended Matrix) | Gerät antwortet korrekt, LED-Slots per Auto-Scan prüfen |
| ISY IGK-6500 (`258A:017E`) | Sinowealth, Report 6 | getestet: Farben pro Taste, Effekte und Helligkeit (per Software) |
| ROCCAT Kone Pro Air (Kabel `1E7D:2C92`, Dongle `2C8E`) | Direktmodus, 2 LEDs | ungetestet |
| Logitech G410/G512/G513/G610/G810/G PRO | G810-Protokoll, Per-Key-RGB | ungetestet |
| Logitech G515 LIGHTSPEED TKL (Kabel `046D:C355` oder LIGHTSPEED-Empfänger) | HID++ 2.0, Per-Key-Beleuchtung `0x8081`, Software-Kontrolle `0x8071` | ungetestet. Layout ohne Ziffernblock; beim Beenden bekommt die Tastatur ihre eigene Beleuchtung zurück. |
| Logitech G15 (`046D:C222`), G15 v2 (`C227`), G11 (`C225`) | Feature-Report 0x02 | ungetestet. **Kein RGB**: nur Tasten-Beleuchtung (aus/schwach/hell), Display-Beleuchtung (nicht G11) und die LEDs M1/M2/M3/MR. Display-Inhalt und G-Tasten werden nicht unterstützt. |

## Installation
`Magic-Keys-Setup-<version>.exe` von der [Release-Seite](https://github.com/FallenGME/magic-keys/releases/latest) laden und ausführen.
Installiert wird pro Benutzer (kein Admin nötig) nach `%LOCALAPPDATA%\Programs\RGB Studio`, inklusive Startmenü-Eintrag und
Deinstallation über „Apps & Features“. Einstellungen (LED-Zuordnung, Profile) liegen in `%APPDATA%\RGB Studio`.
Alternativ geht auch die portable `rgb-studio.exe`.

## Bedienung
- **Scannen** sucht angeschlossene Geräte; im Dropdown wählst du Tastatur und Maus.
- Tasten per Klick/Ziehen färben, Rechtsklick = aus.
- **Animation**: Effekte, die mitgelieferte **Animation Library** (u. a. umgesetzte Razer-Chroma-Effekte), **Meine Animationen**
  (eigene speichern, umbenennen, löschen, Lua-Code öffnen) und der **Editor** zum Bauen ohne Code. Formen aus Chroma-Effekten
  werden auf kleinere Tastaturen übertragen. Das Audio-Meter zeigt den echten Pegel dessen, was Windows gerade abspielt
  (WASAPI-Loopback, startet nur, wenn eine Animation es nutzt; kein Mikrofon, nichts wird gespeichert).
- **Tastaturfarbe** (Geräteeinstellungen): Ansicht Weiß, Schwarz oder automatisch nach Modell. Gehäuse, Kappen und Wannen sind getrennte Ebenen; das RGB-Licht liegt als eigene, zugeschnittene Ebene in den Zwischenräumen, die Beschriftung leuchtet in der LED-Farbe.
- **Geräusche** (Tab bei Tastaturen): leiser Klick bei jedem Tastendruck. „Nicht im Stream übertragen“ (standardmäßig an) spielt die Klicks über ein eigenes Ausgabegerät statt über das Standardgerät. Windows kann eine App nicht selbst aus der Discord-Aufnahme ausnehmen; getrennt ist nur ein anderes Ausgabegerät zuverlässig. Ohne gewähltes zweites Gerät warnt die App.
- **LED-Positionen prüfen**: Slot testen und Tasten zuweisen, oder **Auto-Scan** (die leuchtende Taste drücken).
  Die Zuordnung wird in `map_<gerät>.json` neben der Exe gespeichert.
- **Debug** (pro Gerät): Geräteübersicht (VID/PID, Hersteller, USB-Version, HID-Schnittstellen), Firmware soweit das Gerät
  sie meldet (Razer: Version und Seriennummer, Logitech HID++: Firmware-Einträge; sonst „Nicht verfügbar“), Funktionsanalyse,
  **Run Full Diagnostic** (automatische Tests inkl. Antwortzeit), halbautomatische Tests (Tasten, Loslassen, Mehrtasten,
  RGB-Farben, Helligkeit), Live-Konsole und Bericht als TXT + JSON (`%APPDATA%\RGB Studio\diagnose`). Es werden nur lesende,
  dokumentierte Befehle gesendet, nie Firmware verändert; Tasten werden nur während eines gestarteten Tests erfasst.

## Lua-Skripte
Unter **Skripte** (oder in `%APPDATA%\RGB Studio\scripts`) liegen Lua-Skripte, die Tasten programmatisch färben und auf Tastendrücke
reagieren, z. B. Klick-Wellen. Beim ersten Start werden Beispiele angelegt (u. a. Klick-Welle und eine Deutschland-Flagge) (eigene Änderungen werden nie überschrieben).
Speichern im Editor lädt ein laufendes Skript automatisch neu. Fehler stoppen das Skript und erscheinen im Dialog.

```lua
function on_start() end              -- einmal beim Start
function on_tick(dt) end             -- ca. 40x pro Sekunde, dt in Sekunden
function on_key_down(key) end        -- key = "a", "enter", "f1", "lshift", "ö", "n5" ...
function on_key_up(key) end

leds.set("a", 255, 0, 0)             -- auch "#ff8000" oder {255,128,0}
leds.get("a")                        -- -> r, g, b
leds.fill(r, g, b)    leds.clear()
leds.keys()                          -- Liste aller Tasten (mit LED-Slot)
leds.pos("a")                        -- -> x, y (Tasteneinheiten, für Wellen/Abstände)
leds.size()                          -- -> Breite, Höhe des Layouts
mouse.set(1, r, g, b)                -- 1 = Mausrad, 2 = Logo
keyboard.is_down("a")                -- -> true/false
color.hsv(h, s, v)                   -- h/s/v 0..1 -> r, g, b
time()   print(...)                  -- Sekunden seit Start / Meldung im Dialog
```

Sicherheit und Datenschutz: Skripte laufen in einer Sandbox (nur `base`, `table`, `string`, `math`, `utf8`, `coroutine`;
kein `io`, `os`, `require`, `load`) mit 150 ms Zeitlimit pro Aufruf. Solange ein Skript läuft, liest die App den globalen
Tastenzustand (down/up) per `GetAsyncKeyState`, um `on_key_down/up` auszulösen. Es wird nichts gespeichert oder gesendet;
ohne laufendes Skript wird nichts abgefragt. Tastennamen folgen der deutschen Belegung.

## Auto-Update
Beim Start fragt die App `releases/latest` dieses Repos ab. Ist eine neuere Version da, wird `rgb-studio.exe`
geladen und gegen `rgb-studio.exe.sha256` der Release geprüft. Erst auf Klick („Jetzt neu starten & aktualisieren“)
ersetzt sich die Exe selbst. Mit der Umgebungsvariable `RGB_STUDIO_AUTOUPDATE=1` passiert das ohne Klick.
Die Prüfsumme schützt vor beschädigten Downloads, nicht vor einer manipulierten Release.

## Bauen
Rust 1.100.1 ist per `rust-toolchain.toml` festgelegt (GPUI 0.3 braucht ein neueres Rust als 1.94).

```
cargo build --release
```

Neue Version veröffentlichen: Version in `Cargo.toml` erhöhen, dann mit gesetztem `GITHUB_TOKEN` (Recht `repo`) `./release.ps1` ausführen (braucht Inno Setup 6: `winget install JRSoftware.InnoSetup`).

## Quellen
Die Protokolle stammen aus offener Dokumentation: [OpenRazer](https://github.com/openrazer/openrazer) und
[OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) (Razer, ROCCAT Kone Pro Air), [g810-led](https://github.com/MatMoul/g810-led)
(Logitech G-Serie), [Solaar](https://github.com/pwr-Solaar/Solaar) (Logitech HID++, G515) und dem Linux-Treiber `hid-lg-g15.c` (Logitech G15/G11).
