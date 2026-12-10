# SpeedyPDF – Website

Statische Website (Deutsch/Englisch) für https://speedypdf.sabineundmarc.ch – keine Datenbank, kein PHP,
keine Cookies, keine externen Inhalte. Alles, was ausgeliefert wird, liegt in `public/`.

```
public/
  index.html              Startseite Deutsch (englischsprachige Browser werden beim Erstbesuch auf /en/ geleitet)
  en/index.html           Startseite Englisch
  datenschutz/            Datenschutz & Disclaimer (DE)  -> Play-Console-URL: https://speedypdf.sabineundmarc.ch/datenschutz/
  en/privacy/             Privacy & Disclaimer (EN)
  download/               Windows-Installer
  img/ assets/            Screenshots (WebP), Logo, CSS, JS, Material-Icons-Schrift
  404.html robots.txt sitemap.xml web.config (nur für IIS)
server/                   docker-compose.yml, nginx-docker.conf, Caddyfile-Block (+ nginx-Variante)
deploy.ps1                Hochladen und Container starten
```

## Kontaktangaben

Stehen in `public/datenschutz/index.html` und `public/en/privacy/index.html` unter «Verantwortlich» / «Responsible»
(derzeit Name, PLZ/Ort und E-Mail). Sobald ein Postfach da ist, dort die Postadresse ergänzen.

## Auf den Server bringen (Linux, Caddy in Docker)

Die Website läuft in einem eigenen kleinen nginx-Container (`speedypdf-web`) ohne offenen Port.
Der bestehende Caddy-Container leitet `speedypdf.sabineundmarc.ch` an ihn weiter und holt das HTTPS-Zertifikat.
DNS (A-Eintrag auf den Server) ist gesetzt, Ports 80/443 bedient Caddy bereits.

**1. Docker-Netz von Caddy herausfinden** (auf dem Server):

```bash
docker ps --format '{{.Names}}'                       # Name des Caddy-Containers
docker inspect <caddy-container> --format '{{range $k,$v := .NetworkSettings.Networks}}{{$k}} {{end}}'
```

Den angezeigten Netznamen in `server/docker-compose.yml` bei `name: caddy` eintragen.

**2. Hochladen und starten** (auf dem Windows-PC, im Ordner `website`):

```powershell
.\deploy.ps1 -Server <benutzer>@<server>
```

Das kopiert alles nach `/opt/speedypdf` (der Benutzer braucht dort Schreibrechte und Docker-Rechte,
sonst `-Pfad` auf einen Ordner im Home-Verzeichnis setzen) und startet den Container.

**3. Caddy einrichten:** den Block aus `server/Caddyfile` in die Caddyfile deines Caddy-Containers einfügen, dann:

```bash
docker exec -w /etc/caddy proxy-caddy-1 caddy reload
```

Danach ist die Seite unter https://speedypdf.sabineundmarc.ch erreichbar. Spätere Änderungen: einfach
`deploy.ps1` erneut ausführen.

**Server-Logs:** Die Datenschutzerklärung sagt, dass Protokolle nach spätestens 30 Tagen gelöscht werden.
Docker-Logs ggf. begrenzen (z. B. in `/etc/docker/daemon.json`: `"log-opts": {"max-size": "10m", "max-file": "3"}`).

(Für andere Server liegen in `server/` noch eine nginx-Konfiguration und in `public/` eine `web.config` für IIS.)

## Neue Windows-Version

1. `build-installer.ps1` bauen, neue `SpeedyPDF-Setup-x.y.z.exe` nach `public/download/` kopieren (alte löschen).
2. In `index.html` und `en/index.html` Dateiname, Version, Grösse und SHA-256 anpassen
   (PowerShell: `Get-FileHash .\SpeedyPDF-Setup-x.y.z.exe`).

## Neue Mac-Version

1. GitHub → Actions → „macOS-DMG“ → Run workflow; die DMG liegt danach als Artefakt beim Lauf
   (Grösse und SHA-256 stehen auch im Protokoll des Schritts „Bauen, signieren, notarisieren“).
2. `SpeedyPDF-x.y.z.dmg` nach `public/download/` kopieren (alte löschen).
3. In `index.html` und `en/index.html` im Abschnitt `#mac` Dateiname, Version, Grösse und SHA-256 anpassen.

## Neue Linux-Version

1. GitHub → Actions → „Linux-Pakete“ → Run workflow; AppImage und .deb liegen danach als Artefakt beim Lauf
   (Grössen und SHA-256 stehen im Protokoll des Schritts „AppImage und .deb bauen“).
2. `SpeedyPDF-x.y.z-x86_64.AppImage` und `speedypdf_x.y.z_amd64.deb` nach `public/download/` kopieren (alte löschen).
3. In `index.html` und `en/index.html` im Abschnitt `#linux` Dateinamen, Version, Grössen und SHA-256 anpassen.

## Wenn die Android-App öffentlich ist

1. QR-Code für `https://play.google.com/store/apps/details?id=ch.sabineundmarc.speedypdf` als
   `public/img/playstore-qr.svg` ablegen.
2. In `index.html` und `en/index.html` im Abschnitt «Android» den Platzhalter-Block (`<div class="qr">` mit dem
   gestrichelten Kästchen) löschen und die Kommentarzeilen `<!-- PLAY-LIVE` / `PLAY-LIVE -->` entfernen.
3. Das Badge `Testphase` / `Testing` auf `Verfügbar` / `Available` mit Klasse `badge ok` ändern.
