#!/bin/sh
# Builds the stage of the demo GIF: an isolated volee daemon, a private tmux
# server and three real Claude Code sessions (haiku) in a sandbox repository.
#
#   docs/v2/demo/setup.sh DIR
#
# DIR is a new temporary directory. DEMO_REPO names the sandbox repository
# (it must be trusted by Claude Code already and be on `main`).
set -eu

dir="${1:?usage: setup.sh DIR}"
repo="${DEMO_REPO:-$HOME/Developer/Labs/cockpit-sandbox/beta}"
volee2="${VOLEE2:-$HOME/.local/volee-v2/bin/volee2}"
claude="$(command -v claude)"
jq="$(command -v jq)"

mkdir -p "$dir/bin" "$dir/home/config"
started="$(($(date +%s) * 1000))"

# The interface shows the repository's path after a launch: give it one
# without the user's name.
ln -s "$repo" "$dir/beta"

# A `claude` of the demo: it lists only the sessions started for the demo, so
# that nothing else of the machine shows, and it pins their permission mode.
cat >"$dir/bin/claude" <<WRAPPER
#!/bin/sh
if [ "\${1:-}" = agents ]; then
    "$claude" "\$@" | "$jq" 'map(select((.cwd // "" | startswith("$repo")) and .startedAt >= $started))'
    exit
fi
for word in "\$@"; do
    case "\$word" in
    greet-helper)
        exec "$claude" --permission-mode acceptEdits \\
            "--allowedTools=Bash(git *),Bash(cat *),Bash(ls *),Bash(head *),Bash(echo *)" "\$@" ;;
    doc-usage) exec "$claude" --permission-mode acceptEdits "\$@" ;;
    --name) exec "$claude" --permission-mode default "\$@" ;;
    esac
done
exec "$claude" "\$@"
WRAPPER
chmod +x "$dir/bin/claude"
printf '#!/bin/sh\nexec "%s" "$@"\n' "$volee2" >"$dir/bin/volee2"
chmod +x "$dir/bin/volee2"

cat >"$dir/home/config/config.lua" <<CONFIG
return {
  repos = { beta = { path = "$dir/beta", base = "main" } },
  hooks = { port = 47951 },
  notifications = { enabled = false },
  diff = "git diff {base}...{branch}",
}
CONFIG

# Nothing inherited: no multiplexer variable of the shell that runs this.
cat >"$dir/env.sh" <<ENV
exec env -i HOME="$HOME" USER="$USER" LOGNAME="$USER" SHELL=/bin/sh \\
  TERM=xterm-256color COLORTERM=truecolor LANG=en_US.UTF-8 \\
  PATH="$dir/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin" \\
  VOLEE_V2_HOME="$dir/home" VOLEE_LAB_REPOS= VOLEE_LAB_REGISTRY= \\
  "\$@"
ENV

cat >"$dir/tmux.conf" <<'TMUX'
set -g default-shell /bin/sh
set -g default-terminal tmux-256color
set -as terminal-features ',xterm-256color:RGB'
set -g escape-time 0
set -g status 2
set -g status-position bottom
set -g status-style 'bg=#cba6f7,fg=#11111b'
set -g @title 'volee'
set -g @text ''
set -g status-format[0] '#[align=centre,bold]#{@title}'
set -g status-format[1] '#[align=centre]#{@text}'
TMUX

tm() { sh "$dir/env.sh" tmux -L volee-demo -f "$dir/tmux.conf" "$@"; }

tm new-session -d -s volee -n tui -x 160 -y 45 -c "$repo"
# Type a command in the first pane, so that what it launches lands in a new
# window of this session.
run() {
    tm send-keys -t volee:tui -l "$*"
    tm send-keys -t volee:tui Enter
}

sh "$dir/env.sh" "$volee2" daemon start

wait_for() { # seconds, shell test
    n=0
    until eval "$2"; do
        n=$((n + 1))
        [ "$n" -lt "$1" ] || { echo "timeout: $2" >&2; exit 1; }
        sleep 1
    done
}
sessions() { sh "$dir/env.sh" claude agents --json; }
id_of() { sessions | "$jq" -r --arg n "$1" '.[] | select(.name == $n) | .sessionId'; }

run "'$volee2' launch lead lead-demo --model haiku"
wait_for 60 '[ -n "$(id_of lead-demo)" ]'
lead="$(id_of lead-demo)"

# CLAUDE_CODE_SESSION_ID makes the workers the lead's.
run "CLAUDE_CODE_SESSION_ID=$lead '$volee2' launch worker beta greet-helper --model haiku \
'Create src/greet.ts exporting greet(name: string): string, with a one-line doc comment, without reading other files. Commit it with the message \"feat(greet): add greet helper\". Do not push. Then say in two short sentences what you did.'"
sleep 4
run "CLAUDE_CODE_SESSION_ID=$lead '$volee2' launch worker beta tag-release --model haiku \
'Run exactly this command with the Bash tool: git tag demo-v1.0.0 . Then say done.'"

wait_for 60 '[ -n "$(id_of tag-release)" ]'
echo "$lead" >"$dir/lead"
tm send-keys -t volee:tui -l clear
tm send-keys -t volee:tui Enter
tm set -g window-size latest
echo "stage ready in $dir"
