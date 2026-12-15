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
    [ -n "$server" ] && kill "$server" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM

cp target/distrib/volee-cli-installer.sh "$work/"
cp target/distrib/volee-cli-"$target".tar.xz "$work/"
cp target/distrib/volee-cli-"$target".tar.xz.sha256 "$work/"

# The installer cannot verify a checksum it was not generated with (CI builds
# it after the archives, so the published one can): check it here.
(cd "$work" && shasum -a 256 -c "volee-cli-$target.tar.xz.sha256")

port="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$work" >/dev/null 2>&1 &
server=$!
sleep 1

# VOLEE_CLI_DOWNLOAD_URL replaces the GitHub release URL; INSTALL_DIR puts the
# binary in PREFIX instead of ~/.local/bin; NO_MODIFY_PATH leaves the shell
# profile alone.
VOLEE_CLI_DOWNLOAD_URL="http://127.0.0.1:$port" \
    VOLEE_CLI_INSTALL_DIR="$bin" \
    VOLEE_CLI_NO_MODIFY_PATH=1 \
    sh "$work/volee-cli-installer.sh"

"$bin/volee" --version

if [ "$name" != volee ]; then
    write_wrapper
fi
