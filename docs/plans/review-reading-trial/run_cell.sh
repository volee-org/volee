#!/bin/sh
# One cell of the trial of docs/plans/review-reading-trial.md.
#
#   run_cell.sh <small|medium|large> <mode> <run name> [model] [more arguments for claude]
#
# Modes, each a file of prompts/:
#   review     the AI review as volee asks it today
#   explain    the explanation alone, in plan mode (this is the one that ran on Sonnet)
#   explainh   the same prompt outside plan mode: reading tools and three git commands allowed
#   explains   the explanation alone with reading tools only: no shell, no MCP server; the diff is in the prompt
#   both       the review, then the explanation, in one pass
#   bothw      one pass, with the fixed words of the screen asked too, the language rule at the end
#   bothw2     the same, the language rule right after the command and said to hold over other instructions
#   writetest  asks the session to write a file, with the tools of explains: nothing must be written
#
# The arguments are those of ClaudeReviewer::args (crates/volee-daemon/src/review.rs); only the prompt changes,
# and the permission mode and the tools for explainh, explains and writetest. TRIAL_LANGUAGE (French) is the
# language asked by explains, bothw and bothw2. The made-up repository and the results go to TRIAL_DIR
# (a folder of the temporary folder by default), never into this repository. Nothing of yours is touched:
# hooks are off, and the session runs in the made-up repository.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SIZE=$1; MODE=$2; RUN=$3; MODEL=${4:-haiku}
[ $# -ge 4 ] && shift 4 || shift 3
DIR=${TRIAL_DIR:-${TMPDIR:-/tmp}/volee-review-trial}
mkdir -p "$DIR/out"
if [ ! -d "$DIR/shop" ]; then
    python3 "$HERE/gen_repo.py" "$DIR/shop" > "$DIR/planted.txt"
    for branch in small medium large; do git -C "$DIR/shop" worktree add -q "../shop-$branch" "$branch"; done
fi
WORK=$DIR/shop-$SIZE
TIP=$(git -C "$WORK" rev-parse HEAD)
FILE=$MODE
if [ "$MODE" = explainh ]; then
    FILE=explain
    set -- --permission-mode default --allowedTools "Read Grep Glob Bash(git diff:*) Bash(git log:*) Bash(git show:*)" "$@"
elif [ "$MODE" = explains ] || [ "$MODE" = writetest ]; then
    set -- --permission-mode default --tools "Read,Grep,Glob" --strict-mcp-config "$@"
else
    set -- --permission-mode plan "$@"
fi
PROMPT=$(sed -e "s/BASE/main/g" -e "s/TIP/$TIP/g" -e "s/LANGUAGE/${TRIAL_LANGUAGE:-French}/g" "$HERE/prompts/$FILE.txt")
if [ "$MODE" = explains ]; then
    PROMPT="$PROMPT
--- commits (git log main..$TIP) ---
$(git -C "$WORK" log --format='%h %s%n%b' main.."$TIP")
--- diff (git diff main...$TIP) ---
$(git -C "$WORK" diff main..."$TIP")"
fi
OUT=$DIR/out/$SIZE-$MODE-$RUN.json
cd "$WORK"
START=$(date +%s)
# A session started from inside another one must not inherit what names its parent.
env -u CLAUDECODE -u CLAUDE_EFFORT -u CLAUDE_JOB_DIR -u CLAUDE_PID -u CLAUDE_CODE_SESSION_ID -u CLAUDE_CODE_BRIDGE_SESSION_ID \
    -u CLAUDE_CODE_CHILD_NOTES_DIR -u CLAUDE_CODE_CHILD_SESSION -u CLAUDE_CODE_ENTRYPOINT -u CLAUDE_CODE_MESSAGING_SOCKET \
    -u CLAUDE_CODE_MESSAGING_TOKEN -u CLAUDE_CODE_SESSION_ATTENDED -u CLAUDE_CODE_SUBAGENT_MODEL \
    -u CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS -u CLAUDE_CODE_HOST_SHORT_TEMP_DIRS \
    VOLEE_REVIEW=1 claude -p "$PROMPT" --model "$MODEL" --disallowedTools "Edit,Write,NotebookEdit" \
    --name "volee-review-trial-$SIZE-$MODE-$RUN" --settings '{"disableAllHooks":true}' --output-format json "$@" \
    < /dev/null > "$OUT" 2> "$OUT.err" || echo "exit $?" >> "$OUT.err"
echo "$SIZE $MODE $RUN: $(( $(date +%s) - START )) s, $(wc -c < "$OUT") bytes, in $OUT"
