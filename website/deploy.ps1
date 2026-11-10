# Lädt die Website auf den Server (Windows-eigenes OpenSSH: scp/ssh).
#   .\deploy.ps1 -Server root@80.47.224.123
#   .\deploy.ps1 -Server root@80.47.224.123 -Key C:\Users\Marc\.ssh\server_key
#   .\deploy.ps1 -Server meinserver        (Host-Eintrag aus ~/.ssh/config)
# Beim ersten Mal wird zusätzlich der Container gestartet; danach genügt das Hochladen,
# nginx liefert die neuen Dateien sofort aus.
param(
    [Parameter(Mandatory = $true)][string]$Server,   # z. B. marc@80.47.224.123
    [string]$Pfad = "/opt/speedypdf",
    [string]$Key                                     # optional: SSH-Schlüsseldatei, falls nicht Standard
)
$ErrorActionPreference = "Stop"
$hier = $PSScriptRoot
$opt = @()
if ($Key) { $opt = @("-i", $Key) }

ssh @opt $Server "mkdir -p $Pfad"
scp @opt "$hier\server\docker-compose.yml" "$hier\server\nginx-docker.conf" "${Server}:$Pfad/"
scp @opt -r "$hier\public" "${Server}:$Pfad/"
# scp übernimmt von Windows aus Ordnerrechte 707 (für alle beschreibbar) – auf 755 korrigieren
ssh @opt $Server "find $Pfad/public -type d -exec chmod 755 {} + && cd $Pfad && docker compose up -d && docker ps --filter name=speedypdf-web"
Write-Host "Fertig: https://speedypdf.sabineundmarc.ch"
