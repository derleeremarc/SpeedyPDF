#!/bin/bash
# SpeedyPDF für iPhone und iPad bauen (läuft auf einem Mac mit Xcode, normalerweise
# in GitHub Actions: .github/workflows/ios.yml).
#
#   ./build-ios.sh sim       App für den iOS-Simulator (Apple Silicon), ad hoc signiert
#   ./build-ios.sh device    App für Geräte, signiert für den App Store / TestFlight,
#                            verpackt als dist/SpeedyPDF-<Version>.ipa
#
# Für „device“ nötig:
#   - Zertifikat „Apple Distribution“ im Schlüsselbund (SIGN_IDENTITY optional)
#   - Provisioning-Profil (App Store) für ch.sabineundmarc.speedypdf: IOS_PROFILE=<Pfad>
# Optional: BUILD_NUMBER (muss bei jedem Hochladen grösser werden; Standard: Zeitstempel)
set -euo pipefail
cd "$(dirname "$0")"

MODE="${1:-sim}"
PDFIUM_BUILD=8125   # dieselbe PDFium-Version wie auf den anderen Plattformen
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
BUILD_NUMBER="${BUILD_NUMBER:-$(date +%Y%m%d%H%M)}"
export IPHONEOS_DEPLOYMENT_TARGET=17.0   # wie das PDFium-Framework

case "$MODE" in
    sim)    TARGET=aarch64-apple-ios-sim; PDFIUM_PKG=pdfium-ios-simulator-arm64; SDK=iphonesimulator; PLATFORM=iPhoneSimulator ;;
    device) TARGET=aarch64-apple-ios;     PDFIUM_PKG=pdfium-ios-device-arm64;    SDK=iphoneos;        PLATFORM=iPhoneOS ;;
    *) echo "Aufruf: $0 sim|device" >&2; exit 1 ;;
esac
APP="target/ios-$MODE/SpeedyPDF.app"

# --- PDFium-Framework
PDFIUM_DIR="vendor/$PDFIUM_PKG"
if [ ! -f "$PDFIUM_DIR/pdfium.framework/pdfium" ]; then
    echo "PDFium $PDFIUM_BUILD ($PDFIUM_PKG) herunterladen …"
    tmp=$(mktemp -d)
    curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$PDFIUM_BUILD/$PDFIUM_PKG.tgz" | tar -xz -C "$tmp"
    mkdir -p "$PDFIUM_DIR"
    cp -R "$tmp/lib/pdfium.framework" "$PDFIUM_DIR/"
    cp "$tmp/LICENSE" "$PDFIUM_DIR/LICENSE.txt"
    rm -rf "$tmp"
fi

# --- Übersetzen
rustup target add "$TARGET" >/dev/null
cargo build --release --target "$TARGET" --bin SpeedyPDF

# --- App-Bundle (iOS: alles flach im .app-Ordner)
rm -rf "$APP"
mkdir -p "$APP/Frameworks"
cp "target/$TARGET/release/SpeedyPDF" "$APP/SpeedyPDF"
cp -R "$PDFIUM_DIR/pdfium.framework" "$APP/Frameworks/"
sed -e "s/__VERSION__/$VERSION/g" -e "s/__BUILD__/$BUILD_NUMBER/g" ios/Info.plist > "$APP/Info.plist"
printf 'APPL????' > "$APP/PkgInfo"

# App-Symbol (Asset-Katalog) übersetzen und Einträge ins Info.plist übernehmen
PARTIAL=$(mktemp -d)/partial.plist
xcrun actool ios/Assets.xcassets --compile "$APP" --platform "$SDK" \
    --minimum-deployment-target "$IPHONEOS_DEPLOYMENT_TARGET" --app-icon AppIcon \
    --target-device iphone --target-device ipad \
    --output-partial-info-plist "$PARTIAL" --output-format human-readable-text --notices --warnings >/dev/null
