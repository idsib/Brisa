#!/usr/bin/env bash
set -euo pipefail
: "${BRISA_SIGNING_KEY:?Missing release signing key}"
python3 - <<'PY'
import hashlib, os, plistlib, tomllib
from pathlib import Path

if hashlib.sha256(Path("src/release.pem").read_bytes()).hexdigest() != Path("src/release.sha256").read_text().strip():
    raise SystemExit("Release signing identity does not match the approved anchor")
version = plistlib.loads(Path("Info.plist").read_bytes())["CFBundleShortVersionString"]
crate = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
if os.environ["GITHUB_REF_NAME"] != f"v{version}" or crate not in (version, version + ".0"):
    raise SystemExit("Tag, bundle and crate versions must agree")
PY

assets=(Brisa-macOS-{Intel,arm64}.{zip,dmg} Brisa-Windows-x64-{portable.zip,Setup.exe} Brisa-Linux-{x64,arm64}.{deb,AppImage})
files=(dist/*)
test "${#files[@]}" -eq "${#assets[@]}"
test "$(wc -c < dist/Brisa-macOS-Intel.zip)" -le 100000000
cp motores.json dist/
for name in "${assets[@]}" motores.json; do
  file="dist/$name"
  test -f "$file" && test ! -L "$file" && test -s "$file" || exit 1
  printf '%s\n' "$BRISA_SIGNING_KEY" | openssl dgst -sha256 -sign /dev/stdin -out "$file.sig" "$file"
  openssl dgst -sha256 -verify src/release.pem -signature "$file.sig" "$file"
done
(cd dist && sha256sum -- * > ../SHA256SUMS)
mv SHA256SUMS dist/
