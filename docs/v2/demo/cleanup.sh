#!/bin/sh
# Removes the stage built by setup.sh: its agents, their worktrees and
# branches, the tag one of them made, the daemon, the tmux server and DIR.
# Only what the demo started is touched.
#
#   docs/v2/demo/cleanup.sh DIR
set -u

dir="${1:?usage: cleanup.sh DIR}"
[ -x "$dir/bin/claude" ] || { echo "no stage in $dir" >&2; exit 1; }
repo="${DEMO_REPO:-$HOME/Developer/Labs/cockpit-sandbox/beta}"
claude="$(command -v claude)"
demo() { sh "$dir/env.sh" "$@"; }

# The interactive agents end with their terminals; then the background ones
# the demo's `claude` lists (only sessions started since setup.sh ran).
demo tmux -L volee-demo kill-server
sleep 3
for id in $(demo claude agents --json --all | jq -r '.[] | .id // empty'); do
    "$claude" stop "$id"
    "$claude" rm "$id"
done
for name in greet-helper tag-release doc-usage; do
    tree="$repo/.claude/worktrees/$name"
    if [ -d "$tree" ]; then
        git -C "$repo" worktree unlock "$tree" 2>/dev/null
        git -C "$repo" worktree remove --force "$tree"
    fi
    git -C "$repo" branch -D "worktree-$name" 2>/dev/null
done
git -C "$repo" tag -d demo-v1.0.0 2>/dev/null

demo "$dir/bin/volee2" daemon stop
rm -r "$dir"
