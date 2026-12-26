#!/bin/sh
# Optional per-user application menu entry for an extracted Linux bundle.
set -eu
dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
case "$dir" in
    *[!a-zA-Z0-9_./\ -]*) echo "Move Canopy to a simple path first." >&2; exit 1 ;;
esac
apps="${XDG_DATA_HOME:-"$HOME/.local/share"}/applications"
mkdir -p "$apps"
cat > "$apps/com.gabecodez.canopy.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Canopy Desk
Exec="$dir/Canopy"
Icon=$dir/canopy.png
StartupWMClass=Canopy
Categories=Utility;Accessibility;
Terminal=false
DESKTOP
