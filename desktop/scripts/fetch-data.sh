#!/bin/sh
# The dictionary data of the release pinned in data-release.env → desktop/data (or the folder
# given). Needs curl, tar and zstd. Nothing to do when that data is there already.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
. "$here/data-release.env"
out=${1:-"$here/data"}
mkdir -p "$out"
if [ "$(cat "$out/.release" 2>/dev/null)" = "$DATA_SHA256" ] && [ -f "$out/dict.db" ]; then
  echo "$DATA_ASSET is already in $out"
  exit 0
fi
file="$out/$DATA_ASSET.part"
url="https://github.com/$DATA_REPO/releases/download/$(echo "$DATA_TAG" | sed 's/@/%40/')/$DATA_ASSET"
echo "downloading $url"
curl -fL --retry 5 --retry-all-errors -o "$file" "$url"
if command -v sha256sum >/dev/null; then got=$(sha256sum "$file"); else got=$(shasum -a 256 "$file"); fi
if [ "${got%% *}" != "$DATA_SHA256" ]; then
  echo "the download's sha256 is ${got%% *}, not $DATA_SHA256" >&2
  rm -f "$file"
  exit 1
fi
zstd -q -dc --long=27 "$file" | tar -xf - -C "$out" --strip-components=1
rm -f "$file"
echo "$DATA_SHA256" > "$out/.release"
ls -l "$out"
