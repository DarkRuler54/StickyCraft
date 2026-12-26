# StickyCraft 1.0.1 · Prüfbericht

**Stand 26. Dezember 2026, Windows x64.** 51 automatisierte Prüfungen bestanden im Entwicklungs- und Freigabeprofil. Die statische Rust-Prüfung mit Clippy und als Fehler behandelten Warnungen bestand. Die Tests verwendeten künstliche Inhalte und separate Testordner.

## Schwerpunkt dieser Version

- Ein Erststart und der automatische Bildmodus beginnen ohne Notizen. Der Klick auf das Stiftsymbol erzeugte den ersten leeren Zettel. Nach dem Speichern und Wiederöffnen stand nur der selbst eingegebene Text in der Liste.
- Ein verschlüsselter Testbestand mit den Beispielen aus Version 1.0.0 wurde zweimal geöffnet. Die unveränderten Beispiele verschwanden beim ersten Durchlauf. Der zweite Durchlauf erforderte keine weitere Bereinigung. Einstellungen, geänderte Aufgaben und Bilder blieben erhalten.
- Sieben Varianten schützten eigene oder veränderte Zettel vor einer irrtümlichen Entfernung, darunter gleicher Wortlaut ohne Beispielmarkierung, geänderte Formatierung und eine hinzugefügte Grafik.
- Der Import eines alten JSON-Exports übernahm nur den eigenen Zettel und behielt die bereits vorhandenen Notizen. Eine alte Sicherung mit ausschließlich unveränderten Beispielen fügte nichts hinzu.
- Zwei simulierte lokale Profile mit Unicode-Ordnernamen wurden getrennt beschrieben, wieder geöffnet und geleert. Beide Tests liefen unter demselben Windows-Konto. Ein Wechsel zwischen zwei echten Windows-Konten wurde nicht geprüft.
- 25 Zettel wurden nacheinander angelegt, beschrieben, geschlossen, wieder geladen und einzeln gelöscht. Die Liste blieb nach dem Neustart leer. Das vollständige Zurücksetzen entfernte den Suchverlauf, offene Zustände und Benutzereinstellungen.
- Die Prüfung simulierter Schreibfehler und defekter Dateien schützte die bestehende Datei. Das Programm weicht bei einem ungeeigneten Profilordner auf keinen gemeinsamen Speicherort aus.

## Geprüfte Abläufe

| Bereich | Ergebnis |
|---|---|
| Fensterstart | Craft Anything hat die App über den Bildmodus gestartet, eine leere Notizliste mit 360 × 691 Bildpunkten und dem Zähler 0 angezeigt und den Test beendet. Die Aufnahme wurde visuell geprüft. |
| Liste | Simulierte Klicks und Tastatureingaben prüfen neue Zettel, Suche, Esc, Farbfilter, Menü, Checklisten, Einstellungen und das Ein- und Ausblenden aller Zettel. |
| Einzelne Zettel | Die echten egui-Bedienfunktionen erhielten simulierte Maus- und Tastaturereignisse. Zwei getrennte Fensterkontexte behielten ihren Text und ihre Position. Ein Zettel ließ sich unabhängig schließen. |
| Texte | Formatierung, deutsche Tastenkürzel, Rückgängig, Wiederholen, Einfügen, Ausschneiden, Sonderzeichen, ein Test mit 2.500 gemischten Änderungen und einer mit 10.000 Listenzeilen bestanden. |
| Speicherung | Windows hat den Testbestand über DPAPI verschlüsselt und erneut entschlüsselt. Nach dem Schließen des Speichers wurden Text, Bild, Formatierung, Fensterposition und Anheftung wieder geladen und nach einer Löschung erneut kontrolliert. |
| Störungen | Paralleler Zugriff, defekte Daten, verwaiste temporäre Dateien, abgebrochene Erst- und Folgespeicherungen, externe Änderungen und ein überlanger Einfügeversuch wurden geprüft. |
| Übertragung | JSON-Export, Schutz vor Überschreiben, sichere Fehlerbehandlung bei ungültigen Importen und Vergabe neuer Kennungen bestanden. |
| Bilder | PNG, JPEG, WebP, Drehung nach EXIF, Entfernung von Metadaten, Größenbegrenzung und ungültige Daten wurden geprüft. Auswahlecken und Farbumwandlung nutzten synthetische Bilddaten. |
| Verteilung | Architektur, Version und direkte DLL-Abhängigkeiten wurden für App und Setup geprüft. Es wurde keine separat benötigte C++-Laufzeit erkannt. Eine isolierte Testvariante hat vier Dateien in einen leeren Ordner und danach über simulierte Altdateien entpackt. Alle acht SHA-256-Vergleiche waren erfolgreich. Die getrennte Profildatei blieb bei beiden Durchläufen unverändert. |
| Lokale Pfade | Die Freigabe wurde mit neutralen Compilerpfaden erstellt. Die nachgelagerte Prüfung fand keine lokalen Profil- oder Projektpfade in den geprüften Auslieferungsdateien. |

