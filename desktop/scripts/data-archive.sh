#!/bin/sh
# desktop/data → dist/sanskrit-tools-data-<version>.tar.zst, for a data release, and the lines of
# data-release.env that pin it. Publish it with (the app's builds then download it):
#   gh release create "desktop-data@v<version>" --prerelease --title … dist/sanskrit-tools-data-<version>.tar.zst
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/.*"data_version": "\(.*\)".*/\1/p' data/manifest.json)
asset="sanskrit-tools-data-$version.tar.zst"
mkdir -p dist
tar -cf - data/dict.db data/manifest.json data/ATTRIBUTION.txt | zstd -q -19 --long=27 -T0 -f -o "dist/$asset"
cat > data-release.env <<END
# The data release the builds use (scripts/fetch-data.sh); made by scripts/data-archive.sh
DATA_REPO=shubhattin/sanskrit-tools
DATA_TAG=desktop-data@v$version
DATA_ASSET=$asset
DATA_SHA256=$(sha256sum "dist/$asset" | cut -d' ' -f1)
END
cat data-release.env
