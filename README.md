# RGB Studio

Kleine Per-Key-RGB-Steuerung für Windows, gebaut mit Rust und [GPUI](https://crates.io/crates/gpui).

| Gerät | Protokoll | Stand |
|---|---|---|
| Razer Ornata V2 (`1532:025d`) | Razer Chroma (Extended Matrix) | Gerät antwortet korrekt, LED-Slots per Auto-Scan prüfen |
| ISY IGK-6500 (`258A:017E`) | Sinowealth, Report 6 | aus einem früheren Python-Tool übernommen, ungetestet |
| ROCCAT Kone Pro Air (Kabel `1E7D:2C92`, Dongle `2C8E`) | Direktmodus, 2 LEDs | ungetestet |

## Bedienung
- **Scannen** sucht angeschlossene Geräte; im Dropdown wählst du Tastatur und Maus.
- Tasten per Klick/Ziehen färben, Rechtsklick = aus.
- **LED-Positionen prüfen**: Slot testen und Tasten zuweisen, oder **Auto-Scan** (die leuchtende Taste drücken).
  Die Zuordnung wird in `map_<gerät>.json` neben der Exe gespeichert.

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

Neue Version veröffentlichen: Version in `Cargo.toml` erhöhen, dann mit gesetztem `GITHUB_TOKEN` (Recht `repo`) `./release.ps1` ausführen.

## Quellen
Die Protokolle stammen aus offener Dokumentation: [OpenRazer](https://github.com/openrazer/openrazer) und
[OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) (Razer, ROCCAT Kone Pro Air).
