#!/bin/sh
set -eu
case $(uname -m) in
  x86_64)
    arch=x64
    sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64)
    arch=arm64
    sha=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) exit 1 ;;
esac
out=${CARGO_TARGET_DIR:-target}
mkdir -p "$out/dist"
stage=$(mktemp -d "$out/linux.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/AppDir"
base="$out/dist/Brisa-Linux-$arch"
install -Dm755 "$out/release/Brisa" "$app/usr/bin/brisa"
install -Dm644 packaging/brisa.desktop "$app/usr/share/applications/brisa.desktop"
install -Dm644 Brisa.txt "$app/usr/share/doc/brisa/Brisa.txt"
python3 notices.py > "$app/usr/share/doc/brisa/copyright"
icon=usr/share/icons/hicolor/256x256/apps/brisa.png
mkdir -p "$(dirname "$app/$icon")"
rsvg-convert -w 256 -h 256 Brisa.svg -o "$app/$icon"
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
mkdir "$stage/debian" "$app/DEBIAN"
touch "$stage/debian/control"
libs=$(cd "$stage" && dpkg-shlibdeps -O AppDir/usr/bin/brisa)
libs=${libs#shlibs:Depends=}
test -n "$libs"
cat > "$app/DEBIAN/control" <<EOF
Package: brisa
Version: $version
Architecture: $(dpkg --print-architecture)
Maintainer: Brisa <idsib@users.noreply.github.com>
Depends: $libs, libvulkan1, libxkbcommon-x11-0
Recommends: ffmpeg, yt-dlp
Suggests: deno, aria2
Description: Native video, audio and animated GIF downloader
 Requires yt-dlp, ffmpeg, ffprobe and deno on PATH. aria2c is optional.
EOF
dpkg-deb --root-owner-group --build "$app" "$base.deb"
dpkg-deb --info "$base.deb"
mv "$app/DEBIAN" "$stage/control"
ln -s usr/bin/brisa "$app/AppRun"
ln -s usr/share/applications/brisa.desktop "$app/brisa.desktop"
ln -s "$icon" "$app/brisa.png"
ln -s brisa.png "$app/.DirIcon"
curl -fsSL --retry 3 "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$(uname -m)" -o "$stage/runtime"
echo "$sha  $stage/runtime" | sha256sum -c -
mksquashfs "$app" "$stage/fs" -root-owned -noappend -comp zstd
cat "$stage/runtime" "$stage/fs" > "$base.AppImage"
chmod +x "$base.AppImage"
image=$(realpath "$base.AppImage")
dpkg-deb -x "$base.deb" "$stage/deb"
cmp "$stage/deb/$icon" "$app/$icon"
(cd "$stage" && "$image" --appimage-extract && cmp squashfs-root/usr/bin/brisa AppDir/usr/bin/brisa && cmp squashfs-root/.DirIcon AppDir/brisa.png)
