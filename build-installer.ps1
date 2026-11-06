# Baut SpeedyPDF (Release) und den Windows-Installer nach dist\
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$env:Path += ";$env:USERPROFILE\.cargo\bin"

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
Write-Host "SpeedyPDF $version - Release-Build ..."
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build fehlgeschlagen" }
Write-Host "Vorschaubild-Erweiterung bauen ..."
Push-Location thumbs
cargo build --release
$rc = $LASTEXITCODE
Pop-Location
if ($rc -ne 0) { throw "Build der Vorschaubild-DLL fehlgeschlagen" }

$iscc = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 nicht gefunden (winget install JRSoftware.InnoSetup)" }

& $iscc "/DAppVersion=$version" installer\SpeedyPDF.iss
if ($LASTEXITCODE -ne 0) { throw "Installer-Build fehlgeschlagen" }
Write-Host "Fertig: dist\SpeedyPDF-Setup-$version.exe"
