#!/bin/zsh

set -euo pipefail

SCRIPT_DIR="${0:A:h}"
PROJECT_ROOT="${SCRIPT_DIR:h}"
VERSION="$(
  sed -n 's/^version = "\(.*\)"/\1/p' "$PROJECT_ROOT/Cargo.toml" | head -n 1
)"

if [[ -z "$VERSION" ]]; then
  echo "Could not determine version from Cargo.toml" >&2
  exit 1
fi

PORTABLE_ROOT="$PROJECT_ROOT/target/portable"
BUNDLE_DIR="$PORTABLE_ROOT/amsdash"
DMG_PATH="$PORTABLE_ROOT/amsdash-${VERSION}.dmg"
LAUNCHER_PATH="$BUNDLE_DIR/Run amsdash.command"
BINARY_SOURCE="$PROJECT_ROOT/target/release/amsdash"
HELPER_SOURCE="$PROJECT_ROOT/scripts/fetch_data.py"

cargo build --release --manifest-path "$PROJECT_ROOT/Cargo.toml"

rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR"

cp "$BINARY_SOURCE" "$BUNDLE_DIR/amsdash"
cp "$HELPER_SOURCE" "$BUNDLE_DIR/fetch_data.py"
cp "$PROJECT_ROOT/README.md" "$BUNDLE_DIR/README.md"

cat >"$LAUNCHER_PATH" <<'EOF'
#!/bin/zsh

set -euo pipefail

SCRIPT_DIR="${0:A:h}"
export AMSDASH_HELPER="$SCRIPT_DIR/fetch_data.py"

if ! command -v python3 >/dev/null 2>&1; then
  echo "amsdash needs python3 on your PATH to run the bundled data helper."
  echo "Install Python 3 locally, then launch this script again."
  read "?Press return to close..."
  exit 1
fi

exec "$SCRIPT_DIR/amsdash"
EOF

chmod +x "$BUNDLE_DIR/amsdash" "$BUNDLE_DIR/fetch_data.py" "$LAUNCHER_PATH"
rm -f "$DMG_PATH"

hdiutil create \
  -volname "amsdash" \
  -srcfolder "$BUNDLE_DIR" \
  -ov \
  -format UDZO \
  "$DMG_PATH" >/dev/null

echo "Portable folder created at: $BUNDLE_DIR"
echo "DMG created at: $DMG_PATH"
