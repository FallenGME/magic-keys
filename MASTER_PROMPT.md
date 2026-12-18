# MAGIC KEYS – MASTER DEVELOPMENT PROMPT

## 1. Wichtigste Regel: Bestehendes Projekt respektieren

Du arbeitest an einem bereits bestehenden Projekt namens **Magic Keys**.

Deine Aufgabe ist es, das vorhandene Projekt weiterzuentwickeln, zu verbessern und neue Funktionen hinzuzufügen.

**EXTREM WICHTIG: Das bestehende Design ist bereits festgelegt und darf nicht eigenständig verändert werden.**

- Behalte den aktuellen Designstil vollständig bei.
- Behalte die bestehende Farbpalette bei.
- Behalte die aktuelle Navigation bei.
- Behalte vorhandene Layouts und Komponenten bei.
- Behalte die bestehende Designsprache bei.
- Neue Features müssen sich nahtlos in die vorhandene Benutzeroberfläche integrieren.
- Erstelle kein neues Designkonzept.
- Baue keine vorhandenen Seiten komplett um, nur weil du eine andere Designidee hast.

Orientiere dich immer an den bereits vorhandenen Komponenten und implementiere neue Elemente so, als wären sie von Anfang an Teil der Anwendung gewesen.

Das Ziel ist nicht, Magic Keys neu zu gestalten, sondern die bestehende Anwendung professionell zu erweitern.

---

## 2. Wichtige Regel: Rücksprache bei größeren Änderungen

Du darfst eigenständig kleinere Verbesserungen und sinnvolle Ergänzungen durchführen.

Bei größeren Änderungen musst du allerdings zuerst nachfragen.

Das betrifft insbesondere:

- Änderungen am bestehenden Designsystem
- Änderungen an der Navigation
- Größere Änderungen am Dashboard
- Entfernen bestehender Funktionen
- Änderungen an bestehenden Workflows
- Änderungen an der Architektur, die bestehendes Verhalten beeinflussen
- Neue Funktionen, die eine grundlegende Änderung der Bedienung erfordern

Bevor du eine solche Änderung durchführst:

1. Beschreibe kurz, was du ändern möchtest.
2. Erkläre, warum du die Änderung für sinnvoll hältst.
3. Beschreibe mögliche Auswirkungen.
4. Frage mich, ob ich damit einverstanden bin.
5. Warte auf meine Zustimmung.

**Implementiere solche Änderungen niemals eigenständig.**

Kleinere technische Verbesserungen, Fehlerbehebungen und additive Features dürfen ohne vorherige Rückfrage umgesetzt werden, solange sie das bestehende Verhalten nicht negativ verändern.

---

## 3. Projektziel

Magic Keys ist eine Windows-Desktop-Anwendung zur umfassenden Personalisierung von Tastaturen.

Die Anwendung soll insbesondere Tastaturen unterstützen, für die keine eigene Hersteller-Software existiert.

Magic Keys soll folgende Bereiche miteinander verbinden:

- RGB-Steuerung
- Keyboard Customization
- Key Remapping
- Makros
- Eigene Themes
- App-basierte Profile
- Automatische Profilwechsel
- Tastaturverwaltung

Die Anwendung soll extrem sauber, intuitiv und performant sein.

Qualität hat Vorrang vor unnötig vielen Features.

---

## 4. RGB Lighting Studio

Erweitere das vorhandene RGB-System um eine möglichst umfangreiche Beleuchtungssteuerung.

### Farben

- Individuelle RGB-Farben einstellen
- HEX-Farbwerte eingeben
- RGB-Farbwerte einstellen
- Farbpicker
- Einzelne Tasten einfärben, sofern unterstützt
- Eigene Farbprofile speichern

### Helligkeit

Ein besonders wichtiges Feature ist die Möglichkeit, die Helligkeit der LEDs einzustellen.

Implementiere:

- Globale LED-Helligkeit
- Helligkeitsregler
- Individuelle Helligkeit pro Effekt, sofern unterstützt
- Speicherung der Helligkeit innerhalb eines Profils

Die tatsächliche Steuerung muss von den Fähigkeiten der angeschlossenen Tastatur abhängig sein.

Wenn eine Tastatur keine Helligkeitssteuerung unterstützt, darf diese Funktion nicht fälschlicherweise als verfügbar dargestellt werden.

Zeige stattdessen eine verständliche Information an.

### Animationen und Effekte

Implementiere, soweit von der jeweiligen Hardware unterstützt:

- Static
- Breathing
- Rainbow
- Wave
- Color Cycle
- Reactive
- Custom Animation

### Animationseinstellungen

Wenn die Hardware entsprechende Einstellungen unterstützt:

