#!/bin/sh
set -eu
export MACOSX_DEPLOYMENT_TARGET=15.0
rustup target add aarch64-apple-darwin >/dev/null 2>&1 || true
cargo build --release --locked --target aarch64-apple-darwin
out="${CARGO_TARGET_DIR:-target}"
bin="$out/aarch64-apple-darwin/release/Brisa"
mkdir -p "$out/dist"
stage=$(mktemp -d "$out/arm64.XXXXXX")
app="$stage/Brisa.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Info.plist "$app/Contents/"
cp "$bin" "$app/Contents/MacOS/Brisa"
lipo "$app/Contents/MacOS/Brisa" -verify_arch arm64
python3 notices.py > "$app/Contents/Resources/ThirdParty.txt"
cp Brisa.txt "$app/Contents/Resources/"
cp icons/Brisa.icns "$app/Contents/Resources/"
sips -z 192 192 icons/Brisa.png --out "$app/Contents/Resources/logo.png" >/dev/null
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent --norsrc "$app" "$out/dist/Brisa-macOS-arm64.zip"
dmg=$(mktemp -d "$out/dmg-arm.XXXXXX")
ditto -x -k "$out/dist/Brisa-macOS-arm64.zip" "$dmg"
codesign --verify --strict "$dmg/Brisa.app"
ln -s /Applications "$dmg/Applications"
hdiutil create -ov -volname Brisa -srcfolder "$dmg" -format UDZO "$out/dist/Brisa-macOS-arm64.dmg"
hdiutil verify "$out/dist/Brisa-macOS-arm64.dmg"
rm -rf "$stage" "$dmg"
