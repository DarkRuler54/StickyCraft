# Windows-Setup bauen und prüfen

Für den Bau unter Windows x64 werden die Rust-MSVC-Toolchain mit C++-Buildtools, Python ab 3.11 und Inno Setup 7 benötigt. Das ausgelieferte Setup braucht diese Werkzeuge nicht.

Aus dem Ordner mit der Cargo-Projektdatei ausführen.

```powershell
python installer/build.py --test
```

Bei einer abweichenden Inno-Installation kann man den vollständigen Pfad zu ISCC.exe mit `--compiler` angeben. Die Versionsnummer stammt aus Cargo.toml. Die Dateiversion der Programmdatei muss dazu passen.

Das Skript baut die freizugebende Version mit neutralen Quellpfaden. Es bricht ab, wenn in einer auszuliefernden Datei ein lokaler Projekt-, Cargo- oder Benutzerpfad erkennbar ist. Die Prüfung liest Architektur, Version und direkt eingebundene Bibliotheken von Anwendung und Setup aus. Sie weist getrennt zu installierende Visual-C++-Laufzeitbibliotheken und lokal fehlende DLLs zurück. Sie erkennt keine erst zur Laufzeit geladenen Bibliotheken.

Mit `--test` entsteht zusätzlich ein temporäres Prüfprogramm. Es entpackt die vier Dateien in einen isolierten Unterordner, ohne Installationseintrag, Verknüpfungen oder erhöhte Rechte. Das Skript prüft einen leeren Ordner und einen mit simulierten Altdateien. Es vergleicht nach jedem Durchlauf Namen und SHA-256-Prüfsummen mit den Eingabedateien und stellt sicher, dass ein getrenntes Testprofil unverändert bleibt. Nur die reguläre Installation wird in `dist` abgelegt. Das Skript führt sie nicht aus.

## Ergänzende Prüfung auf einem frischen Testsystem

1. Das Setup als Standardbenutzer starten. Die Rechteabfrage abbrechen und prüfen, dass keine Installation entstanden ist.
2. Den Vorgang wiederholen und die Rechte freigeben. Den vorgeschlagenen Programmordner und die optionale Desktopverknüpfung prüfen.
3. StickyCraft über das Startmenü ohne Erhöhung starten. Offline eine Notiz erstellen, die App beenden und die Notiz erneut öffnen.
4. Das Setup erneut ausführen und prüfen, ob die Notiz unverändert bleibt und weiterhin nur ein Eintrag unter „Installierte Apps“ erscheint.
5. Über die Windows-Einstellungen deinstallieren. Programm und Verknüpfungen sollen verschwinden. Die persönlichen Notizen bleiben erhalten. Wer sie entfernen möchte, löscht sie vor der Deinstallation in der Anwendung.

Die reguläre Installation verlangt über Inno Setups Einstellung `PrivilegesRequired=admin` erhöhte Rechte. Der erste Prozess startet im Kontext des aufrufenden Kontos und fordert die Rechte über Windows an. Das Setup startet die Anwendung nach der Installation nicht automatisch.
