#!/usr/bin/env bash
set -euo pipefail

if [ "$(id -u)" -ne 0 ] && [ -f "/usr/local/bin/zola" ] && command -v sudo >/dev/null 2>&1; then
    exec sudo bash "$0" "$@"
fi

rm -f /usr/local/bin/zola \
      /usr/local/share/applications/zola.desktop \
      /usr/local/share/icons/hicolor/256x256/apps/zola.png \
      "$HOME/.local/bin/zola" \
      "$HOME/.local/share/applications/zola.desktop" \
      "$HOME/.local/share/icons/hicolor/256x256/apps/zola.png"

echo "Đã gỡ cài đặt Zola."
