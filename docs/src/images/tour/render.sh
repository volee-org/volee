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
[ ${#tapes[@]} -gt 0 ] || tapes=(hero screen open question launch merge menu)
for t in "${tapes[@]}"; do
  vhs "${t%.tape}.tape"
  ls -l "${t%.tape}.gif" | awk '{printf "%s %.2f MB\n", $9, $5/1048576}'
done
