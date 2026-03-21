#!/bin/zsh

set -euo pipefail

SCRIPT_DIR="${0:A:h}"
PROJECT_ROOT="${SCRIPT_DIR:h}"
BASE_VERSION="$(
  sed -n 's/^version = "\(.*\)"/\1/p' "$PROJECT_ROOT/Cargo.toml" | head -n 1
)"
BUILD_STAMP="${AMSDASH_BUILD_STAMP:-$(date +%Y%m%d%H%M%S)}"
INSTALLER_VERSION="${BASE_VERSION}.${BUILD_STAMP}"

if [[ -z "$BASE_VERSION" ]]; then
  echo "Could not determine version from Cargo.toml" >&2
  exit 1
fi

INSTALL_ROOT="$PROJECT_ROOT/target/installer/root"
PAYLOAD_LIB_DIR="$INSTALL_ROOT/usr/local/lib/amsdash"
PAYLOAD_BIN_DIR="$INSTALL_ROOT/usr/local/bin"
ARTIFACT_ROOT="$PROJECT_ROOT/target/installer"
PKG_PATH="$ARTIFACT_ROOT/amsdash-${INSTALLER_VERSION}.pkg"
LATEST_PKG_PATH="$ARTIFACT_ROOT/amsdash-latest.pkg"
DMG_STAGING_DIR="$ARTIFACT_ROOT/dmg"
DMG_PATH="$ARTIFACT_ROOT/amsdash-${INSTALLER_VERSION}.dmg"
LATEST_DMG_PATH="$ARTIFACT_ROOT/amsdash-latest.dmg"
BINARY_SOURCE="$PROJECT_ROOT/target/release/amsdash"
HELPER_SOURCE="$PROJECT_ROOT/scripts/fetch_data.py"
README_SOURCE="$PROJECT_ROOT/README.md"
WRAPPER_PATH="$PAYLOAD_BIN_DIR/amsdash"
INSTALLED_BINARY_PATH="$PAYLOAD_LIB_DIR/amsdash-bin"
INSTALLED_HELPER_PATH="$PAYLOAD_LIB_DIR/fetch_data.py"

cargo build --release --manifest-path "$PROJECT_ROOT/Cargo.toml"

rm -rf "$INSTALL_ROOT" "$DMG_STAGING_DIR"
mkdir -p "$PAYLOAD_LIB_DIR" "$PAYLOAD_BIN_DIR" "$DMG_STAGING_DIR"

cp "$BINARY_SOURCE" "$INSTALLED_BINARY_PATH"
cp "$HELPER_SOURCE" "$INSTALLED_HELPER_PATH"

cat >"$WRAPPER_PATH" <<'EOF'
#!/bin/zsh

set -euo pipefail

INSTALL_DIR="/usr/local/lib/amsdash"
export AMSDASH_HELPER="$INSTALL_DIR/fetch_data.py"

if ! command -v python3 >/dev/null 2>&1; then
  echo "amsdash needs python3 on your PATH to run the bundled data helper."
  echo "Install Python 3 locally, then run 'amsdash' again."
  exit 1
fi

exec "$INSTALL_DIR/amsdash-bin"
EOF

chmod +x "$INSTALLED_BINARY_PATH" "$INSTALLED_HELPER_PATH" "$WRAPPER_PATH"

pkgbuild \
  --root "$INSTALL_ROOT" \
  --identifier "local.amsdash.cli" \
  --version "$INSTALLER_VERSION" \
  --install-location / \
  "$PKG_PATH" >/dev/null

cp "$PKG_PATH" "$LATEST_PKG_PATH"

cp "$PKG_PATH" "$DMG_STAGING_DIR/"
cp "$README_SOURCE" "$DMG_STAGING_DIR/README.md"

rm -f "$DMG_PATH"
hdiutil create \
  -volname "amsdash installer" \
  -srcfolder "$DMG_STAGING_DIR" \
  -ov \
  -format UDZO \
  "$DMG_PATH" >/dev/null

cp "$DMG_PATH" "$LATEST_DMG_PATH"

echo "Installer package created at: $PKG_PATH"
echo "DMG created at: $DMG_PATH"
echo "Latest installer aliases updated:"
echo "  $LATEST_PKG_PATH"
echo "  $LATEST_DMG_PATH"
echo "Installed command path after running the package: /usr/local/bin/amsdash"
