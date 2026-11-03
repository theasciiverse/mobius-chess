#!/bin/sh
# Records asciiverse/mobius-chess.cast, the catalog preview (100x30), with
# hub's castrec (../../hub). Run from the repo after cargo build --release.
# The computer plays itself (--watch, Normal, seed 2) while the strip
# turns; 5 frames a second keeps the file near 8 MB (the turning strip
# repaints the whole view each frame).
set -eu
hub=${HUB:-../../hub}
home=$(mktemp -d)
CAST_COLS=100 CAST_ROWS=30 HOME="$home" XDG_DATA_HOME="$home/data" \
  python3 "$hub/tools/castrec.py" asciiverse/mobius-chess.cast . "w40;kq" -- target/release/mobius-chess --watch --seed 2 --fps 5
rm -rf "$home"
