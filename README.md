# StickyCraft

**Deutsch** · [English](README.en.md) · [Installation](#installieren) · [Datenschutz](DATENSCHUTZ.md) · [MIT-Lizenz](LICENSE)

Private, farbige Haftnotizen für Windows 10 und 11 (x64). StickyCraft läuft eigenständig und offline. Alle Funktionen sind kostenlos. Die App benötigt weder Office noch ein Online-Konto.

![StickyCraft mit vier farbigen Beispielnotizen für Einkauf, Teamrunde, Radtour mit Karte und Geburtstagsfeier](docs/StickyCraft-Notes.png)

## Neu in Version 1.0.2

- **Speichern und Schließen.** StickyCraft verarbeitet ausstehende Eingaben vor dem Schließen. Scheitert das Speichern eines Zettels beim Schließen, bleibt er offen. Behebe die Ursache und drücke **Strg + S** im Zettel oder in der Notizliste.
- **Checklisten und Formatierung.** Beim Erweitern einer Checkliste bleiben erledigte Aufgaben abgehakt. Die Vorschau berücksichtigt auch Windows-Zeilenumbrüche. Rückgängig trennt eingefügten Text von der vorherigen Eingabe.
- **Bilder und Sicherungen.** Bilder aus der Zwischenablage lassen sich auch dann einfügen, wenn du Strg zuerst loslässt. Der Import liest UTF-8-Dateien mit und ohne Byte Order Mark. Weitere Änderungen stehen im [Changelog](CHANGELOG.md).
- **Bestätigungen.** Bei Warnungen ist **Abbrechen** vorausgewählt. Drücke **Esc** zum Abbrechen oder wähle **OK** zum Fortfahren.

## Erste Schritte

Beim ersten Start ist die [Notizliste leer](docs/StickyCraft.png). Klicke auf **Neue Notiz**, auf das Stiftsymbol oder drücke **Strg + N**.

Beim Update von Version 1.0.0 und beim Import alter Sicherungen entfernt StickyCraft nur die als Beispiele markierten, unveränderten Originalzettel. Eigene Zettel und bearbeitete Beispiele bleiben erhalten. Bei einem Speicherfehler bleibt ein zum Löschen ausgewählter Zettel sichtbar. Beim schnellen Schließen verarbeitet der Editor die letzte Eingabe vor dem Speichern.

Der persönliche Speicherordner ist **%LOCALAPPDATA%\StickyCraft**. Unter Einstellungen kannst du die Ordneradresse kopieren und im Explorer einfügen. Dieser Ordner gehört zum aktuell angemeldeten Windows-Konto. Die Installation hat einen eigenen Ordner unter Programme.

## Installieren

**Update von 1.0.1.** Beende StickyCraft über **Meine Notizen → … → StickyCraft beenden**. Du kannst das neue Setup direkt über die vorhandene Installation ausführen. Deine Notizen bleiben im bisherigen Profil. Ein zusätzlicher Import würde Kopien anlegen.

1. Starte `StickyCraft-Setup-1.0.2-x64.exe` und bestätige die Windows-Abfrage für Administratorrechte.
2. Übernimm den vorgeschlagenen Programmordner und wähle bei Bedarf die Desktopverknüpfung.
3. Öffne StickyCraft im Startmenü. Die App selbst läuft mit normalen Benutzerrechten.

Das Setup enthält die Anwendung, die Datenschutzhinweise und die Lizenztexte. Die C-Laufzeit ist statisch eingebunden. Für die Anzeige braucht Windows einen funktionierenden OpenGL-Grafiktreiber. Das Setup ist nicht digital signiert. Du kannst die SHA-256-Prüfsumme der Setup-Datei vor dem Start mit dem Eintrag in `SHA256SUMS.txt` vergleichen.

## Haftnotizen im Alltag

- Über **Neue Notiz** öffnest du einen Zettel. Verschiebe ihn an der oberen Leiste und ändere die Größe an den Rändern.
- Klicke in der Liste auf eine Karte, um den Zettel zu bearbeiten. Seine erste Zeile dient als Überschrift der Vorschau. Die Suche prüft den ganzen Text. Über den Regler neben der Suche kannst du nach Farbe filtern.
- Über **…** wählst du eine der sieben Farben, kopierst den Text oder löschst die Notiz. Die Stecknadel hält den Zettel im Vordergrund und sortiert ihn oben in der Liste ein.
- Markiere Text zum Formatieren. Die letzten Schaltflächen der unteren Leiste fügen Aufzählungen, Aufgaben und Bilder ein. Hake Aufgaben direkt in der Liste oder im Zettel ab. Eingabe setzt eine Liste fort. Eine weitere Eingabe auf einem leeren Listenpunkt beendet sie.
- Über **Screenshot** ziehst du einen Bildschirmbereich auf. Esc bricht den Vorgang ab. Die App übernimmt den gewählten Bereich als Bild in eine neue Notiz.
- Ein Klick auf das Kreuz eines Zettels schließt nur sein Fenster. Bei offenen Zetteln minimiert das Kreuz der Liste die Übersicht. **Meine Notizen → … → StickyCraft beenden** beendet die gesamte Anwendung.
- Über das Zahnrad lassen sich das dunkle Design, die Schriftgröße, die Standardfarbe und die Wiederherstellung offener Fenster einstellen.

| Taste | Funktion |
|---|---|
| Strg + N | Neue Notiz |
| Strg + F | Liste durchsuchen |
| Strg + H | Vom Zettel zur Liste wechseln |
| Strg + W | Zettelfenster schließen |
| Strg + D | Notiz löschen |
| Strg + S | Sofort speichern oder nach einem Fehler erneut versuchen |
| Strg + V, Umschalt + Einfg | Text oder ein Bild aus der Zwischenablage einfügen |
| Strg + B, I, U, T | Fett, kursiv, unterstrichen, durchgestrichen |
| Strg + Umschalt + F, K, U | Fett, kursiv, unterstrichen |
| Strg + Umschalt + L | Aufzählung |
| Strg + Z, Y | Rückgängig, wiederholen |

## Daten übertragen

Die Notizen werden automatisch verschlüsselt im Windows-Profil gespeichert. **Einstellungen → Exportieren** legt eine **unverschlüsselte** JSON-Datei an. Wähle dafür einen geschützten Ordner und einen neuen Dateinamen. **Importieren** fügt die Zettel mit neuen Kennungen zur bestehenden Liste hinzu. Wiederholte Importe erzeugen weitere Kopien. Die Einstellungen des Zielgeräts bleiben erhalten.

Die Deinstallation lässt deine Notizen bestehen. Zum Löschen des Bestands verwende vorher **Einstellungen → Alle Daten löschen**. Siehe [Datenschutz](DATENSCHUTZ.md).

### Technische Grenzen

Bis zu 100.000 Notizen, 32 Zettelfenster gleichzeitig, 160.000 Zeichen je Notiz und insgesamt 60 MiB eingebettete PNG-Bilddaten. Unterstützt werden PNG, JPEG und WebP bis 20 MiB, 8.192 Pixel je Seite und 24 Megapixel. Für die dekodierten Bilddaten gilt zusätzlich eine Grenze von 128 MiB je Bild. Bilder werden auf eine maximale Kantenlänge von 2.048 Pixeln verkleinert. Für die lokale Datei und für JSON-Sicherungen gelten jeweils höchstens 256 MiB. Beim Andocken orientiert sich die Liste am primären Windows-Arbeitsbereich.

## Aus dem Quellcode bauen

Benötigt werden eine aktuelle Rust-Toolchain für x86_64-pc-windows-msvc mit den C++-Buildtools und dem Windows SDK. Der Erstbau bezieht die in Cargo.lock angegebenen Pakete. Öffne eine PowerShell im entpackten Projektordner.

```powershell
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
.\target\debug\StickyCraft.exe --screenshot shots\now.png
```

Der Bildtest startet mit leerer Liste ohne Zugriff auf den Profilspeicher und beendet sich nach etwa 120 Einzelbildern selbst. Für ein verteilbares Setup sind zusätzlich Inno Setup 7 und Python ab 3.11 erforderlich.

```powershell
python scripts/notices.py
python installer/build.py --test
python scripts/package.py
```

Der erste Befehl erzeugt die Lizenzhinweise mit den lokalen Cargo-Quellen und der Rust-Komponente rust-docs. Das Setup-Skript erstellt die Freigabe mit neutralen Quellpfaden. Das Paket-Skript schreibt ein Quellarchiv und Prüfsummen in den Ordner dist. Details stehen in der [Setup-Anleitung](installer/README.md) und im [Testbericht](TESTBERICHT.md).

## Lizenz

Der eigene Code ist unter der [MIT-Lizenz](LICENSE) veröffentlicht. Für Bibliotheken und eingebettete Schriften gelten die [Drittlizenzen](THIRD_PARTY_NOTICES.txt). Weitere Angaben stehen in den [Mitwirkenden- und Werkzeughinweisen](CREDITS.md).
