# SpeedyPDF

Schneller, schlanker PDF-Editor für Windows, macOS, Linux, Android, iPhone und iPad – geschrieben in Rust (egui + PDFium).
Deutsch und Englisch (folgt der Systemsprache, umschaltbar im Katzen-Menü → Sprache).

## Funktionen

- **Ansehen**: fließendes Scrollen, Zoom (Strg+Mausrad, Strg ±, Strg+0 = Seitenbreite), Seitenleiste mit Vorschaubildern, Suche (Strg+F)
- **Text auswählen & kopieren** (Strg+C), Doppelklick wählt ein Wort, Strg+A die ganze Seite
- **Farbig markieren** (H): über Text ziehen – oder auf freier Fläche einen Bereich aufziehen; 5 Farben
- **Text einfügen** (T): klicken und tippen; Farbe, Größe, Fett; Doppelklick bearbeitet
- **Text ändern** (E): vorhandene Textzeile der PDF anklicken, ändern, Enter – für kleine Korrekturen
  wie Seitenzahlen; neuer Text in Helvetica/Times/Courier, kein automatischer Zeilenumbruch
- **Bilder einfügen**: Knopf „Bild“, Drag & Drop oder Strg+V aus der Zwischenablage
- **Stift** (P) für Freihand, **Abdecken** (W) für weiße Flächen
- **Elemente** verschieben, an der Ecke vergrößern, Strg+C / Strg+X / Strg+V, Entf
- **Bild aus der PDF kopieren**: Rechtsklick auf ein Bild in der PDF
- **Als Bild exportieren**: PNG/JPG, 72–600 dpi, alle/aktuelle/Bereich
- **Drucken** (Strg+P) mit Vorschau: Drucker und Druckereinstellungen, Seitenbereich, Kopien,
  Größe (große Seiten verkleinern / an Blatt anpassen / Originalgröße)
- **Formulare ausfüllen**: Felder sind hellblau hinterlegt – Textfeld anklicken und tippen (Tab springt
  zum nächsten Feld, Enter übernimmt, Esc bricht ab), Kontrollkästchen und Optionsfelder per Klick,
  Auswahllisten über ein Menü; Werte werden als echte Formularwerte gespeichert
- **Seiten sortieren**: Vorschaubilder in der Seitenleiste per Drag & Drop verschieben – oder „Seiten“ öffnen:
  Übersicht aller Seiten, mehrere wählen (Strg/Umschalt+Klick), ziehen, drehen, löschen, Reihenfolge umkehren
- **PDFs zusammenfügen**: Ebenen-Symbol oder mehrere PDFs ins Fenster ziehen, Reihenfolge festlegen, fertig
- **Seiten**: drehen, löschen, leere Seite, andere PDF einfügen (Rechtsklick auf Vorschaubild)
- Rückgängig/Wiederholen (Strg+Z / Strg+Y), passwortgeschützte PDFs, zuletzt geöffnete Dateien

Eingefügte Elemente bleiben bis zum Schließen bearbeitbar; beim Speichern werden sie fest in die PDF geschrieben
(Markierungen mit „Multiplizieren“, damit der Text darunter lesbar bleibt; Text mit eingebetteter Arial).

## Bauen

Voraussetzungen: Rust (MSVC), Visual Studio Build Tools (C++), Inno Setup 6.

```powershell
.\build-installer.ps1        # -> dist\SpeedyPDF-Setup-<version>.exe
cargo run -- datei.pdf       # Entwicklung (nutzt vendor\pdfium\pdfium.dll)
cargo test                   # Rundlauf-Test: Elemente schreiben, rendern, Text prüfen
```

Icon neu erzeugen (aus `assets/speedypdf.svg`): `cd tools/mkicon; cargo run --release`

## Android

Gleicher Rust-Code (Bibliothek `speedypdf`), angepasste Touch-Oberfläche: Werkzeuge unten,
Wischen scrollt, zwei Finger zoomen (rastet an der Seitenbreite kurz ein), Doppeltipp zoomt hinein
bzw. zurück, Vollbild zum Lesen (Leisten weg, „Zurück“ beendet es), langes Drücken öffnet das
Kontextmenü bzw. wählt ein Wort, lang drücken und ziehen wählt Text aus. Dateien über den Android-Dateiauswähler, Speichern zurück
an den Ursprungsort, „Teilen“, Drucken über den Android-Druckdienst, Bildexport in die Galerie
(Bilder/SpeedyPDF), „Öffnen mit SpeedyPDF“ aus anderen Apps.

Voraussetzungen: Android SDK (Plattform 36, Build-Tools, NDK 28), JDK 21, `cargo install cargo-ndk`,
Rust-Ziele `aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`.

```powershell
.\build-android.ps1 -Install     # Test-APK (x86_64) bauen und im Emulator starten
.\build-android.ps1 -Release     # Play-Store-Bundle: android\app\build\outputs\bundle\release\app-release.aab
```

Aufbau: `src/platform/android.rs` (JNI) ↔ `android/app/src/main/java/ch/sabineundmarc/speedypdf/MainActivity.java`.
Schriften für Android liegen in `assets/fonts` (Liberation Sans – metrisch identisch zu Arial –
und Material Icons, beide frei lizenziert).

