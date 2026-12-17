#!/bin/sh
# Checks scripts/install-local.sh without building or installing anything:
# --dry-run writes only the wrapper, in a temporary prefix.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -r "$tmp"' EXIT INT TERM

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

# A named wrapper: own directories under the prefix, its own command name.
sh "$here/install-local.sh" --dry-run --command volee-try "$tmp/a" >/dev/null
wrapper="$tmp/a/bin/volee-try"
[ -x "$wrapper" ] || fail "no wrapper at $wrapper"
grep -q "^VOLEE_COMMAND=volee-try\$" "$wrapper" || fail "VOLEE_COMMAND is not volee-try"
grep -q "$tmp/a/home" "$wrapper" || fail "the home is not under the prefix"
grep -q 'exec "$(dirname "$0")/volee" "$@"' "$wrapper" || fail "the wrapper does not run the volee beside it"

# The wrapper hands the directories to the program it runs.
printf '#!/bin/sh\nprintf "%%s %%s %%s %%s\\n" "$VOLEE_COMMAND" "$VOLEE_CONFIG_DIR" "$VOLEE_STATE_DIR" "$VOLEE_SOCKET"\n' >"$tmp/a/bin/volee"
chmod +x "$tmp/a/bin/volee"
seen="$("$wrapper")"
want="volee-try $tmp/a/home/config $tmp/a/home/state $tmp/a/home/state/volee.sock"
[ "$seen" = "$want" ] || fail "wrapper passed '$seen', wanted '$want'"

# Without --command: the binary is installed as it is, no wrapper.
sh "$here/install-local.sh" --dry-run "$tmp/b" >/dev/null
[ -d "$tmp/b/bin" ] || fail "no bin directory"
[ ! -e "$tmp/b/bin/volee" ] || fail "a wrapper was written over the volee binary"

# A prefix is required, and a name is a name.
if sh "$here/install-local.sh" --dry-run 2>/dev/null; then fail "no prefix was accepted"; fi
if sh "$here/install-local.sh" --dry-run --command a/b "$tmp/c" 2>/dev/null; then fail "a path was accepted as a name"; fi

# The installer runs with an XDG_CONFIG_HOME of the run, and the script checks
# the real ~/.config/volee-cli by fingerprint (the real run is the proof: see
# RELEASING.md; here, that the guard is wired).
grep -q 'XDG_CONFIG_HOME="\$xdg"' "$here/install-local.sh" || fail "the installer does not get its own XDG_CONFIG_HOME"
grep -q 'real_config_fingerprint' "$here/install-local.sh" || fail "no fingerprint of ~/.config/volee-cli"

# A dry run never writes outside its prefix: ~/.config/volee-cli is the same.
fp() { [ -d "$HOME/.config/volee-cli" ] && find "$HOME/.config/volee-cli" -type f -exec shasum -a 256 {} + | sort -k2 || true; }
before="$(fp)"
sh "$here/install-local.sh" --dry-run --command volee3 "$tmp/d" >/dev/null
[ "$before" = "$(fp)" ] || fail "~/.config/volee-cli changed"

echo "install-local.sh: ok"
