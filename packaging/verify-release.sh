#!/usr/bin/env bash
set -euo pipefail
: "${TAG:?Missing release tag}"
python3 - <<'PY'
import os, plistlib, tomllib
from pathlib import Path
version = plistlib.loads(Path("Info.plist").read_bytes())["CFBundleShortVersionString"]
crate = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
if os.environ["TAG"] != f"v{version}" or crate not in (version, version + ".0"):
    raise SystemExit("Tag, bundle and crate versions must agree")
PY
assets=(
  Brisa-macOS-Intel.zip Brisa-macOS-Intel.dmg
  Brisa-macOS-arm64.zip Brisa-macOS-arm64.dmg
  Brisa-Windows-x64-portable.zip Brisa-Windows-x64-Setup.exe
  Brisa-Linux-x64.deb Brisa-Linux-x64.AppImage
  Brisa-Linux-arm64.deb Brisa-Linux-arm64.AppImage
  motores.json
)
test "$(find dist -maxdepth 1 -type f | wc -l)" -eq 23
cmp motores.json dist/motores.json
test "$(wc -c < dist/Brisa-macOS-Intel.zip)" -le 100000000
for name in "${assets[@]}"; do
  file="dist/$name"
  test -f "$file" && test ! -L "$file" && test -s "$file" || exit 1
  test -f "$file.sig" && test ! -L "$file.sig" && test -s "$file.sig" || exit 1
  openssl dgst -sha256 -verify src/release.pem -signature "$file.sig" "$file"
done
(cd dist && sha256sum -- Brisa-* motores.json motores.json.sig | LC_ALL=C sort -k2 > ../expected-sums)
LC_ALL=C sort -k2 dist/SHA256SUMS | cmp - expected-sums