## macOS

Gleicher Code und gleiche Oberfläche wie unter Windows, mit diesen Unterschieden (`src/macos.rs`):
Tastenkürzel mit ⌘ (die Hinweise in der Oberfläche zeigen ⌘/⇧), Drucken über den macOS-Druckdialog
(PDFKit, mit Vorschau), Dateien aus dem Finder öffnen (Doppelklick, „Öffnen mit“, aufs Dock-Symbol ziehen),
⌘Q fragt bei ungespeicherten Änderungen nach. Word-Dokumente werden mit LibreOffice umgewandelt, falls installiert.
Symbole: Material Icons; Text in PDFs: Arial des Systems.

Gebaut wird normalerweise in GitHub Actions (Actions → „macOS-DMG“ → Run workflow): Tests, Universal-App,
Developer-ID-Signatur, Notarisierung; die DMG liegt danach als Artefakt beim Lauf. Benötigte Secrets stehen im
Kopf von `.github/workflows/macos.yml`. Ohne Zertifikat entsteht eine unsignierte Testversion.

Lokal auf einem Mac: Xcode, Rust, Zertifikat „Developer ID Application“, gespeicherte Notarisierungs-Zugangsdaten
(Anleitung im Kopf von `build-mac.sh`).

```bash
./build-mac.sh --dev    # nur bauen: target/mac/SpeedyPDF.app (zum Testen auf diesem Mac)
./build-mac.sh          # signiert + notarisiert: dist/SpeedyPDF-<version>.dmg
```

Das Skript lädt PDFium (gleicher Build wie unter Windows, Universal arm64 + x86_64) nach `vendor/pdfium-mac`.
Für `cargo run` auf dem Mac muss es einmal gelaufen sein.

## iPhone und iPad (iOS)

Gleicher Code und gleiche Touch-Oberfläche wie unter Android (`cfg(mobile)`), angebunden über UIKit
(`src/platform/ios.rs`): Dateiauswahl mit Zurückschreiben an den Originalort, „Sichern in Dateien“, Teilen,
Drucken über AirPrint, Zwischenablage, Bildschirmtastatur, PDFs aus der Dateien-App und „Öffnen in …“ öffnen.
Exportierte Bilder landen im App-Ordner (Dateien › SpeedyPDF › Bilder). Darstellung mit Metal (wgpu statt OpenGL).
Mindestens iOS 17 (wie das PDFium-Framework).

Gebaut wird in GitHub Actions (Actions → „iOS“ → Run workflow): Simulator-App mit Startprobe auf iPhone und iPad
(Bildschirmfotos und Protokoll als Artefakt). Mit „testflight“ wird zusätzlich die Geräte-App signiert und zu
App Store Connect hochgeladen; die nötigen Secrets stehen im Kopf von `.github/workflows/ios.yml`.

```bash
./build-ios.sh sim       # target/ios-sim/SpeedyPDF.app für den Simulator
./build-ios.sh device    # dist/SpeedyPDF-<version>.ipa (Zertifikat „Apple Distribution“ + Profil nötig)
```

Prüfen ohne Mac: `cargo check --target aarch64-apple-ios` funktioniert auch unter Windows.

## Linux

Gleicher Code wie unter Windows. Drucken über CUPS (`lpstat`/`lpoptions`/`lp`, `src/print/cups.rs`) mit
dem eigenen Druckdialog samt Vorschau; Papier wird direkt im Dialog gewählt. Schriften über fontconfig,
Standardprogramm über `xdg-mime`, Rückfrage bei ungespeicherten Änderungen über `zenity` oder `kdialog`,
Word-Dateien über LibreOffice. Läuft unter Wayland und X11.

Gebaut wird in GitHub Actions (Actions → „Linux-Pakete“ → Run workflow) auf Ubuntu 22.04: Tests, AppImage,
.deb und eine Startprobe mit Bildschirmfoto. Lokal auf Linux (Rust, curl, dpkg-deb):

```bash
./build-linux.sh        # dist/SpeedyPDF-<version>-x86_64.AppImage und dist/speedypdf_<version>_amd64.deb
```

Das Skript lädt PDFium (gleicher Build wie unter Windows) nach `vendor/pdfium-linux`; für `cargo run` unter
Linux muss es einmal gelaufen sein. Das AppImage legt beim Festlegen als Standardprogramm selbst einen
Menüeintrag in `~/.local/share/applications` an.

## Standardprogramm

Der Installer registriert SpeedyPDF für `.pdf` und bietet am Ende „Als Standard-PDF-Programm festlegen“ an.
Windows erlaubt Programmen nicht, sich selbst zum Standard zu machen – es öffnet sich daher die Seite
*Einstellungen → Standard-Apps → SpeedyPDF*, dort bei `.pdf` SpeedyPDF auswählen.
Jederzeit erneut über ☰ → „Als Standard-PDF-Programm festlegen“ oder `SpeedyPDF.exe --set-default`.

## Lizenzen

PDFium (`vendor/pdfium`, Build chromium/8125 von bblanchon/pdfium-binaries): BSD-3-Clause/Apache-2.0, siehe `vendor/pdfium/LICENSE.txt`.