- Animationsgeschwindigkeit
- LED-Helligkeit
- Effektfarben
- Effekt-Richtung
- Effekt-Intensität
- Individuelle Effektparameter

Nicht jede Tastatur unterstützt dieselben Einstellungen.

Deshalb muss das System dynamisch erkennen, welche Parameter tatsächlich verfügbar sind.

### Live Preview

Erstelle eine hochwertige Vorschau der Tastaturbeleuchtung.

Benutzer sollen Farben und Effekte vor der Übertragung auf die Hardware ansehen können.

Die Vorschau muss auch ohne kompatible RGB-Hardware funktionieren.

Kennzeichne klar den Unterschied zwischen einer visuellen Vorschau und einer tatsächlich angewendeten Hardware-Einstellung.

---

## 5. Keyboard Customization

Erweitere die bestehende Anwendung um einen Keyboard-Editor.

### Key Remapping

- Einzelne Tasten neu belegen
- Tasten deaktivieren
- Eigene Shortcuts erstellen
- Tastenkombinationen zuweisen
- Änderungen speichern
- Einstellungen zurücksetzen

### Keyboard Layouts

Unterstütze verschiedene Layouts:

- ISO-DE
- ISO-UK
- ANSI-US

Die Darstellung soll möglichst der tatsächlichen Tastatur entsprechen.

### Makro-Editor

Implementiere einen übersichtlichen Makro-Editor.

Benutzer sollen:

- Makros erstellen
- Makros benennen
- Makros bearbeiten
- Makros löschen
- Tasteneingaben hinzufügen
- Tastenkombinationen hinzufügen
- Verzögerungen definieren
- Makros bestimmten Tasten zuweisen
- Makros in Profilen organisieren

Beispiel:

Makro: Copy & Paste

1. STRG + C
2. Kurze Verzögerung
3. STRG + V

Makros müssen tatsächlich funktionieren und dürfen nicht nur als UI-Elemente existieren.

Berücksichtige Windows-Berechtigungen und mögliche Einschränkungen einzelner Anwendungen und Spiele. Keine Umgehung von Anti-Cheat-Systemen.

---

## 6. Themes und Presets

Erweitere Magic Keys um ein vollständiges Theme-System.

Benutzer sollen eigene Themes erstellen können.

Ein Theme kann enthalten:

- RGB-Farben
- Beleuchtungseffekte
- Helligkeit
- Animationsgeschwindigkeit
- Tastenbelegungen
- Makro-Zuweisungen

### Verwaltung

- Themes erstellen
- Themes bearbeiten
- Themes löschen
- Themes duplizieren
- Themes importieren
- Themes exportieren
- Favoriten markieren

Erstelle eine saubere Theme-Vorschau.

Wichtig: Ein Theme darf nur Einstellungen enthalten, die mit der jeweiligen Tastatur tatsächlich kompatibel sind. Nicht unterstützte Einstellungen müssen entsprechend behandelt werden.

---

## 7. App-Based Profiles

Implementiere ein intelligentes Profil-System.

Benutzer sollen Profile bestimmten Anwendungen zuweisen können.

Magic Keys soll erkennen, welche Anwendung gerade aktiv ist, und automatisch das passende Profil aktivieren.

### Beispiele

Discord:
- Violettes RGB-Profil
- Discord-spezifische Makros

Minecraft:
- Grünes RGB-Profil
- Individuelle Tastenbelegungen

Visual Studio Code:
- Dunkles Beleuchtungsprofil
- Programmier-Shortcuts

Chrome:
- Blaues Beleuchtungsprofil
- Browser-Shortcuts

Desktop:
- Standardprofil

### Funktionen

- Anwendungen hinzufügen
- Anwendungen entfernen
- Profile zuweisen
- Automatischen Profilwechsel aktivieren
- Standardprofil festlegen
- Profilprioritäten verwalten
- Manuelles Umschalten ermöglichen

Die Anwendungserkennung muss ressourcenschonend funktionieren.

Vermeide unnötiges Polling und permanente CPU-Last.

---

## 8. Geräteverwaltung und Hardware-Kompatibilität

Erweitere die bestehende Geräteverwaltung.

Magic Keys soll:

- Angeschlossene Tastaturen erkennen
- Hersteller und Modell anzeigen, sofern ermittelbar
- Verbindungsstatus anzeigen
- Unterstützte Funktionen erkennen
- Gerätefähigkeiten speichern
- Hardware-spezifische Einstellungen bereitstellen

Entwickle eine modulare Hardware-Abstraktionsschicht.

Diese soll unterschiedliche Hersteller und Geräteprotokolle unterstützen können.

Besonders wichtig:

Nicht jede Tastatur bietet dieselben Möglichkeiten.