/usr/libexec/PlistBuddy -c "Merge $PARTIAL" "$APP/Info.plist"

# Angaben, die Xcode sonst einträgt (der App Store prüft sie)
PB=/usr/libexec/PlistBuddy
SDK_VERSION=$(xcrun --sdk "$SDK" --show-sdk-version)
SDK_BUILD=$(xcrun --sdk "$SDK" --show-sdk-build-version)
XCODE_VERSION=$(xcodebuild -version | awk '/Xcode/ {print $2}')
XCODE_BUILD=$(xcodebuild -version | awk '/Build version/ {print $3}')
XCODE_NUM=$(printf '%d%d%d' $(echo "$XCODE_VERSION.0.0" | cut -d. -f1) $(echo "$XCODE_VERSION.0.0" | cut -d. -f2) $(echo "$XCODE_VERSION.0.0" | cut -d. -f3))
$PB -c "Add :CFBundleSupportedPlatforms array" -c "Add :CFBundleSupportedPlatforms:0 string $PLATFORM" "$APP/Info.plist"
$PB -c "Add :DTPlatformName string $SDK" "$APP/Info.plist"
$PB -c "Add :DTPlatformVersion string $SDK_VERSION" "$APP/Info.plist"
$PB -c "Add :DTSDKName string $SDK$SDK_VERSION" "$APP/Info.plist"
$PB -c "Add :DTSDKBuild string $SDK_BUILD" "$APP/Info.plist"
$PB -c "Add :DTPlatformBuild string $SDK_BUILD" "$APP/Info.plist"
$PB -c "Add :DTXcode string $(printf '%04d' "$XCODE_NUM")" "$APP/Info.plist"
$PB -c "Add :DTXcodeBuild string $XCODE_BUILD" "$APP/Info.plist"
$PB -c "Add :DTCompiler string com.apple.compilers.llvm.clang.1_0" "$APP/Info.plist"
$PB -c "Add :BuildMachineOSBuild string $(sw_vers -buildVersion)" "$APP/Info.plist"
plutil -convert binary1 "$APP/Info.plist"
plutil -lint "$APP/Info.plist" >/dev/null

if [ "$MODE" = sim ]; then
    codesign --force --sign - "$APP/Frameworks/pdfium.framework"
    codesign --force --sign - "$APP"
    echo "Fertig: $APP"
    exit 0
fi

# --- Signieren für den App Store
: "${IOS_PROFILE:?IOS_PROFILE (Provisioning-Profil) fehlt}"
IDENTITY="${SIGN_IDENTITY:-$(security find-identity -v -p codesigning | grep -m1 -E 'Apple Distribution|iPhone Distribution' | sed -E 's/.*"(.*)".*/\1/' || true)}"
[ -n "$IDENTITY" ] || { echo "Kein Zertifikat „Apple Distribution“ im Schlüsselbund." >&2; exit 1; }
echo "Signieren mit: $IDENTITY"
cp "$IOS_PROFILE" "$APP/embedded.mobileprovision"
ENT=$(mktemp -d)
security cms -D -i "$IOS_PROFILE" > "$ENT/profile.plist"
$PB -x -c "Print :Entitlements" "$ENT/profile.plist" > "$ENT/entitlements.plist"
codesign --force --timestamp --sign "$IDENTITY" "$APP/Frameworks/pdfium.framework"
codesign --force --timestamp --sign "$IDENTITY" --entitlements "$ENT/entitlements.plist" "$APP"
codesign --verify --strict --verbose=2 "$APP"

mkdir -p dist
rm -rf "$ENT/Payload" && mkdir "$ENT/Payload"
cp -R "$APP" "$ENT/Payload/"
(cd "$ENT" && zip -qry "$OLDPWD/dist/SpeedyPDF-$VERSION.ipa" Payload)
echo "Fertig: dist/SpeedyPDF-$VERSION.ipa (Build $BUILD_NUMBER)"
