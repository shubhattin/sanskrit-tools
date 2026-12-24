#!/usr/bin/env bash
# Archive the 44 non-Heritage raw data files (dict_data/v2/) as a .tar.gz.
#
#   scripts/backup-data.sh [output-path]   # default: db/dict_data_v2.tar.gz
#
# Runs the three fetch scripts first, so the v2 archive is always complete and
# sha256-verified. Restore with: tar -xzf db/dict_data_v2.tar.gz -C dict_data
# Note: a full `scripts/seed.sh` also requires the legacy Sanskrit Heritage
# inflection StarDict files under `dict_data/Grammar/` until Phase 5 replaces them.
# Names, owners and mtimes are normalized: the same data gives the same archive.
set -euo pipefail
[[ $# -eq 0 ]] || OUT=$(realpath -m -- "$1")
cd "$(dirname "$0")/.."
OUT="${OUT:-db/dict_data_v2.tar.gz}"

bash scripts/fetch-cologne.sh
bash scripts/fetch-ashtadhyayi.sh
bash scripts/fetch-indic-dict.sh

mkdir -p "$(dirname "$OUT")"
echo "archiving dict_data/v2 → $OUT"
tar -czf "$OUT.tmp" --exclude='*.tmp' --sort=name --owner=0 --group=0 --numeric-owner \
  --mode='u=rwX,go=rX' --mtime='2000-01-01 00:00:00 UTC' -C dict_data v2
mv "$OUT.tmp" "$OUT"
echo "size:   $(du -h "$OUT" | cut -f1) ($(stat -c %s "$OUT") bytes)"
echo "sha256: $(sha256sum "$OUT" | cut -d' ' -f1)"
