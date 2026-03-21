#!/bin/zsh

set -euo pipefail

SCRIPT_DIR="${0:A:h}"
PROJECT_ROOT="${SCRIPT_DIR:h}"
BUILD_SCRIPT="$SCRIPT_DIR/build_dmg.sh"
UNINSTALL_SCRIPT="$SCRIPT_DIR/uninstall_local.sh"
LATEST_PKG_PATH="$PROJECT_ROOT/target/installer/amsdash-latest.pkg"

sudo -v

"$BUILD_SCRIPT"
"$UNINSTALL_SCRIPT"

if [[ ! -f "$LATEST_PKG_PATH" ]]; then
  echo "Expected installer package at $LATEST_PKG_PATH" >&2
  exit 1
fi

sudo installer -allowUntrusted -pkg "$LATEST_PKG_PATH" -target /

echo
echo "amsdash reinstalled."
echo "Command path: /usr/local/bin/amsdash"
echo "Run it in a new terminal with:"
echo "  amsdash"
