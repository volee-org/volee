#!/bin/sh
# Pages through the TUI mockups in order.
# Usage: show.sh [all|large|small|color]   (default: what fits this terminal)
cd "$(dirname "$0")" || exit 1

mode=${1:-}
if [ -z "$mode" ]; then
    cols=$(stty size 2>/dev/null | cut -d" " -f2)
    if [ "${cols:-80}" -ge 190 ]; then mode=all; else mode=small; fi
fi

case $mode in
    all) set -- ./*.txt ;;
    large) set -- ./*-190x50.txt ;;
    small) set -- ./*-100x30.txt ;;
    color) set -- ./*.ansi ;;
    *)
        echo "usage: show.sh [all|large|small|color]" >&2
        exit 2
        ;;
esac

LESSCHARSET=utf-8 exec less -RS -P'%f  (%i of %m)   \:n next   \:p previous   q quit$' "$@"
