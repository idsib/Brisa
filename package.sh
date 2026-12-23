#!/bin/sh
set -eu
export RUSTFLAGS="${RUSTFLAGS:---remap-path-prefix=$HOME=/home}"
cargo build --release --locked -j 4
out="${CARGO_TARGET_DIR:-target}"
app="$out/Brisa.app"
contents="$app/Contents"
if [ -e "$app" ]; then
  mv "$app" "$(mktemp -d "$out/previous.XXXXXX")/"
fi
mkdir -p "$contents/MacOS" "$contents/Resources" "$out/Brisa.iconset"
cp Info.plist "$contents"
cp "$out/release/Brisa" "$contents/MacOS/"
python3 notices.py > "$contents/Resources/ThirdParty.txt"
cp Brisa.txt "$contents/Resources/"
sips -s format png Brisa.svg --out "$out/icon.png" >/dev/null
sips -z 192 192 "$out/icon.png" --out "$contents/Resources/logo.png" >/dev/null
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$out/icon.png" --out ""$out/Brisa.iconset"/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size*2))" "$((size*2))" "$out/icon.png" --out ""$out/Brisa.iconset"/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$out/Brisa.iconset" -o "$contents/Resources/Brisa.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent --norsrc "$app" "$out/Brisa-macOS-Intel.zip"
