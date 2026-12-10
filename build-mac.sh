#!/bin/bash
# SpeedyPDF für macOS bauen: eine App für Apple Silicon und Intel, signiert,
# notarisiert und als DMG verpackt (dist/SpeedyPDF-<Version>.dmg).
#
# Einmalig einrichten:
#   1. Xcode installieren und einmal starten (oder: xcode-select --install)
#   2. Rust installieren: curl https://sh.rustup.rs -sSf | sh
#   3. Zertifikat „Developer ID Application“ anlegen:
#      Xcode → Settings → Accounts → Team wählen → Manage Certificates → + → Developer ID Application
#   4. Zugangsdaten für die Notarisierung im Schlüsselbund ablegen
#      (app-spezifisches Passwort unter https://account.apple.com erstellen):
#        xcrun notarytool store-credentials speedypdf --apple-id <Apple-ID> --team-id <Team-ID>
#
# Aufruf:
#   ./build-mac.sh          bauen, signieren, notarisieren, DMG erstellen
#   ./build-mac.sh --dev    nur bauen (ohne Zertifikat), zum Ausprobieren auf diesem Mac
#
# Optional: SIGN_IDENTITY="Developer ID Application: …" und NOTARY_PROFILE=… setzen.
# Normalerweise läuft das Skript in GitHub Actions (.github/workflows/macos.yml) –
# dann ist kein eigener Mac nötig.
set -euo pipefail
cd "$(dirname "$0")"

DEV=0
[[ "${1:-}" == "--dev" ]] && DEV=1
PDFIUM_BUILD=8125   # dieselbe PDFium-Version wie unter Windows und Android
NOTARY_PROFILE="${NOTARY_PROFILE:-speedypdf}"
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
APP=target/mac/SpeedyPDF.app

# --- PDFium (Universal-Bibliothek für arm64 + x86_64)
if [ ! -f vendor/pdfium-mac/libpdfium.dylib ]; then
    echo "PDFium $PDFIUM_BUILD herunterladen …"
    tmp=$(mktemp -d)
    curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$PDFIUM_BUILD/pdfium-mac-univ.tgz" | tar -xz -C "$tmp"
    mkdir -p vendor/pdfium-mac
    cp "$tmp/lib/libpdfium.dylib" vendor/pdfium-mac/
    [ -f "$tmp/LICENSE" ] && cp "$tmp/LICENSE" vendor/pdfium-mac/LICENSE.txt
    rm -rf "$tmp"
fi

# --- Programm für beide Prozessoren übersetzen
rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
export MACOSX_DEPLOYMENT_TARGET=11.0
for target in aarch64-apple-darwin x86_64-apple-darwin; do
    echo "Übersetzen für $target …"
    cargo build --release --target "$target" --bin SpeedyPDF
done

# --- App-Bundle zusammenstellen
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/SpeedyPDF" \
    target/aarch64-apple-darwin/release/SpeedyPDF \
    target/x86_64-apple-darwin/release/SpeedyPDF
cp vendor/pdfium-mac/libpdfium.dylib "$APP/Contents/Frameworks/"
cp assets/speedypdf.icns "$APP/Contents/Resources/SpeedyPDF.icns"
sed "s/__VERSION__/$VERSION/g" macos/Info.plist > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"
plutil -lint "$APP/Contents/Info.plist" >/dev/null

if [ "$DEV" = 1 ]; then
    codesign --force --sign - "$APP/Contents/Frameworks/libpdfium.dylib"
    codesign --force --sign - "$APP"
    echo
    echo "Fertig: $APP"
    echo "Starten mit: open $APP"
    exit 0
fi

# --- Signieren (Hardened Runtime ist Voraussetzung für die Notarisierung)
IDENTITY="${SIGN_IDENTITY:-$(security find-identity -v -p codesigning | grep -m1 'Developer ID Application' | sed -E 's/.*"(.*)".*/\1/' || true)}"
if [ -z "$IDENTITY" ]; then
    echo "Kein Zertifikat „Developer ID Application“ im Schlüsselbund gefunden (siehe Kopf dieses Skripts)." >&2
    exit 1
fi
echo "Signieren mit: $IDENTITY"
codesign --force --timestamp --options runtime --sign "$IDENTITY" "$APP/Contents/Frameworks/libpdfium.dylib"
codesign --force --timestamp --options runtime --sign "$IDENTITY" "$APP"
codesign --verify --strict --verbose=2 "$APP"

# --- DMG: App + Verknüpfung zum Programme-Ordner
mkdir -p dist
DMG="dist/SpeedyPDF-$VERSION.dmg"
stage=$(mktemp -d)
cp -R "$APP" "$stage/"
ln -s /Applications "$stage/Applications"
rm -f "$DMG"
hdiutil create -volname "SpeedyPDF $VERSION" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null
rm -rf "$stage"
codesign --force --timestamp --sign "$IDENTITY" "$DMG"

# --- Notarisieren (dauert meist 1–5 Minuten) und Ticket anheften
# Zugang: App-Store-Connect-API-Schlüssel (ASC_KEY_PATH, ASC_KEY_ID, ASC_ISSUER_ID – so in GitHub Actions)
# oder ein mit `notarytool store-credentials` gespeichertes Profil.
echo "Notarisieren …"
if [ -n "${ASC_KEY_PATH:-}" ]; then
    auth=(--key "$ASC_KEY_PATH" --key-id "$ASC_KEY_ID" --issuer "$ASC_ISSUER_ID")
else
    auth=(--keychain-profile "$NOTARY_PROFILE")
fi
result=$(xcrun notarytool submit "$DMG" "${auth[@]}" --wait --output-format json)
echo "$result"
status=$(echo "$result" | plutil -extract status raw -o - - 2>/dev/null || echo "?")
if [ "$status" != "Accepted" ]; then
    id=$(echo "$result" | plutil -extract id raw -o - - 2>/dev/null || true)
    echo "Notarisierung fehlgeschlagen (Status: $status)" >&2
    [ -n "$id" ] && xcrun notarytool log "$id" "${auth[@]}" >&2
    exit 1
fi
xcrun stapler staple "$DMG"
spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"

echo
echo "Fertig: $DMG"
echo "Grösse: $(du -h "$DMG" | cut -f1)"
echo "SHA-256: $(shasum -a 256 "$DMG" | cut -d' ' -f1)"
