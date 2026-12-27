#!/bin/sh
# Builds the release artifacts for THIS machine with dist, then runs the real
# dist installer against them, served from 127.0.0.1. Nothing is downloaded
# from a GitHub release and nothing is published: this is how the installer is
# tested before a tag exists.
#
#   scripts/install-local.sh [--command NAME] [--dry-run] PREFIX
#
# The `volee` binary goes in PREFIX/bin. It never touches PATH or a shell
# profile.
#
# With --command NAME (any name but `volee`), PREFIX/bin/NAME is a wrapper
# around that binary: a separate volee with its own configuration and state in
# PREFIX/home, whose commands are written with NAME (VOLEE_COMMAND). A volee
# installed elsewhere on the machine never shares its daemon or its database.
# Without it, the binary is installed as it is, with no wrapper.
#
# The dist installer writes its receipt under XDG_CONFIG_HOME (default
# ~/.config), whatever VOLEE_CLI_INSTALL_DIR says. Every run therefore gets an
# XDG_CONFIG_HOME of its own, PREFIX/xdg-config, and the script checks, with a
# SHA-256 of every file, that the ~/.config/volee-cli of the person running it
# did not change. A run that changed it fails.
#
# --dry-run builds nothing and installs nothing: it only writes the wrapper,
# to check it.
set -eu

usage() {
    echo "usage: $0 [--command NAME] [--dry-run] PREFIX" >&2
    exit 2
}

name=volee
dry_run=""
prefix=""
while [ $# -gt 0 ]; do
    case "$1" in
    --command)
        [ $# -ge 2 ] || usage
        name="$2"
        shift 2
        ;;
    --dry-run)
        dry_run=1
        shift
        ;;
    -h | --help) usage ;;
    -*) usage ;;
    *)
        [ -z "$prefix" ] || usage
        prefix="$1"
        shift
        ;;
    esac
done
[ -n "$prefix" ] || usage
case "$name" in
'' | */* | -*) echo "$0: not a command name: $name" >&2; exit 2 ;;
esac
bin="$prefix/bin"

# A SHA-256 of every file under the configuration directories the installer's
# receipt could land in by mistake: the real ones, never the run's own.
real_config_fingerprint() {
    for dir in "$HOME/.config/volee-cli" "${XDG_CONFIG_HOME:-$HOME/.config}/volee-cli"; do
        if [ -d "$dir" ]; then
            find "$dir" -type f -exec shasum -a 256 {} + 2>/dev/null
        fi
    done | sort -u
}

# The wrapper: the same binary with directories of its own.
write_wrapper() {
    cat >"$bin/$name" <<WRAPPER
#!/bin/sh
# A separate volee, with its own configuration and state.
# VOLEE_LOCAL_HOME moves both (default $prefix/home).
home="\${VOLEE_LOCAL_HOME:-$prefix/home}"
VOLEE_CONFIG_DIR="\${VOLEE_CONFIG_DIR:-\$home/config}"
VOLEE_STATE_DIR="\${VOLEE_STATE_DIR:-\$home/state}"
VOLEE_SOCKET="\${VOLEE_SOCKET:-\$VOLEE_STATE_DIR/volee.sock}"
VOLEE_COMMAND=$name
export VOLEE_CONFIG_DIR VOLEE_STATE_DIR VOLEE_SOCKET VOLEE_COMMAND
exec "\$(dirname "\$0")/volee" "\$@"
WRAPPER
    chmod +x "$bin/$name"
    echo "installed $bin/$name (volee with its own directories in $prefix/home)"
}

if [ -n "$dry_run" ]; then
    mkdir -p "$bin"
    if [ "$name" != volee ]; then
        write_wrapper
    fi
    exit 0
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

target="$(rustc -vV | sed -n 's/^host: //p')"
echo "target: $target"

dist build --artifacts=local --target "$target"
dist build --artifacts=global

work="$(mktemp -d)"
server=""
cleanup() {
    # By its job, the only one, and not by its number: once it ended, that
    # number may be another program's.
    [ -n "$server" ] && kill %1 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM

cp target/distrib/volee-cli-installer.sh "$work/"
cp target/distrib/volee-cli-"$target".tar.xz "$work/"
cp target/distrib/volee-cli-"$target".tar.xz.sha256 "$work/"

# The installer cannot verify a checksum it was not generated with (CI builds
# it after the archives, so the published one can): check it here.
(cd "$work" && shasum -a 256 -c "volee-cli-$target.tar.xz.sha256")

# The installer's receipt goes under this run's own XDG_CONFIG_HOME, never the
# real one. The fingerprint of the real one is taken now and checked at the end
# (and on any exit after the install).
xdg="$prefix/xdg-config"
mkdir -p "$xdg"
before="$(real_config_fingerprint)"

port="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$work" >/dev/null 2>&1 &
server=$!
sleep 1

# VOLEE_CLI_DOWNLOAD_URL replaces the GitHub release URL; INSTALL_DIR puts the
# binary in PREFIX instead of ~/.local/bin; NO_MODIFY_PATH leaves the shell
# profile alone.
XDG_CONFIG_HOME="$xdg" \
    VOLEE_CLI_DOWNLOAD_URL="http://127.0.0.1:$port" \
    VOLEE_CLI_INSTALL_DIR="$bin" \
    VOLEE_CLI_NO_MODIFY_PATH=1 \
    sh "$work/volee-cli-installer.sh"

after="$(real_config_fingerprint)"
if [ "$before" != "$after" ]; then
    echo "$0: FAIL: ~/.config/volee-cli changed during the install" >&2
    echo "--- before" >&2
    echo "$before" >&2
    echo "--- after" >&2
    echo "$after" >&2
    exit 1
fi
[ -f "$xdg/volee-cli/volee-cli-receipt.json" ] || {
    echo "$0: FAIL: no receipt under $xdg/volee-cli" >&2
    exit 1
}
echo "receipt: $xdg/volee-cli/volee-cli-receipt.json ($(printf '%s\n' "$before" | grep -c .) file(s) of ~/.config/volee-cli unchanged)"

"$bin/volee" --version

if [ "$name" != volee ]; then
    write_wrapper
fi
