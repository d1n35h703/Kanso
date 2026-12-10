#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Arch Linux Native Packaging & Distribution Script
# Targets: Standalone portable tar.gz distribution & pacman PKGBUILD integration
# Platform: Arch Linux + KDE Plasma + Wayland (x86_64)
# ============================================================================

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD_DIR="${REPO_ROOT}/target/arch-package"
DIST_DIR="${REPO_ROOT}/dist-package"
VERSION="0.2.0"
PKG_NAME="personal-desktop-hub"
ARCH="x86_64"

echo "=== Packaging Personal Desktop Hub for Arch Linux (${ARCH}) ==="
echo "Repository Root: ${REPO_ROOT}"

# 1. Clean previous build artifacts
rm -rf "${BUILD_DIR}" "${DIST_DIR}"
mkdir -p "${BUILD_DIR}/bin"
mkdir -p "${BUILD_DIR}/share/applications"
mkdir -p "${BUILD_DIR}/share/icons/hicolor/128x128/apps"
mkdir -p "${DIST_DIR}"

# 2. Build Frontend
echo "Building frontend..."
cd "${REPO_ROOT}"
pnpm run build

# 3. Build Backend Release Binary
echo "Building Rust release binary..."
cargo build --release --manifest-path "${REPO_ROOT}/src-tauri/Cargo.toml"

# 4. Assemble package filesystem
echo "Assembling XDG compliant filesystem tree..."
cp "${REPO_ROOT}/src-tauri/target/release/personal-desktop-hub" "${BUILD_DIR}/bin/${PKG_NAME}"
chmod 755 "${BUILD_DIR}/bin/${PKG_NAME}"

# XDG Desktop entry
cat << 'EOF' > "${BUILD_DIR}/share/applications/${PKG_NAME}.desktop"
[Desktop Entry]
Name=Personal Desktop Hub
Comment=Single-user personal desktop library and workspace for Arch Linux
Exec=personal-desktop-hub
Icon=personal-desktop-hub
Terminal=false
Type=Application
Categories=Utility;Office;ProjectManagement;
StartupWMClass=personal-desktop-hub
EOF

# Application icon
if [ -f "${REPO_ROOT}/src-tauri/icons/128x128.png" ]; then
    cp "${REPO_ROOT}/src-tauri/icons/128x128.png" "${BUILD_DIR}/share/icons/hicolor/128x128/apps/${PKG_NAME}.png"
fi

# 5. Create Standalone Portable Archive (.tar.gz) & Compute SHA-256
ARCHIVE_NAME="${PKG_NAME}-${VERSION}-${ARCH}.tar.gz"
echo "Creating distribution tarball: ${ARCHIVE_NAME}..."
tar -czf "${DIST_DIR}/${ARCHIVE_NAME}" -C "${BUILD_DIR}" .
ARCHIVE_SHA256="$(sha256sum "${DIST_DIR}/${ARCHIVE_NAME}" | awk '{print $1}')"

# 6. Generate Arch Linux PKGBUILD template
cat << EOF > "${DIST_DIR}/PKGBUILD"
# Maintainer: d1n35h703 <personal-desktop-hub@local>
pkgname=${PKG_NAME}
pkgver=${VERSION}
pkgrel=1
pkgdesc="Single-user personal desktop library and workspace for Arch Linux / KDE Wayland"
arch=('x86_64')
url="https://github.com/d1n35h703/personal-desktop-hub"
license=('MIT')
depends=('webkit2gtk-4.1' 'gtk3' 'sqlite' 'openssl')
source=("${ARCHIVE_NAME}")
sha256sums=('${ARCHIVE_SHA256}')

package() {
    cd "\$srcdir"
    install -Dm755 "bin/${PKG_NAME}" "\$pkgdir/usr/bin/${PKG_NAME}"
    install -Dm644 "share/applications/${PKG_NAME}.desktop" "\$pkgdir/usr/share/applications/${PKG_NAME}.desktop"
    if [ -f "share/icons/hicolor/128x128/apps/${PKG_NAME}.png" ]; then
        install -Dm644 "share/icons/hicolor/128x128/apps/${PKG_NAME}.png" "\$pkgdir/usr/share/icons/hicolor/128x128/apps/${PKG_NAME}.png"
    fi
}
EOF

echo "Packaging complete!"
echo "Artifact: ${DIST_DIR}/${ARCHIVE_NAME} ($(du -h "${DIST_DIR}/${ARCHIVE_NAME}" | cut -f1))"
echo "PKGBUILD generated: ${DIST_DIR}/PKGBUILD"
