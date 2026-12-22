#!/usr/bin/env bash
# Build the local `wayle` release binary and produce the wayle-local Arch
# package (.pkg.tar.zst). Self-contained: regenerates the PKGBUILD if it is
# missing (it is untracked and easily wiped by a git reset/reclone).
#
# Usage:
#   packaging/arch/build.sh            # build binary + package
#   packaging/arch/build.sh --no-build # skip cargo, repackage existing binary
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"

if [[ "${1:-}" != "--no-build" ]]; then
    echo "==> Building release binaries (LTO — this takes ~10 min)..."
    ( cd "$REPO_ROOT" && cargo build --release -p wayle -p wayle-settings )
fi

BINS=(wayle wayle-settings)

for bin in "${BINS[@]}"; do
    if [[ ! -x "$REPO_ROOT/target/release/$bin" ]]; then
        echo "error: $REPO_ROOT/target/release/$bin not found (run without --no-build)" >&2
        exit 1
    fi
done

echo "==> Staging binaries into packaging/arch/"
for bin in "${BINS[@]}"; do
    install -m755 "$REPO_ROOT/target/release/$bin" "$SCRIPT_DIR/$bin"
done

if [[ ! -f "$SCRIPT_DIR/PKGBUILD" ]]; then
    echo "==> PKGBUILD missing — regenerating"
    cat > "$SCRIPT_DIR/PKGBUILD" <<'PKGBUILD'
# Maintainer: local build
# Prebuilt, locally-compiled `wayle` binary (patched with battery OSD events).
# Reuses every other file from the currently installed wayle package and
# swaps in the local `wayle` and `wayle-settings` binaries, so it is a complete
# drop-in replacement and needs no completion regeneration.
pkgname=wayle-local
pkgver=0.7.0
pkgrel=1
pkgdesc="Wayland shell (locally-built wayle binary with battery OSD events)"
arch=('x86_64')
url="https://wayle.app/"
license=('MIT')
provides=('wayle' 'wayle-bin')
conflicts=('wayle-bin')
replaces=('wayle-bin')
# Reuse whatever the installed wayle-bin already pulls in at runtime.
depends=('hicolor-icon-theme')
optdepends=('pipewire-pulseaudio' 'wireplumber' 'networkmanager' 'bluez'
            'upower' 'power-profiles-daemon')
options=('!strip')  # binary is already built without debuginfo
source=('wayle' 'wayle-settings')
sha256sums=('SKIP' 'SKIP')

package() {
    # After the first install, wayle-local replaces wayle-bin, so copy from
    # whichever of the two is installed.
    local _srcpkg=wayle-bin
    pacman -Qq wayle-bin &>/dev/null || _srcpkg=wayle-local

    local _files
    _files="$(pacman -Ql "$_srcpkg")" || {
        echo "error: neither wayle-bin nor wayle-local is installed" >&2
        return 1
    }

    # Copy every regular file the installed package owns, preserving mode.
    while read -r _pkg _path; do
        [ -f "$_path" ] || continue
        install -Dm"$(stat -c%a "$_path")" "$_path" "$pkgdir$_path"
    done <<< "$_files"

    # Overwrite the shell and settings binaries with our builds.
    install -Dm755 "$srcdir/wayle" "$pkgdir/usr/bin/wayle"
    install -Dm755 "$srcdir/wayle-settings" "$pkgdir/usr/bin/wayle-settings"
}
PKGBUILD
fi

echo "==> Running makepkg"
( cd "$SCRIPT_DIR" && makepkg -f )

pkg="$(ls -t "$SCRIPT_DIR"/*.pkg.tar.zst | head -1)"

echo "==> Verifying packaged binaries match the build"
for bin in "${BINS[@]}"; do
    built="$(sha256sum "$REPO_ROOT/target/release/$bin" | cut -d' ' -f1)"
    packed="$(tar --use-compress-program=unzstd -xO -f "$pkg" "usr/bin/$bin" | sha256sum | cut -d' ' -f1)"
    if [[ "$built" != "$packed" ]]; then
        echo "error: packaged $bin ($packed) != build ($built)" >&2
        exit 1
    fi
done

echo "==> Done: $pkg"
echo "    Install with: sudo pacman -U '$pkg'"
