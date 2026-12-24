#!/usr/bin/env bash
# Renders the GIFs of the tour with VHS, on `volee demo`: an invented machine,
# no daemon, no Claude Code, nothing of yours. Usage:
#   docs/src/images/tour/render.sh [tape ...]      (all tapes by default)
# VOLEE_BIN is the binary to film (default: target/release/volee).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bin="${VOLEE_BIN:-$here/../../../../target/release/volee}"
run=/private/tmp/volee-docs-demo
rm -rf "$run"
mkdir -p "$run/home" "$run/bin"
cp "$bin" "$run/bin/volee"
cd "$here"
tapes=("$@")
[ ${#tapes[@]} -gt 0 ] || tapes=(hero screen open question launch merge menu birds)
for t in "${tapes[@]}"; do
  vhs "${t%.tape}.tape"
  # A tape that writes its frames: VHS dithers its GIFs, which costs ten times the
  # size when the whole picture is flat pixels.
  if [ -d "$run/frames" ]; then
    first="$(find "$run/frames" -name 'frame-text-*' | sort | head -1)"
    size="$(ffprobe -v error -show_entries stream=width,height -of csv=s=x:p=0 "$first")"
    ffmpeg -v error -y -framerate 6 -i "$run/frames/frame-text-%05d.png" -filter_complex \
      "color=0x11111b:s=${size}:r=6[back];[back][0]overlay=shortest=1,split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" \
      "${t%.tape}.gif"
    rm -r "$run/frames"
  fi
  ls -l "${t%.tape}.gif" | awk '{printf "%s %.2f MB\n", $9, $5/1048576}'
done
