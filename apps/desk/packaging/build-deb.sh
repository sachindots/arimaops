#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(dpkg --print-architecture)" = amd64 ] || { echo 'This package targets x86-64 Ubuntu/Debian.' >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/arima-build/target-arima-public}"
export TMPDIR="${TMPDIR:-$HOME/.cache/arima-build/tmp}"
mkdir -p "$CARGO_TARGET_DIR" "$TMPDIR"

version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
test "$version" = "$(node -p 'require("./package.json").version')"
output="${1:-$PWD/ArimaOps-Desk-$version-amd64.deb}"

# Ensure self-contained UI bundle exists
test -f public/index.html || { echo 'public/index.html missing; run node build.cjs first.' >&2; exit 1; }

cargo build --locked --release
binary="$CARGO_TARGET_DIR/release/arimaops-desk"
"$binary" --version

temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
app="$temp/usr/lib/arimaops-desk"
mkdir -p "$temp/DEBIAN" "$temp/usr/bin" "$app/ui" "$app/public" \
         "$temp/usr/share/applications" \
         "$temp/usr/share/icons/hicolor/scalable/apps" \
         "$temp/usr/share/doc/arimaops-desk"

install -m 0755 "$binary" "$app/arimaops-desk"
install -m 0644 ui/GeistMono-Regular.ttf "$app/ui/"
install -m 0644 public/index.html "$app/public/"
install -m 0644 packaging/arimaops-desk.desktop "$temp/usr/share/applications/"
install -m 0644 packaging/arimaops-desk.svg "$temp/usr/share/icons/hicolor/scalable/apps/arimaops-desk.svg"
cat licenses/*.txt THIRD-PARTY-RUST.txt > "$temp/usr/share/doc/arimaops-desk/copyright"
install -m 0644 README.md "$temp/usr/share/doc/arimaops-desk/"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$temp/usr/share/applications/arimaops-desk.desktop"
fi
ln -s ../lib/arimaops-desk/arimaops-desk "$temp/usr/bin/arimaops"
chmod 755 "$temp"

min_libc=$(objdump -T "$binary" | sed -nE 's/^.*\(GLIBC_([0-9.]+)\).*$/\1/p' | sort -V | tail -1)
test -n "$min_libc"
cat > "$temp/DEBIAN/control" <<EOF
Package: arimaops-desk
Version: $version-1
Architecture: amd64
Section: devel
Priority: optional
Maintainer: ArimaOps <sachinselvarajuofficial@gmail.com>
Homepage: https://arimaops.tech
Installed-Size: $(du -sk "$temp/usr" | cut -f1)
Depends: git, diffutils, libc6 (>= $min_libc), libgcc-s1, libglib2.0-0t64 | libglib2.0-0, libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0 (>= 2.40), libjavascriptcoregtk-4.1-0, libvte-2.91-0, libsqlite3-0
Recommends: bubblewrap, poppler-utils, unzip, curl, xdg-desktop-portal
Suggests: tesseract-ocr, tesseract-ocr-eng, espeak-ng, libnotify-bin
Description: Agentic Development Environment for Linux
 Run Claude, Codex, Antigravity and Copilot in isolated copies of your Git
 repositories. Track sprints on per-project Goal Boards, review diffs and GFM
 Markdown, auto-discover MCP servers and Skills, and approve every apply.
EOF
dpkg-deb --root-owner-group --build "$temp" "$output"
echo "Built $output"
