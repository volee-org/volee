#!/bin/sh
# One real session through the code of the explanation, on one of the three
# made-up changes: measure.sh <small|medium|large> <both|explain|review|thorough> [language]
# Needs `claude`, `git`, `cargo`, and the made-up repository of gen_repo.py in
# $TRIAL_DIR/shop, with its branches small, medium and large. Prints where the
# JSON of the result is. One session of the small model: a few cents at most.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
trial=${TRIAL_DIR:-${TMPDIR:-/tmp}/volee-review-trial}
tests="$root/crates/volee-daemon/src/explain/tests.rs"
size=$1
ask=$2
git -C "$trial/shop" switch -q "$size"
export VM_REPO="$trial/shop" VM_BRANCH="$size" VM_ASK="$ask" VM_LANG="${3:-English}"
export VM_STATE="$trial/state-$size-$ask" VM_OUT="$trial/$size-$ask.json"
cp "$tests" "$trial/tests.rs.kept"
trap 'cp "$trial/tests.rs.kept" "$tests"' EXIT
cat "$here/bench.rs" >> "$tests"
(cd "$root" && cargo test -p volee-daemon --lib --locked -- --ignored zz_measure)
echo "$VM_OUT"
