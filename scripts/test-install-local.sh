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
sh "$here/install-local.sh" --dry-run --command volee2 "$tmp/a" >/dev/null
wrapper="$tmp/a/bin/volee2"
[ -x "$wrapper" ] || fail "no wrapper at $wrapper"
grep -q "^VOLEE_COMMAND=volee2\$" "$wrapper" || fail "VOLEE_COMMAND is not volee2"
grep -q "$tmp/a/home" "$wrapper" || fail "the home is not under the prefix"
grep -q 'exec "$(dirname "$0")/volee" "$@"' "$wrapper" || fail "the wrapper does not run the volee beside it"

# The wrapper hands the directories to the program it runs.
printf '#!/bin/sh\nprintf "%%s %%s %%s %%s\\n" "$VOLEE_COMMAND" "$VOLEE_CONFIG_DIR" "$VOLEE_STATE_DIR" "$VOLEE_SOCKET"\n' >"$tmp/a/bin/volee"
chmod +x "$tmp/a/bin/volee"
seen="$("$wrapper")"
want="volee2 $tmp/a/home/config $tmp/a/home/state $tmp/a/home/state/volee.sock"
[ "$seen" = "$want" ] || fail "wrapper passed '$seen', wanted '$want'"

# Without --command: the binary is installed as it is, no wrapper.
sh "$here/install-local.sh" --dry-run "$tmp/b" >/dev/null
[ -d "$tmp/b/bin" ] || fail "no bin directory"
[ ! -e "$tmp/b/bin/volee" ] || fail "a wrapper was written over the volee binary"

# A prefix is required, and a name is a name.
if sh "$here/install-local.sh" --dry-run 2>/dev/null; then fail "no prefix was accepted"; fi
if sh "$here/install-local.sh" --dry-run --command a/b "$tmp/c" 2>/dev/null; then fail "a path was accepted as a name"; fi

echo "install-local.sh: ok"
