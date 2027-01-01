#!/bin/sh
# sanskrit-tools-<version>-macos-<arch>.zip: "Sanskrit Tools.app" with its data inside, for one kind of
# Mac (arm64: Apple silicon, x86_64: Intel). Run on a Mac:
#   packaging/bundle-macos.sh <binary> <arm64|x86_64> <data dir> <version> [out dir]
# Signed ad hoc (Apple silicon runs only signed code): there is no Apple Developer ID behind it, so
# macOS asks to allow the app on its first start.
set -eu
bin=$1
arch=$2
data=$3
version=$4
out=$(mkdir -p "${5:-dist}" && cd "${5:-dist}" && pwd)
here=$(cd "$(dirname "$0")" && pwd)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
stage="$tmp/stage"
app="$stage/Sanskrit Tools.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/data" "$app/Contents/Resources/licenses"
cp "$bin" "$app/Contents/MacOS/sanskrit-tools"
lipo -info "$app/Contents/MacOS/sanskrit-tools"
# (a bundle's version is numbers only: 0.1.0-alpha.1 → 0.1.0)
sed -e "s/@VERSION@/${version%%-*}/g" -e "s/@BUILD@/${BUILD:-1}/g" "$here/macos/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
cp "$data/dict.db" "$data/manifest.json" "$data/ATTRIBUTION.txt" "$app/Contents/Resources/data/"
cp "$here/../assets/fonts/OFL.txt" "$here/../assets/fonts/LICENSE-DejaVu.txt" "$app/Contents/Resources/licenses/"

iconset="$tmp/AppIcon.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$here/../assets/icon_512.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  if [ "$double" -le 512 ]; then
    sips -z "$double" "$double" "$here/../assets/icon_512.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
  fi
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"

codesign --force --timestamp=none --sign - "$app"
codesign --verify --strict --verbose "$app"
# the data is found inside the bundle (an Intel build runs through Rosetta on Apple silicon)
(cd / && "$app/Contents/MacOS/sanskrit-tools" --check)

zip="$out/sanskrit-tools-$version-macos-$arch.zip"
rm -f "$zip"
# ditto keeps what the app's signature covers; Finder opens the zip with a double-click
(cd "$stage" && ditto -c -k --zlibCompressionLevel 9 --keepParent "Sanskrit Tools.app" "$zip")
echo "$zip"
