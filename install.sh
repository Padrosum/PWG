#!/bin/sh
# Pbattle kurulumu: ikiliyi ve masaüstü girdisini yerleştirir.
set -eu

mode="${1:-user}"
here=$(cd "$(dirname "$0")" && pwd)

cargo build --release -p pbattle-app

if [ "$mode" = "--system" ]; then
    prefix=/usr/local
    sudo install -Dm755 "$here/target/release/pbattle" "$prefix/bin/pbattle"
    sudo install -Dm644 "$here/packaging/pbattle.desktop" "$prefix/share/applications/pbattle.desktop"
    sudo install -Dm644 "$here/packaging/pbattle.svg" "$prefix/share/icons/hicolor/scalable/apps/pbattle.svg"
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        sudo gtk-update-icon-cache -q "$prefix/share/icons/hicolor" || true
    fi
else
    prefix="$HOME/.local"
    install -Dm755 "$here/target/release/pbattle" "$prefix/bin/pbattle"
    install -Dm644 "$here/packaging/pbattle.desktop" "$prefix/share/applications/pbattle.desktop"
    install -Dm644 "$here/packaging/pbattle.svg" "$prefix/share/icons/hicolor/scalable/apps/pbattle.svg"
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q "$prefix/share/icons/hicolor" || true
    fi
fi

printf 'Pbattle kuruldu: %s/bin/pbattle\n' "$prefix"
