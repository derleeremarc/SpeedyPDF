# Play Console – Antworten für SpeedyPDF

Alles abgeleitet aus dem tatsächlichen Verhalten der App (geprüft: das APK fordert
keine Internet-Berechtigung an, keine Analyse-/Werbe-SDKs).

## Datenschutzerklärung
URL der veröffentlichten Seite `datenschutz.html` (Platzhalter für Name/Adresse/E-Mail vorher ausfüllen).

## App-Zugriff
„Alle Funktionen sind ohne besonderen Zugriff verfügbar“ (kein Login).

## Werbung
„Nein, meine App enthält keine Werbung.“

## Einstufung des Inhalts (Fragebogen)
- Kategorie: Dienstprogramm, Produktivität, Kommunikation oder Sonstiges
- Gewalt, Sexualität, Sprache, Drogen, Glücksspiel: jeweils **Nein**
- Nutzer können miteinander interagieren / Inhalte teilen: **Nein**
  (Teilen geschieht nur über Androids Teilen-Funktion an andere Apps)
- Standort teilen: **Nein**

## Zielgruppe
Altersgruppe **18 und älter** (vermeidet die Zusatzanforderungen für Apps für Kinder).
„App könnte Kinder ansprechen“: Nein.

## Datensicherheit
- Erfasst oder teilt deine App erforderliche Nutzerdaten? → **Nein**
- (Damit entfallen die Fragen zu Verschlüsselung und Löschanfragen.)

## Behördliche Apps / Finanzfunktionen / Gesundheit
Jeweils **Nein**.

## Store-Einstellungen
- App-Kategorie: **Produktivität**
- Tags (optional): PDF, Dokumente, Produktivität
- E-Mail-Adresse für den Store-Eintrag: eure Kontaktadresse

## Store-Eintrag
- Texte: `listing-de.md` (Standardsprache) und `listing-en.md` (Übersetzung „Englisch (USA)“ bzw. „Englisch (UK)“)
- App-Symbol: `playstore-icon-512.png`
- Feature-Grafik: `feature-graphic-de.png` / `feature-graphic-en.png`
- Smartphone-Screenshots: `screenshots/de/*` bzw. `screenshots/en/*` (1080×2160)

## Hinweis beim Hochladen
„There is no deobfuscation file …“ – kann ignoriert werden: Der Java-Teil wird nicht
mit R8/ProGuard verschleiert, die App besteht im Wesentlichen aus Rust-Code.
