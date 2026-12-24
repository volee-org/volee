#!/usr/bin/env bash
# Renders the GIFs of the tour with VHS, on `volee demo`: an invented machine,
# no daemon, no Claude Code, nothing of yours. Usage:
#   docs/src/images/tour/render.sh [tape ...]      (all of them by default)
# VOLEE_BIN is the binary to film (default: target/release/volee). `birds` is filmed by
# birds.py, which draws octants.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bin="${VOLEE_BIN:-$here/../../../../target/release/volee}"
# A new folder each time, short for the sockets in it, left to the system to clean.
run="$(mktemp -d /private/tmp/volee-docs.XXXXXX)"
mkdir "$run/home" "$run/bin"
cp "$bin" "$run/bin/volee"
export VOLEE_DOCS_RUN="$run"
cd "$here"
tapes=("$@")
[ ${#tapes[@]} -gt 0 ] || tapes=(hero screen open question launch merge menu birds)
for t in "${tapes[@]}"; do
  t="${t%.tape}"
  if [ "$t" = birds ]; then
    uv run -q --python 3.14 --with pillow python birds.py "$run/bin/volee" "$run/home" birds.gif
  else
    vhs "$t.tape"
  fi
  ls -l "$t.gif" | awk '{printf "%s %.2f MB\n", $9, $5/1048576}'
done
