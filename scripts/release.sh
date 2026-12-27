#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=15.0
if command -v bun >/dev/null 2>&1; then bun run clean; fi
cargo build --release --locked -j 4
case "$(uname -s)" in
  Darwin) sh package.sh --no-build ;;
  Linux) sh packaging/linux.sh ;;
  MINGW*|MSYS*|CYGWIN*) pwsh -File packaging/windows.ps1 ;;
  *) echo "Unsupported platform for packaging" >&2; exit 1 ;;
esac
