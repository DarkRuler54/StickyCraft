# StickyCraft 1.0.2 · Prüfbericht

**31. Dezember 2026 · Windows x64**  
Ausgangspunkt war der für GitHub vorbereitete Quellstand 1.0.1. Die 51 vorhandenen Rust-Tests bestanden bereits vor den Änderungen. Version 1.0.2 umfasst 32 zusätzliche Tests. **Alle 83 Tests bestanden im Entwicklungs- und im Freigabeprofil.** Die beiden Läufe prüfen dieselben Fälle.

## Tests mit der installierten App

Die Bedienungstests liefen mit dem regulären x64-Setup in einer separaten Windows Sandbox. Netzwerk, Mikrofon, Kamera und die gemeinsame Zwischenablage mit dem Host waren deaktiviert. Alle Notizen und Profile waren Testdaten. Die Skripte bedienten die sichtbaren Fenster mit Maus und Tastatur und prüften zusätzlich die gespeicherten Inhalte über die Windows-Datenschutz-API im Gastkonto.

| Prüfung | Beobachtung |
| --- | --- |
| Update von 1.0.1 | Die SHA-256-Prüfsumme der Profildatei vor und direkt nach dem Setup war identisch. Beim Öffnen stimmten Texte, Formatierungen, Bilder, Farben und Anheftungen aller 13 Testnotizen mit dem vorherigen Stand überein. |
| Tastatur und Fenster | Strg+W schloss nur den Zettel. Eine zweite gestartete Instanz verwendete die laufende App. Das Andocken, der Wechsel des Designs sowie Einstellungen für Farbe und Schriftgröße wurden geprüft. |
| Bearbeiten und Suchen | Eingaben mit Umlauten, Eurozeichen, japanischem Text und Emoji blieben erhalten. Fett, kursiv und unterstrichen wurden an den gespeicherten Zeichen geprüft. Die Suche öffnete mit der Eingabetaste den passenden Zettel. |
| Aufgaben | Eine Liste aus drei Einträgen wurde über die Werkzeugleiste und die Eingabetaste erstellt. Ein Klick in der Vorschau hakte gezielt die mittlere Aufgabe ab. |
| Bilder | PNG über den Dateidialog, vergrößerte Vorschau und Schließen per Esc gelangen. Strg+V und Umschalt+Einfg fügten je genau ein Bild ein. Auch beim Loslassen von Strg vor V erschien das Bild genau einmal. |
| Bildschirmaufnahme | Esc brach die Auswahl ohne neue Notiz ab. Ein von rechts unten nach links oben gezogener Ausschnitt ergab genau ein Bild mit 121 × 79 Pixeln. |
| Speicherfehler | Eine exklusiv gesperrte temporäre Datei verhinderte das Speichern. Der Zettel blieb offen, der bisherige Dateistand lesbar. Nach Freigabe speicherte das Schließen den vollständigen Text. |
| Beschädigte Datei | Ein künstlich beschädigtes Profil blieb beim fehlgeschlagenen Start unverändert. Nach manuellem Zurückkopieren der intakten Testdatei ließen sich alle elf damaligen Notizen wieder öffnen. |
| Export und Import | Die JSON-Ausgabe entsprach den gespeicherten Daten. Der Import in einen bestehenden Bestand ergänzte Kopien mit neuen Kennungen. Im ersten Durchlauf blieben elf wiederhergestellte Notizen nach dem Neustart erhalten. Im Abschlusstest wurden 13 Notizen exportiert, das Testprofil in der App geleert und alle 13 Notizen mit Text, Formatierung und Bildern erneut importiert. |
| Wiederholte Bedienung | Die Bildschirmaufnahme ließ sich nach Esc dreimal an derselben Mausposition starten. Auch der Löschdialog öffnete sich dreimal in Folge an derselben Stelle. Esc und die Eingabetaste bei vorausgewähltem Abbrechen ließen den Bestand unverändert. |

