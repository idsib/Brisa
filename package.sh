#!/bin/sh
set -eu
export MACOSX_DEPLOYMENT_TARGET=15.0
if [ "${1:-}" != --no-build ]; then
  export RUSTFLAGS="${RUSTFLAGS:---remap-path-prefix=$HOME=/home}"
  cargo build --release --locked -j 4
fi
case $(uname -m) in
  x86_64) arch=Intel ;;
  arm64) arch=arm64 ;;
  *) exit 1 ;;
esac
out="${CARGO_TARGET_DIR:-target}"
base="Brisa-macOS-$arch"
mkdir -p "$out/dist"
app="$out/Brisa.app"
contents="$app/Contents"
if [ -e "$app" ]; then
  mv "$app" "$(mktemp -d "$out/previous.XXXXXX")/"
fi
mkdir -p "$contents/MacOS" "$contents/Resources" "$out/Brisa.iconset"
cp Info.plist "$contents"
cp "$out/release/Brisa" "$contents/MacOS/"
lipo "$contents/MacOS/Brisa" -verify_arch "$(uname -m)"
python3 notices.py > "$contents/Resources/ThirdParty.txt"
cp Brisa.txt "$contents/Resources/"
sips -s format png Brisa.svg --out "$out/icon.png" >/dev/null
sips -z 192 192 "$out/icon.png" --out "$contents/Resources/logo.png" >/dev/null
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$out/icon.png" --out "$out/Brisa.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size*2))" "$((size*2))" "$out/icon.png" --out "$out/Brisa.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$out/Brisa.iconset" -o "$contents/Resources/Brisa.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
stage=$(mktemp -d "$out/dmg.XXXXXX")
trap 'rm -rf "$stage"' EXIT
ditto -c -k --keepParent --norsrc "$app" "$out/dist/$base.zip"
ditto -x -k "$out/dist/$base.zip" "$stage"
codesign --verify --strict "$stage/Brisa.app"
ln -s /Applications "$stage/Applications"
hdiutil create -ov -volname Brisa -srcfolder "$stage" -format UDZO "$out/dist/$base.dmg"
hdiutil verify "$out/dist/$base.dmg"
