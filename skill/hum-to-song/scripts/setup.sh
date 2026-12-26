#!/bin/bash
# Prepares a Linux workspace: SoundCraft's command-line tool, Humcatch, and freely licensed sounds.
# About 6 minutes the first time, seconds after that. Usage: setup.sh [SoundCraft version, such as 0.21.0]
# The version should match the SoundCraft on the person's computer, so that it can open the sessions.
set -euo pipefail
V=${1:-0.21.0}; HERE=$(cd "$(dirname "$0")/.." && pwd); T=${HUM_TO_SONG_HOME:-$HOME/.hum-to-song}; mkdir -p "$T/bin"
SUDO=; [ "$(id -u)" = 0 ] || SUDO=sudo
if [ ! -f /usr/share/sounds/sf2/MuseScore_General_Full.sf2 ] || ! command -v fluidsynth >/dev/null || ! dpkg -s libasound2-dev >/dev/null 2>&1; then
  $SUDO apt-get update -qq; DEBIAN_FRONTEND=noninteractive $SUDO apt-get install -y -qq fluidsynth musescore-general-soundfont-lossless libasound2-dev pkg-config ffmpeg >/dev/null
fi
python3 -c 'import numpy, scipy, mido' 2>/dev/null || pip install --break-system-packages -q numpy scipy mido
if [ ! -x "$T/bin/humcatch-cli" ]; then
  mkdir -p "$T/humcatch"; S="$HERE/assets/humcatch"; [ -d "$S" ] || S="$HERE/../../humcatch"  # in the repo, the source sits beside the skill
  cp -r "$S/." "$T/humcatch/"
  (cd "$T/humcatch" && cargo build --release --bin humcatch-cli 2>&1 | tail -1); cp "$T/humcatch/target/release/humcatch-cli" "$T/bin/"
fi
if [ "$(cat "$T/bin/version" 2>/dev/null)" != "$V" ]; then
  [ -d "$T/soundcraft/.git" ] || GIT_LFS_SKIP_SMUDGE=1 git clone -q --depth 800 https://github.com/storytold/soundcraft "$T/soundcraft"
  C=$(git -C "$T/soundcraft" log --format=%H --fixed-strings --grep="SoundCraft v$V" -1); [ -n "$C" ] || C=$(git -C "$T/soundcraft" log --format=%H --fixed-strings --grep="Release $V" -1)
  [ -n "$C" ] || { echo "No release commit for $V in the last 800 commits; look with: git -C $T/soundcraft log --grep=Release" >&2; exit 1; }
  git -C "$T/soundcraft" checkout -q "$C"
  (cd "$T/soundcraft" && cargo build --release -p soundcraft-cli 2>&1 | tail -1); cp "$T/soundcraft/target/release/soundcraft-cli" "$T/bin/"; echo "$V" > "$T/bin/version"
fi
echo "Ready: $T/bin/soundcraft-cli ($V), $T/bin/humcatch-cli"
