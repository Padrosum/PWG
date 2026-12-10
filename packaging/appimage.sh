#!/bin/sh
# Pbattle AppImage'ı: target/pbattle-<sürüm>-x86_64.AppImage
#
# İkili, eski bir glibc (Debian bookworm, 2.36) üstünde podman ya da docker
# kapsayıcısında derlenir; böylece Arch'ta yapılan paket Ubuntu 24.04 ve
# Fedora gibi dağıtımlarda da açılır. Kapsayıcı yoksa ya da `--yerel`
# verilirse ikili bu makinede derlenir (yalnız bu glibc ve üstünde açılır).
#
# Grafik, ses ve yazı tipi kitaplıkları (Vulkan, Wayland/X11, ALSA,
# fontconfig) pakete konmaz; her masaüstünde bulunurlar ve sürücüyle
# uyumlu olmaları gerekir.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
cd "$here"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
arch=x86_64
image=docker.io/library/rust:1-slim-bookworm
tools="$here/target/appimage-tools"
appdir="$here/target/appimage/Pbattle.AppDir"
out="$here/target/pbattle-$version-$arch.AppImage"

engine=
if [ "${1:-}" != "--yerel" ]; then
    for e in podman docker; do
        if command -v "$e" >/dev/null 2>&1; then
            engine=$e
            break
        fi
    done
fi

if [ -n "$engine" ]; then
    echo "Derleme: $engine, $image"
    # Ayrı hedef klasörü: yerel derlemenin önbelleğine karışmasın.
    "$engine" run --rm \
        -v "$here:/src:Z" \
        -v pbattle-cargo-registry:/usr/local/cargo/registry \
        -w /src \
        -e CARGO_TARGET_DIR=/src/target/appimage/build \
        "$image" sh -c '
            set -e
            apt-get update -qq
            apt-get install -y -qq --no-install-recommends pkg-config libasound2-dev libfontconfig1-dev >/dev/null
            cargo build --release --locked -p pbattle-app
        '
    bin="$here/target/appimage/build/release/pbattle"
else
    echo "Derleme: yerel (glibc $(ldd --version | head -n1 | awk '{print $NF}'))"
    cargo build --release --locked -p pbattle-app
    bin="$here/target/release/pbattle"
fi

mkdir -p "$tools"
tool="$tools/appimagetool-$arch.AppImage"
if [ ! -x "$tool" ]; then
    echo "appimagetool indiriliyor"
    curl -sSfL -o "$tool.part" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage"
    chmod +x "$tool.part"
    mv "$tool.part" "$tool"
fi

rm -rf "$appdir"
install -Dm755 "$bin" "$appdir/usr/bin/pbattle"
install -Dm644 packaging/pbattle.desktop "$appdir/usr/share/applications/pbattle.desktop"
install -Dm644 packaging/pbattle.svg "$appdir/usr/share/icons/hicolor/scalable/apps/pbattle.svg"
install -Dm644 LICENSE "$appdir/usr/share/doc/pbattle/LICENSE"
install -Dm644 CREDITS.md "$appdir/usr/share/doc/pbattle/CREDITS.md"
cp packaging/pbattle.desktop "$appdir/pbattle.desktop"
cp packaging/pbattle.svg "$appdir/pbattle.svg"
ln -s pbattle.svg "$appdir/.DirIcon"
cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
exec "$here/usr/bin/pbattle" "$@"
EOF
chmod 755 "$appdir/AppRun"

# FUSE gerektirmesin diye araç kendini açıp çalışır.
ARCH=$arch "$tool" --appimage-extract-and-run --no-appstream "$appdir" "$out" >/dev/null
echo "AppImage hazır: $out"
echo "glibc gereksinimi: $(objdump -T "$bin" 2>/dev/null | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n1)"
