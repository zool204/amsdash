#!/bin/zsh

set -euo pipefail

PACKAGE_ID="local.amsdash.cli"
INSTALL_BIN="/usr/local/bin/amsdash"
INSTALL_LIB="/usr/local/lib/amsdash"

sudo -v

if [[ -e "$INSTALL_BIN" ]]; then
  sudo rm -f "$INSTALL_BIN"
  echo "Removed $INSTALL_BIN"
fi

if [[ -d "$INSTALL_LIB" ]]; then
  sudo rm -rf "$INSTALL_LIB"
  echo "Removed $INSTALL_LIB"
fi

if pkgutil --pkg-info "$PACKAGE_ID" >/dev/null 2>&1; then
  sudo pkgutil --forget "$PACKAGE_ID" >/dev/null
  echo "Forgot package receipt $PACKAGE_ID"
fi

echo "Local amsdash install removed."
