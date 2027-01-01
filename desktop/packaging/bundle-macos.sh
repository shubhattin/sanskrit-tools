#!/bin/sh
# sanskrit-tools-<version>-macos.dmg: "Sanskrit Tools.app" with its data inside, one binary for
# Apple silicon and Intel. Run on a Mac:
#   packaging/bundle-macos.sh <arm64 binary> <x86_64 binary> <data dir> <version> [out dir]
# Signed ad hoc (Apple silicon runs only signed code): there is no Apple Developer ID behind it, so
# macOS asks to allow the app on its first start.
set -eu
arm=$1
intel=$2
data=$3
version=$4
out=$(mkdir -p "${5:-dist}" && cd "${5:-dist}" && pwd)
here=$(cd "$(dirname "$0")" && pwd)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
stage="$tmp/stage"
app="$stage/Sanskrit Tools.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/data" "$app/Contents/Resources/licenses"
if [ "$arm" = "$intel" ]; then
  cp "$arm" "$app/Contents/MacOS/sanskrit-tools"
else
  lipo -create -output "$app/Contents/MacOS/sanskrit-tools" "$arm" "$intel"
fi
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
# the data is found inside the bundle
(cd / && "$app/Contents/MacOS/sanskrit-tools" --check)

ln -s /Applications "$stage/Applications"
cp "$here/README.txt" "$stage/"
dmg="$out/sanskrit-tools-$version-macos.dmg"
rm -f "$dmg"
# ULMO: LZMA, readable from macOS 10.15
hdiutil create -volname "Sanskrit Tools" -srcfolder "$stage" -fs HFS+ -format ULMO -ov "$dmg"
hdiutil verify "$dmg"
echo "$dmg"
