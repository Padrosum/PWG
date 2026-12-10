#!/bin/sh
# PWG kurulumu: ikiliyi ve masaüstü girdisini yerleştirir.
set -eu

mode="${1:-user}"
here=$(cd "$(dirname "$0")" && pwd)

cargo build --release -p pwg-app

if [ "$mode" = "--system" ]; then
    prefix=/usr/local
    sudo install -Dm755 "$here/target/release/pwg" "$prefix/bin/pwg"
    sudo install -Dm644 "$here/packaging/pwg.desktop" "$prefix/share/applications/pwg.desktop"
    sudo install -Dm644 "$here/packaging/pwg.svg" "$prefix/share/icons/hicolor/scalable/apps/pwg.svg"
    # Eski ad (Pbattle) kurulumunu kaldır.
    sudo rm -f "$prefix/bin/pbattle" "$prefix/share/applications/pbattle.desktop" \
        "$prefix/share/icons/hicolor/scalable/apps/pbattle.svg"
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        sudo gtk-update-icon-cache -q "$prefix/share/icons/hicolor" || true
    fi
else
    prefix="$HOME/.local"
    install -Dm755 "$here/target/release/pwg" "$prefix/bin/pwg"
    install -Dm644 "$here/packaging/pwg.desktop" "$prefix/share/applications/pwg.desktop"
    install -Dm644 "$here/packaging/pwg.svg" "$prefix/share/icons/hicolor/scalable/apps/pwg.svg"
    # Eski ad (Pbattle) kurulumunu kaldır.
    rm -f "$prefix/bin/pbattle" "$prefix/share/applications/pbattle.desktop" \
        "$prefix/share/icons/hicolor/scalable/apps/pbattle.svg"
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q "$prefix/share/icons/hicolor" || true
    fi
fi

printf 'PWG kuruldu: %s/bin/pwg\n' "$prefix"
