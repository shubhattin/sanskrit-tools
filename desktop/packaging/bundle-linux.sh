#!/bin/sh
# sanskrit-tools-<version>-linux-<arch>.AppImage: one file with the program and its data inside;
# make it executable and run it. Nothing is installed.
#   packaging/bundle-linux.sh <binary> <data dir> <version> [out dir]
# The AppImage tools are downloaded (pinned, sha256-checked) into $APPIMAGE_TOOLS, by default
# ~/.cache/sanskrit-tools-build.
set -eu
bin=$1
data=$2
version=$3
out=$(mkdir -p "${4:-dist}" && cd "${4:-dist}" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
. "$here/tools.env"
arch=$(uname -m)
name="sanskrit-tools-$version-linux-$arch"

# appimagetool 1.9.1 and the static type-2 runtime: no libfuse2 needed where it runs
tools=${APPIMAGE_TOOLS:-"${XDG_CACHE_HOME:-$HOME/.cache}/sanskrit-tools-build"}
mkdir -p "$tools"
fetch() { # <url> <file> <sha256>
  if [ -f "$tools/$2" ] && echo "$3  $tools/$2" | sha256sum -c --status; then return; fi
  curl -fL --retry 5 --retry-all-errors -o "$tools/$2.part" "$1"
  echo "$3  $tools/$2.part" | sha256sum -c --status || { echo "bad sha256: $1" >&2; exit 1; }
  mv "$tools/$2.part" "$tools/$2"
}
fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  appimagetool-x86_64.AppImage "$APPIMAGETOOL_SHA256"
fetch "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$arch" \
  "runtime-$arch" "$RUNTIME_SHA256"
chmod +x "$tools/appimagetool-x86_64.AppImage"

tmp=$(mktemp -d -p "$out")
trap 'rm -rf "$tmp"' EXIT
dir="$tmp/SanskritTools.AppDir"
mkdir -p "$dir/usr/bin/data" "$dir/usr/share/doc/sanskrit-tools"
install -m 755 "$bin" "$dir/usr/bin/sanskrit-tools"
# the program looks for data/ beside itself
for f in dict.db manifest.json ATTRIBUTION.txt; do
  ln "$data/$f" "$dir/usr/bin/data/$f" 2>/dev/null || cp "$data/$f" "$dir/usr/bin/data/$f"
done
install -m 644 "$here/README.txt" "$here/../assets/fonts/OFL.txt" "$here/../assets/fonts/LICENSE-DejaVu.txt" \
  "$dir/usr/share/doc/sanskrit-tools/"
install -m 644 "$here/linux/sanskrit-tools.desktop" "$dir/"
install -m 644 "$here/../assets/icon_512.png" "$dir/sanskrit-tools.png"
ln -s sanskrit-tools.png "$dir/.DirIcon"
ln -s usr/bin/sanskrit-tools "$dir/AppRun"

# (the tool is an AppImage too: unpacked and run, so it needs no FUSE here)
ARCH=$arch APPIMAGE_EXTRACT_AND_RUN=1 "$tools/appimagetool-x86_64.AppImage" --no-appstream \
  --runtime-file "$tools/runtime-$arch" --comp zstd "$dir" "$out/$name.AppImage" >/dev/null
chmod +x "$out/$name.AppImage"

# as a reader runs it; where FUSE is not allowed (some CI machines), unpacked instead
if ! (cd / && "$out/$name.AppImage" --check); then
  echo "FUSE is not usable here: checking the unpacked image instead"
  (cd / && "$out/$name.AppImage" --appimage-extract-and-run --check)
fi
echo "$out/$name.AppImage"
