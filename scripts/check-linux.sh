#!/bin/sh
# Runs clippy for Linux (x86_64) from another system: what only Linux compiles,
# or leaves unused, shows here and not only in CI. Nothing runs on Linux: the
# tests are compiled, not started.
#
#   scripts/check-linux.sh
#
# It needs zig, used as the C compiler (ZIG names another binary), and the
# Linux target of the pinned toolchain. It installs neither: it says what is
# missing. It builds in target/linux; `cargo clean --target-dir target/linux`
# removes that.
set -eu

cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu

zig="${ZIG:-}"
if [ -z "$zig" ]; then
    zig="$(command -v zig || true)"
    for keg in /opt/homebrew/opt/zig*/bin/zig /usr/local/opt/zig*/bin/zig; do
        [ -n "$zig" ] || [ ! -x "$keg" ] || zig="$keg"
    done
fi

missing=0
if [ -z "$zig" ] || ! "$zig" version >/dev/null 2>&1; then
    echo "check-linux: zig is missing. Install it (brew install zig, or https://ziglang.org/download), or set ZIG to its path." >&2
    missing=1
fi
if [ ! -d "$(rustc --print sysroot)/lib/rustlib/$target/lib" ]; then
    echo "check-linux: the Rust target is missing. Run: rustup target add $target" >&2
    missing=1
fi
[ "$missing" -eq 0 ] || exit 1

tools="$(mktemp -d)"
trap 'rm -r "$tools"' EXIT
trap 'exit 1' INT TERM

# zig names the target its own way: the one the cc crate adds is dropped.
wrap() {
    cat >"$tools/$1" <<EOF
#!/bin/sh
for a do
    shift
    case "\$a" in --target=* | -m64) ;; *) set -- "\$@" "\$a" ;; esac
done
exec "$zig" $1 -target x86_64-linux-gnu "\$@"
EOF
}
wrap cc
wrap c++
printf '#!/bin/sh\nexec "%s" ar "$@"\n' "$zig" >"$tools/ar"
chmod +x "$tools/cc" "$tools/c++" "$tools/ar"

export CC_x86_64_unknown_linux_gnu="$tools/cc"
export CXX_x86_64_unknown_linux_gnu="$tools/c++"
export AR_x86_64_unknown_linux_gnu="$tools/ar"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$tools/cc"
cargo clippy --target "$target" --target-dir target/linux \
    --workspace --all-targets --all-features --locked -- -D warnings
