#!/usr/bin/env bash
# Makes the AppImage of the Qt app: one file that runs on most Linux systems.
#
# Usage: packaging/appimage.sh [output-dir]
#
# Before you start it:
#   * QMAKE must be the path of qmake from Qt 6.
#   * cargo build --release --locked --bin retract-qt
#   * The program "patchelf" must be there.
#
# The AppImage contains Qt, but not Python. It uses python3 of the system.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$(mkdir -p "${1:-$root}" && cd "${1:-$root}" && pwd)"
id=io.github.birdietx.Retract
version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$root/Cargo.toml")"
tools="$root/target/appimage"
: "${QMAKE:?Set QMAKE to the path of qmake from Qt 6}"

# The tools are AppImages too. With this, they do not need FUSE.
export APPIMAGE_EXTRACT_AND_RUN=1

# Downloads a tool, and checks that it is the file that we tested.
get() { # repository, version, file, checksum
    if [[ ! -f "$tools/$3" ]]; then
        curl -sSfL -o "$tools/$3.new" "https://github.com/$1/releases/download/$2/$3"
        echo "$4  $tools/$3.new" | sha256sum --check --quiet
        chmod +x "$tools/$3.new"
        mv "$tools/$3.new" "$tools/$3"
    fi
}
mkdir -p "$tools"
get linuxdeploy/linuxdeploy 1-alpha-20251107-1 linuxdeploy-x86_64.AppImage c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
get linuxdeploy/linuxdeploy-plugin-qt 1-alpha-20250213-1 linuxdeploy-plugin-qt-x86_64.AppImage 15106be885c1c48a021198e7e1e9a48ce9d02a86dd0a1848f00bdbf3c1c92724
get AppImage/appimagetool 1.9.1 appimagetool-x86_64.AppImage ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
get AppImage/type2-runtime 20251108 runtime-x86_64 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

# Each run starts with an empty folder.
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
app="$work/AppDir"

# 1. Our own files.
install -Dm644 "$root/data/$id.Qt.metainfo.xml" "$app/usr/share/metainfo/$id.Qt.metainfo.xml"
install -Dm644 "$root/data/icons/$id.svg" "$work/$id.Qt.svg"

# 2. The licenses. Most of them say that a copy must go with the program.
licenses="$app/usr/share/licenses/retract"
mkdir -p "$licenses/rust"
cp "$root/LICENSE" "$root/data/appimage/THIRD-PARTY.txt" "$root"/data/windows/licenses/*.txt "$licenses"
(cd "$root" && cargo vendor --quiet --locked --versioned-dirs "$work/vendor" > /dev/null)
(cd "$work/vendor" && find . -mindepth 2 -maxdepth 2 -type f \
    \( -iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'copyright*' -o -iname 'notice*' -o -iname 'unlicense*' \) \
    -exec cp --parents {} "$licenses/rust" \;)

# 3. The program, Qt, and the libraries that they need. "svg" shows the icons.
export QMAKE
export QML_SOURCES_PATHS="$root/crates/qt/qml"
export EXTRA_QT_MODULES="svg;waylandclient"
export EXTRA_PLATFORM_PLUGINS="libqwayland-egl.so;libqwayland-generic.so"
# The Qt tool does not copy these plugins. Without them, there is no window on
# Wayland.
plugins="$("$QMAKE" -query QT_INSTALL_PLUGINS)"
for file in "$plugins"/wayland-shell-integration/libxdg-shell.so \
    "$plugins"/wayland-graphics-integration-client/libqt-plugin-wayland-egl.so \
    "$plugins"/wayland-decoration-client/*.so; do
    install -Dm755 "$file" "$app/usr/plugins/${file#"$plugins/"}"
done
cd "$tools"
./linuxdeploy-x86_64.AppImage --appdir "$app" \
    --executable "$root/target/release/retract-qt" \
    --desktop-file "$root/data/$id.Qt.desktop" \
    --icon-file "$work/$id.Qt.svg" \
    --deploy-deps-only "$app/usr/plugins" \
    --plugin qt > linuxdeploy.log 2>&1 || { tail -n 40 linuxdeploy.log; exit 1; }

# The plugins must use the Qt libraries in the AppImage.
patchelf --set-rpath '$ORIGIN/../../lib' "$app"/usr/plugins/*/*.so

# If a Qt library comes from a different place, the app works here, but not on
# other computers.
while IFS= read -r file; do
    if env -u LD_LIBRARY_PATH ldd "$file" | grep -E 'libQt6.*(=> /|not found)' | grep -vF "$app/"; then
        echo "Error: $file does not use the Qt libraries in the AppImage" >&2
        exit 1
    fi
done < <(find "$app/usr/plugins" "$app/usr/qml" "$app/usr/bin" -type f \( -name '*.so' -o -name retract-qt \))

# 4. Everything into one file.
file="$out/Retract-$version-x86_64.AppImage"
ARCH=x86_64 VERSION="$version" ./appimagetool-x86_64.AppImage \
    --no-appstream --runtime-file runtime-x86_64 "$app" "$file"
echo "Wrote $file"
