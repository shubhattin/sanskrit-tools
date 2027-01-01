#!/bin/sh
# Sanskrit Tools: puts it in your app menu (for your user, no root needed).
#   ./install.sh              install (or update)
#   ./install.sh --uninstall  remove it again
# The app and its data (1.4 GB) go to ~/.local/share/sanskrit-tools, with a link in ~/.local/bin.
# It also runs from this folder as it is: ./sanskrit-tools
set -eu

here=$(cd "$(dirname "$0")" && pwd)
share="${XDG_DATA_HOME:-$HOME/.local/share}"
app="$share/sanskrit-tools"
bin="$HOME/.local/bin/sanskrit-tools"
desktop="$share/applications/sanskrit-tools.desktop"
icon="$share/icons/hicolor/512x512/apps/sanskrit-tools.png"

refresh() {
  update-desktop-database "$share/applications" 2>/dev/null || true
  gtk-update-icon-cache -q "$share/icons/hicolor" 2>/dev/null || true
}

if [ "${1:-}" = "--uninstall" ]; then
  # only what this script put there
  rm -f "$bin" "$desktop" "$icon" "$app/sanskrit-tools"
  rm -f "$app/data/dict.db" "$app/data/manifest.json" "$app/data/ATTRIBUTION.txt"
  rmdir "$app/data" "$app" 2>/dev/null || true
  refresh
  echo "Sanskrit Tools removed (its settings stay in ${XDG_CONFIG_HOME:-$HOME/.config}/sanskrit-tools)."
  exit 0
fi

if [ "$here" = "$app" ]; then
  echo "Run this from the unpacked download, not from $app" >&2
  exit 1
fi
mkdir -p "$app/data" "$(dirname "$bin")" "$(dirname "$desktop")" "$(dirname "$icon")"
# (the new file beside the old one, then in its place: a running app keeps the one it has open)
for f in data/dict.db data/manifest.json data/ATTRIBUTION.txt sanskrit-tools; do
  cp "$here/$f" "$app/$f.new"
  mv -f "$app/$f.new" "$app/$f"
done
chmod 755 "$app/sanskrit-tools"
ln -sf "$app/sanskrit-tools" "$bin"
install -m 644 "$here/sanskrit-tools.png" "$icon"
# the full path: ~/.local/bin is not on every PATH the app menu uses
sed "s|^Exec=.*|Exec=\"$app/sanskrit-tools\"|" "$here/sanskrit-tools.desktop" > "$desktop"
refresh
echo "Sanskrit Tools is installed: open it from your app menu, or run $bin"