## Änderungen in 1.0.1

- Letzter Tastendruck und Einfügen wurden gemeinsam mit Strg + W im selben Fensterdurchlauf getestet. Der Editor verarbeitet jetzt beide vor dem Schließen.
- Eine Löschung wird erst nach erfolgreichem Speichern in der Notizliste sichtbar. Nach einem Schreibfehler ließ sie sich erneut ausführen.
- Die bisherige Schaltfläche für das Entfernen der Beispiele entfällt. Der Profilordner lässt sich in den Einstellungen kopieren.

## Weiterhin geprüfte Korrekturen

- Menüs blieben nach dem Öffnen nicht sichtbar. Der öffnende Klick schließt das Menü jetzt nicht mehr.
- Beim dauernden Tippen wurde der Speicherzeitpunkt verschoben. Die erste Änderung startet nun ein festes Zeitfenster von 320 ms. Beim Schließen wird erneut gespeichert.
- Ein zu langer eingefügter Text konnte abgeschnitten werden. Der Editor lehnt ihn vor dem Ersetzen der Auswahl ab und zeigt die Grenze an.
- Die Fensteraktivierung und die deutschen Tastenkürzel wurden korrigiert. Die Zwischenablage bietet auch einen direkten Befehl für Bilder.
- Umfangreiche Listen werden in einem Durchgang formatiert. Die Wiederherstellung begrenzt die Zahl gleichzeitig geöffneter Zettel.
- Der lokale Benutzername in eingebetteten Rust-Diagnosepfaden wurde durch neutrale Pfade ersetzt.

## Grenzen der Prüfung

Es gab kein freigegebenes Referenzbild für einen Pixelvergleich. Ein vollständiger Vergleich mit einer laufenden Referenzanwendung wurde nicht durchgeführt.

Die Bedienungstests simulierten Eingaben. Das tatsächliche Verschieben zwischen mehreren physischen Monitoren, das Fotografieren eines realen Desktops, die Systemzwischenablage und das Verhalten bei verschiedenen Grafikkarten wurden nicht vollständig live verifiziert. Der integrierte Bildtest von Craft Anything war erfolgreich.

Das reguläre Setup fordert über die Inno-Einstellung für Administratorrechte eine Erhöhung an. Geprüft wurde die Entpackung der zugehörigen Nutzdateien in einer Testvariante ohne Systemänderungen. Eine echte Installation, das Bestätigen der Windows-Rechteabfrage, ein Update und die Deinstallation auf einem frischen PC stehen aus. Die [Anleitung für ein separates Testsystem](installer/README.md) dokumentiert diese Schritte. App und Setup sind unsigniert.

Für den konkreten Einsatz liegt keine rechtliche Prüfung der DSGVO-Konformität vor. Die lokalen Schutzmaßnahmen und verbleibenden Verantwortlichkeiten sind in den [Datenschutzhinweisen](DATENSCHUTZ.md) beschrieben.
