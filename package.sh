set -eu
cargo build --release --locked -j 4
app=target/Brisa.app
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" target/Brisa.iconset
cp Info.plist "$contents"
cp target/release/Brisa "$contents/MacOS/"
ditto bin "$contents/Resources/bin"
sips -s format png Brisa.svg --out target/icon.png >/dev/null
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" target/icon.png --out "target/Brisa.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size*2))" "$((size*2))" target/icon.png --out "target/Brisa.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns target/Brisa.iconset -o "$contents/Resources/Brisa.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
