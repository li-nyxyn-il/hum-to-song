#!/bin/bash
# Builds everything that gets installed, into dist/:
#   hum-to-song.skill            always
#   Humcatch.zip                 when Windows programs are given: package.sh <folder with humcatch.exe and humcatch-cli.exe>
# The skill carries its own copy of the Humcatch source, which is added here so that the repo holds only one.
set -euo pipefail
cd "$(dirname "$0")/.."; ROOT=$PWD; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; mkdir -p dist
cp -r skill/hum-to-song "$T/"; mkdir -p "$T/hum-to-song/assets/humcatch"
(cd humcatch && cp -r Cargo.toml Cargo.lock build.rs src tests packaging "$T/hum-to-song/assets/humcatch/")
cp LICENSE-* "$T/hum-to-song/"
find "$T" -name __pycache__ -prune -exec rm -rf {} +
(cd "$T" && rm -f "$ROOT/dist/hum-to-song.skill" && zip -qr "$ROOT/dist/hum-to-song.skill" hum-to-song)
if [ $# -gt 0 ]; then
  W=$(cd "$1" && pwd); H="$T/Humcatch"; mkdir -p "$H" "$T/a/server" "$T/b/server"
  cp "$W/humcatch.exe" "$W/humcatch-cli.exe" humcatch/README.md LICENSE-MIT LICENSE-APACHE "$H/"
  cp "$W/humcatch-cli.exe" "$T/a/server/"; cp "$W/humcatch-cli.exe" "$T/b/server/"
  cp humcatch/packaging/humcatch/manifest.json humcatch/packaging/icon.png "$T/a/"; cp humcatch/packaging/soundcraft/manifest.json "$T/b/"
  (cd "$T/a" && zip -qr "$H/Humcatch.mcpb" .); (cd "$T/b" && zip -qr "$H/SoundCraft.mcpb" .)
  (cd "$T" && rm -f "$ROOT/dist/Humcatch.zip" && zip -qr "$ROOT/dist/Humcatch.zip" Humcatch)
fi
ls -l dist
