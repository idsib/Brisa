#!/bin/sh
set -eu
app="$1"
output="$2"
work=$(mktemp -d)
mnt="/Volumes/Brisa"
cleanup() {
  hdiutil detach "$mnt" >/dev/null 2>&1 || hdiutil detach -force "$mnt" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -p "$work/stage/.background"
ditto "$app" "$work/stage/Brisa.app"
ln -s /Applications "$work/stage/Applications"
python3 packaging/dmg_background.py "$work/background.svg"
sips -s format png "$work/background.svg" --out "$work/stage/.background/background.png" >/dev/null
rw="$work/Brisa-rw.dmg"
mkdir -p "$(dirname "$output")"
hdiutil create -ov -volname "Brisa" -srcfolder "$work/stage" -fs HFS+ -format UDRW "$rw" >/dev/null
hdiutil attach "$rw" -nobrowse -readwrite >/dev/null
sleep 2
osascript <<'APPLESCRIPT' >/dev/null 2>&1 || true
tell application "Finder"
  tell disk "Brisa"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set bounds of container window to {100, 100, 780, 520}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 128
    set background picture of viewOptions to file ".background:background.png"
    set position of item "Brisa.app" of container window to {185, 245}
    set position of item "Applications" of container window to {495, 245}
    update
    delay 1
    close
  end tell
end tell
APPLESCRIPT
sync
hdiutil detach "$mnt" >/dev/null 2>&1 || {
  sleep 2
  hdiutil detach -force "$mnt" >/dev/null 2>&1 || true
}
rm -f "$output"
hdiutil convert "$rw" -format UDZO -imagekey zlib-level=9 -o "$output" >/dev/null
hdiutil verify "$output" >/dev/null
