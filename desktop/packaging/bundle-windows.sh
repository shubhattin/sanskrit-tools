#!/bin/sh
# sanskrit-tools-<version>-windows-x64.zip: the program with its data. In Git Bash, with 7-Zip:
#   packaging/bundle-windows.sh <exe> <data dir> <version> [out dir]
set -eu
exe=$1
data=$2
version=$3
out=$(mkdir -p "${4:-dist}" && cd "${4:-dist}" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
name="sanskrit-tools-$version-windows-x64"

stage="$out/stage/$name"
rm -rf "$out/stage"
mkdir -p "$stage/data" "$stage/licenses"
cp "$exe" "$stage/sanskrit-tools.exe"
cp "$here/README.txt" "$stage/"
cp "$here/../assets/fonts/OFL.txt" "$here/../assets/fonts/LICENSE-DejaVu.txt" "$stage/licenses/"
cp "$data/dict.db" "$data/manifest.json" "$data/ATTRIBUTION.txt" "$stage/data/"

(cd "$stage" && ./sanskrit-tools.exe --check)
# plain deflate: Explorer opens it
(cd "$out/stage" && 7z a -tzip -mm=Deflate -mx=7 -mmt=on "../$name.zip" "$name" >/dev/null)
rm -rf "$out/stage"
echo "$out/$name.zip"