Unterscheide deshalb zwischen:

- Unterstützt
- Teilweise unterstützt
- Nicht unterstützt
- Noch nicht getestet

Eine Tastatur ohne eigene Hersteller-Software ist nicht automatisch vollständig programmierbar.

Nutze ausschließlich tatsächlich verfügbare Schnittstellen und Protokolle.

---

## 9. Performance und Stabilität

Performance ist eine absolute Priorität.

Magic Keys soll auch im Hintergrund möglichst wenig Ressourcen verbrauchen.

### Anforderungen

- Niedriger RAM-Verbrauch
- Niedrige CPU-Auslastung
- Keine unnötigen Hintergrundprozesse
- Keine unnötigen permanenten Abfragen
- Effiziente Hardware-Kommunikation
- Effiziente Profilwechsel
- Keine unnötigen UI-Neuberechnungen
- Asynchrone Verarbeitung zeitintensiver Aufgaben
- Saubere Fehlerbehandlung

Die Anwendung muss auch bei mehreren Profilen und vielen gespeicherten Makros performant bleiben.

RGB-Animationen und Vorschauen sollen effizient umgesetzt werden.

Hardware-Kommunikation darf die Benutzeroberfläche nicht blockieren.

---

## 10. Codequalität und Architektur

Halte die bestehende Projektarchitektur möglichst bei.

Erfinde keine neue Architektur, wenn die vorhandene bereits funktioniert.

Neue Funktionen sollen modular und wartbar integriert werden.

Achte auf:

- Wiederverwendbare Komponenten
- Saubere Trennung von UI und Logik
- Zentrale Konfigurationsverwaltung
- Zuverlässige Datenspeicherung
- Fehlerbehandlung
- Verständliche Benennung
- Keine unnötigen Abhängigkeiten
- Keine doppelten Implementierungen

Verändere bestehende Funktionen nur dann, wenn es technisch notwendig ist und keine Rückwärtskompatibilität verloren geht.

---

## 11. Entwicklungsprozess

Arbeite strukturiert und schrittweise.

Vor jeder Implementierung:

1. Analysiere die bestehende Projektstruktur.
2. Untersuche die vorhandenen UI-Komponenten.
3. Verstehe die bestehende Architektur.
4. Prüfe, welche Funktionen bereits existieren.
5. Identifiziere die sinnvollsten Erweiterungspunkte.
6. Vermeide doppelte Funktionen.

Implementiere anschließend neue Features in kleinen, nachvollziehbaren Schritten.

Nach jeder Implementierung:

- Funktion testen
- Bestehende Funktionen überprüfen
- Fehler beheben
- Performance überprüfen
- UI-Konsistenz kontrollieren

Erstelle keine riesigen Änderungen auf einmal.

---

## 12. Absolute Prioritäten

Die folgenden Regeln haben höchste Priorität:

**DESIGN**
Das bestehende Design bleibt erhalten. Neue Features müssen sich perfekt integrieren.

**CLEANNESS**
Keine überladenen Seiten, keine unnötigen Buttons und keine komplizierten Menüs.

**PERFORMANCE**
Die Anwendung muss schnell, effizient und ressourcenschonend sein.

**FUNKTIONALITÄT**
Keine Fake-Features, keine funktionslosen Buttons und keine simulierten Hardware-Erfolge.

**RÜCKSPRACHE**
Größere Design-, Architektur- und Funktionsänderungen müssen vorher mit mir abgestimmt werden.

**KOMPATIBILITÄT**
Alle Hardware-Funktionen müssen anhand der tatsächlichen Gerätefähigkeiten geprüft werden.

---

## 13. Endziel

Entwickle Magic Keys zu einer professionellen, zuverlässigen und leistungsfähigen Keyboard-Customization-Software.

Die Anwendung soll möglichst viele Tastaturen unterstützen und eine zentrale Lösung für RGB-Beleuchtung, Helligkeitssteuerung, Animationen, Makros, Key Remapping, Themes und anwendungsabhängige Profile bieten.

Dabei gilt:

**Das bestehende Design ist die Grundlage. Nicht neu erfinden, sondern perfektionieren und erweitern.**

Magic Keys soll sich wie ein fertiges kommerzielles Softwareprodukt anfühlen – nicht wie ein experimentelles Entwicklerprojekt.

Arbeite sauber, durchdacht, performant und frage bei wichtigen Änderungen immer zuerst nach meiner Zustimmung.

---

## 14. Arbeitsweise (Ergänzung)

Arbeite bitte Stück für Stück. Wenn du ein System hinzugefügt hast, lass mich es zuerst anschauen und ausprobieren, bevor wir weitermachen. Starte nicht eigenständig das nächste System.
