#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(dpkg --print-architecture)" = amd64 ] || { echo 'This package targets x86-64 Ubuntu.' >&2; exit 1; }
export CARGO_TARGET_DIR="$HOME/.cache/arima-build/target-arima"
export TMPDIR="$HOME/.cache/arima-build/tmp"
export NODE_PATH="$HOME/.cache/arima-build/deps/node_modules${NODE_PATH:+:$NODE_PATH}"
mkdir -p "$CARGO_TARGET_DIR" "$TMPDIR"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
test "$version" = "$(node -p 'require("./package.json").version')"
output="${1:-$PWD/ArimaOps-$version-3-amd64.deb}"
hands_target="$HOME/.cache/arima-build/target-d2"
CARGO_TARGET_DIR="$hands_target" cargo build --offline --locked --release --manifest-path ../D/Cargo.toml -p d-voice --bin arimaops-hands
cargo build --offline --locked --release
binary="$CARGO_TARGET_DIR/release/arimaops-desk"
"$binary" --version
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
app="$temp/usr/lib/arimaops-desk"
mkdir -p "$temp/DEBIAN" "$temp/usr/bin" "$app/ui" "$app/public" "$temp/usr/share/applications" \
         "$temp/usr/share/icons/hicolor/scalable/apps" "$temp/usr/share/doc/arimaops-desk"
install -m 0755 "$binary" "$app/arimaops-desk"
install -m 0755 "$hands_target/release/arimaops-hands" "$app/arimaops-hands"
install -m 0644 ui/GeistMono-Regular.ttf "$app/ui/"
install -m 0644 public/index.html "$app/public/"
install -m 0644 packaging/arimaops-desk.desktop "$temp/usr/share/applications/"
install -m 0644 ui/lion.svg "$temp/usr/share/icons/hicolor/scalable/apps/arimaops-desk.svg"
cat licenses/*.txt ../D/licenses/DeskDive-MIT.txt THIRD-PARTY-RUST.txt > "$temp/usr/share/doc/arimaops-desk/copyright"
install -m 0644 README.md REFERENCE.md RUST-PLAN.md "$temp/usr/share/doc/arimaops-desk/"
desktop-file-validate "$temp/usr/share/applications/arimaops-desk.desktop"
ln -s ../lib/arimaops-desk/arimaops-desk "$temp/usr/bin/arimaops"
chmod 755 "$temp"
min_libc=$(objdump -T "$binary" "$app/arimaops-hands" | sed -nE 's/^.*\(GLIBC_([0-9.]+)\).*$/\1/p' | sort -V | tail -1)
test -n "$min_libc"
cat > "$temp/DEBIAN/control" <<EOF
Package: arimaops-desk
Version: $version-3
Architecture: amd64
Section: devel
Priority: optional
Maintainer: ArimaOps <arimaops@localhost>
Installed-Size: $(du -sk "$temp/usr" | cut -f1)
Depends: git, diffutils, libc6 (>= $min_libc), libgcc-s1, libglib2.0-0t64 | libglib2.0-0, libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0 (>= 2.40), libjavascriptcoregtk-4.1-0, libvte-2.91-0, libsqlite3-0
Recommends: pipewire-bin, bubblewrap, poppler-utils, unzip, curl, xdg-desktop-portal, gstreamer1.0-tools, gstreamer1.0-pipewire, gstreamer1.0-plugins-good
Suggests: tesseract-ocr, tesseract-ocr-eng, espeak-ng, alsa-utils, libnotify-bin
Description: Give coding tasks to Codex, Claude, Antigravity and Copilot
 Agents work in a private copy of your project. Review the changes and the
 check result, then apply them. Includes chats, files, notes and terminals.
EOF
dpkg-deb --root-owner-group --build "$temp" "$output"