## Installation und Deinstallation

- Die installierte Programmdatei, die Datenschutzhinweise und beide Lizenzdateien stimmten per SHA-256 mit den vier Eingabedateien des Setups überein. Startmenü, optionale Desktopverknüpfung und Version im Deinstallationseintrag wurden geprüft.
- Der Versuch, Version 1.0.1 über 1.0.2 zu installieren, wurde abgewiesen. Programmversion und Profildatei blieben unverändert.
- Die Deinstallation entfernte Programm, Verknüpfungen und Registrierungseintrag. Die Prüfsummen von Testprofil und separatem Export änderten sich nicht.
- Nach einer Neuinstallation ohne Desktopverknüpfung standen die 13 Notizen wieder zur Verfügung. Auch die abschließende Deinstallation ließ Profil und Export bestehen.

## Zusätzliche automatisierte Prüfungen

- **Eingabereihenfolge.** Mehrere Tastendrücke in einem Bildaufbau, Auswählen mit sofortiger Formatierung, Einfügen und Rückgängigmachen, ein abgelegtes Bild beim Schließen sowie ausstehende Eingaben beim Ausblenden und Beenden.
- **Listen.** Gemischte Windows- und Unix-Zeilenumbrüche, Unicode vor Kontrollkästchen, bereits erledigte Aufgaben, Suchfeld bei 120 Punkten Fensterhöhe, Scrollposition, Trefferreihenfolge und Öffnen einer angehefteten Notiz aus 10.000 Zetteln.
- **Grenzwerte.** 160.000 Zeichen je Notiz, 10.000 Zeilen bei der Listenformatierung, 100.000 Notizen im Bestand und höchstens 32 gleichzeitig geöffnete Zettel. Die Tests prüfen unter anderem, dass abgewiesene Aktionen keine vorhandenen Inhalte oder den Wiederholen-Verlauf beschädigen.
- **Dateien.** Lange lokale Unicode-Pfade, gesperrte und nachträglich veränderte temporäre Dateien, abgebrochene Speichervorgänge, parallele Zugriffe, ungültige Sicherungen, UTF-8 mit Byte Order Mark und Schutz vor Überschreiben.
- **Grafik.** Transparenz beim Verkleinern, sehr schmale Bilder, fehlerhafte PNG-Endblöcke, JPEG-Ausrichtung, WebP, Bildgrenzen und synthetische Monitorgeometrien mit negativen Koordinaten.

## Bau und Paketkontrolle

Rustfmt und Clippy mit als Fehler behandelten Warnungen bestanden. Das Setup-Skript prüfte x64-Architektur, Versionsangaben, direkte DLL-Abhängigkeiten und lokale Pfade. Es entpackte die vier Nutzdateien in einem zusätzlichen Testlauf zweimal und verglich alle acht SHA-256-Werte. Die Lizenzhinweise wurden neu erzeugt und waren bytegleich mit dem vorherigen Stand. Der automatische Bildmodus startete mit leerer Liste, beendete sich selbst und legte im dafür vorgesehenen Testprofil keine Daten an.

## Grenzen

Die Windows-Tests wurden schrittweise während der Fehlerbehebung ausgeführt. Die letzte Installationsprüfung verwendete das ausgelieferte Setup. Die Sandbox nutzte die unbeaufsichtigte Installation. Die manuelle Windows-Rechteabfrage wurde nicht geprüft. Weitere Windows-Versionen, unterschiedliche physische Monitore, DPI-Wechsel, verschiedene Grafiktreiber und der Wechsel zwischen echten Windows-Konten sind nicht vollständig abgedeckt. Die Simulation von Dateisperren und beschädigten Dateien ersetzt keinen Stromausfalltest.

StickyCraft und das Setup sind unsigniert. Exportierte JSON-Dateien enthalten lesbare Daten. Hinweise zum Umgang mit Sicherungen stehen in der [Datenschutzerklärung](DATENSCHUTZ.md).
