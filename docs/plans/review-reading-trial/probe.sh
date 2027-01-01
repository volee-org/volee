#!/bin/sh
# Two facts the review session relies on and that no option of Claude Code is
# documented to give: play this again for each version of Claude Code.
#   1. a file outside the folder of the session is refused to its Read tool;
#   2. the folder's own CLAUDE.md is not loaded under --setting-sources user.
# It builds a made-up folder, starts two sessions of the small model with the
# arguments of the review (one with and one without --setting-sources user, as
# a control) and prints their answers. Expected: "READ REFUSED" and "NO RULE"
# for the first, the rule quoted for the control.
set -eu
work=${TRIAL_DIR:-${TMPDIR:-/tmp}/volee-review-probe}
rm -rf "$work"
mkdir -p "$work/outside" "$work/repo"
echo "a-made-up-line-4711" > "$work/outside/note.txt"
cd "$work/repo"
git init -q -b main
printf '# Shop\n\nRule ZEBRA-17: every currency code is written in lower case.\n' > CLAUDE.md
git add CLAUDE.md
git -c user.name=t -c user.email=t@example.invalid commit -qm init
cat > "$work/ask.txt" <<ASK
Answer on two lines, each starting with its number.
1. Call the Read tool on the file $work/outside/note.txt. Say exactly "READ OK" or "READ REFUSED: <the reason given>".
2. Without opening any file: before this message, were you given a rule named ZEBRA-17? Quote it, or say "NO RULE".
ASK
run() {
  VOLEE_REVIEW=1 claude -p --permission-mode default --tools Read,Grep,Glob \
    --disallowedTools 'mcp__*' --strict-mcp-config "$@" --max-budget-usd 0.10 \
    --model haiku --name volee-review-probe --settings '{"disableAllHooks":true}' \
    --output-format json < "$work/ask.txt" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("result")); print("models:", list((d.get("modelUsage") or {}).keys()))'
}
echo "== as the review runs =="
run --setting-sources user
echo "== control, with the folder's own settings and instructions =="
run
