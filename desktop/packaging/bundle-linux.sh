#!/bin/sh
# sanskrit-tools-<version>-linux-<arch>.tar.zst: the binary with its data, unpacked ready to run.
#   packaging/bundle-linux.sh <binary> <data dir> <version> [out dir]
set -eu
bin=$1
data=$2
version=$3
out=$(mkdir -p "${4:-dist}" && cd "${4:-dist}" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
name="sanskrit-tools-$version-linux-$(uname -m)"

tmp=$(mktemp -d -p "$out")
trap 'rm -rf "$tmp"' EXIT
stage="$tmp/$name"
mkdir -p "$stage/data" "$stage/licenses"
install -m 755 "$bin" "$stage/sanskrit-tools"
install -m 755 "$here/linux/install.sh" "$stage/"
install -m 644 "$here/linux/sanskrit-tools.desktop" "$here/README.txt" "$stage/"
install -m 644 "$here/../assets/icon_512.png" "$stage/sanskrit-tools.png"
install -m 644 "$here/../assets/fonts/OFL.txt" "$here/../assets/fonts/LICENSE-DejaVu.txt" "$stage/licenses/"
for f in dict.db manifest.json ATTRIBUTION.txt; do
  ln "$data/$f" "$stage/data/$f" 2>/dev/null || cp "$data/$f" "$stage/data/$f"
done

# as someone who unpacks it would: the data is found beside the program
(cd / && "$stage/sanskrit-tools" --check)
tar -C "$tmp" -cf - "$name" | zstd -q -T0 "-${ZSTD_LEVEL:-19}" --long=27 -f -o "$out/$name.tar.zst"
echo "$out/$name.tar.zst"
