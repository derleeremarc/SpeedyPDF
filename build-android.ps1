# Baut die Android-App.
#   .\build-android.ps1                 -> Test-APK nur fuer den Emulator (x86_64), schnell
#   .\build-android.ps1 -Release        -> Play-Store-Bundle (AAB) fuer alle Geraete
#   .\build-android.ps1 -Install        -> zusaetzlich auf Emulator/Geraet installieren und starten
param([switch]$Release, [switch]$Install)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$env:Path += ";$env:USERPROFILE\.cargo\bin"
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\28.2.13676358"
if (-not $env:JAVA_HOME) {
    $jdk = Get-ChildItem "C:\Program Files\Microsoft" -Directory -Filter "jdk-2*" | Select-Object -Last 1
    $env:JAVA_HOME = $jdk.FullName
}

$abis = if ($Release) { @("arm64-v8a", "armeabi-v7a", "x86_64") } else { @("x86_64") }
$jni = "android\app\src\main\jniLibs"
if (Test-Path $jni) { Remove-Item $jni -Recurse -Force }

$targets = @()
foreach ($a in $abis) { $targets += "-t"; $targets += $a }
Write-Host "Rust-Bibliothek bauen ($($abis -join ', ')) ..."
cargo ndk @targets -P 29 -o $jni build --lib --release
if ($LASTEXITCODE -ne 0) { throw "cargo ndk fehlgeschlagen" }
foreach ($a in $abis) {
    # Nebenprodukt der Crate-Kompilierung, wird nicht gebraucht
    Remove-Item "$jni\$a\libpdfium_render-*.so" -ErrorAction SilentlyContinue
    Copy-Item "vendor\pdfium-android\$a\libpdfium.so" "$jni\$a\"
}

"sdk.dir=$($env:ANDROID_HOME -replace '\\','\\')" | Set-Content android\local.properties -Encoding ascii

Push-Location android
try {
    if ($Release) {
        .\gradlew.bat bundleRelease assembleRelease --no-daemon -q
        if ($LASTEXITCODE -ne 0) { throw "Gradle fehlgeschlagen" }
        Write-Host "Fertig: android\app\build\outputs\bundle\release\app-release.aab"
    } else {
        .\gradlew.bat assembleDebug --no-daemon -q
        if ($LASTEXITCODE -ne 0) { throw "Gradle fehlgeschlagen" }
        Write-Host "Fertig: android\app\build\outputs\apk\debug\app-debug.apk"
    }
} finally { Pop-Location }

if ($Install) {
    $adb = "$env:ANDROID_HOME\platform-tools\adb.exe"
    $apk = if ($Release) { "android\app\build\outputs\apk\release\app-release.apk" } else { "android\app\build\outputs\apk\debug\app-debug.apk" }
    & $adb install -r $apk
    & $adb shell am start -n ch.sabineundmarc.speedypdf/.MainActivity
}
