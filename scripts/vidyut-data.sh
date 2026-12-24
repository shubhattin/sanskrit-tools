#!/usr/bin/env bash
# Rebuilds the vidyut kosha in src/vidyut/data/kosha (zstd copies that `include_bytes!` embeds, see
# src/vidyut/kosha.rs) with the vidyut rev pinned in Cargo.toml. Run it after bumping the rev to one
# that changes derived forms (vidyut-prakriya) or the kosha's format or contents.
#
#   bash scripts/vidyut-data.sh            the kosha
#   bash scripts/vidyut-data.sh --cheda    also cheda's model, from Ambuda's py-0.4.0 release (only
#                                          word statistics over the kosha's lemmas: independent of
#                                          the kosha build, so it normally stays as it is)
#
# Inputs, all pinned: the fork at Cargo.toml's rev, the stems and prefixed roots of sanskrit/data, and
# the root meanings (artha_hi, artha_en) of dict_data/v2 (scripts/fetch-ashtadhyayi.sh).
# Needs git, cargo, python3, zstd (--cheda: curl, unzip), ~5 GB of free memory, and 10-20 minutes.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD

VIDYUT_URL=https://github.com/shubhattin/vidyut.git
VIDYUT_REV=$(sed -n 's/^vidyut-kosha = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)
LEX_URL=https://github.com/sanskrit/data.git
LEX_REV=e9a6e464dcac2e1f65e8ec97ce312e480741d2b7
MODEL_URL=https://github.com/ambuda-org/vidyut/releases/download/py-0.4.0/data-0.4.0.zip

work=$root/target/vidyut-data
out=$root/src/vidyut/data
mkdir -p "$work" "$out/kosha" "$out/cheda"

# checkout <url> <rev> <dir>
checkout() {
  [ -d "$3/.git" ] || git clone -q "$1" "$3"
  git -C "$3" cat-file -e "$2^{commit}" 2>/dev/null || git -C "$3" fetch -q origin
  git -C "$3" checkout -q --force "$2"
}

if [ "${1:-}" = --cheda ]; then
  curl -fL --progress-bar -o "$work/data.zip" "$MODEL_URL"
  unzip -q -o "$work/data.zip" 'cheda/*' -d "$work/release"
  zstd -19 -q -f "$work/release/cheda/model.msgpack" -o "$out/cheda/model.msgpack.zst"
fi

bash scripts/fetch-ashtadhyayi.sh
echo "vidyut $VIDYUT_REV"
checkout "$VIDYUT_URL" "$VIDYUT_REV" "$work/vidyut"
checkout "$LEX_URL" "$LEX_REV" "$work/lex"

(cd "$work/lex" && python3 bin/make_data.py --make_prefixed_verbals)
python3 "$work/vidyut/vidyut-data/scripts/fetch_dhatu_metadata.py" \
  dict_data/v2/ashtadhyayi/dhatu/data.txt >"$work/lex/all-data/dhatu-metadata.csv"

cd "$work/vidyut"
export RUST_LOG=info
cargo run --release -p vidyut-data --bin create_kosha -- \
  --input-dir "$work/lex/all-data" \
  --dhatupatha vidyut-prakriya/data/dhatupatha.tsv \
  --output-dir "$work/kosha"
cargo run --release -p vidyut-data --bin test_kosha -- --data-dir "$work/kosha"

for f in padas.fst registry.msgpack; do
  zstd -19 -q -f "$work/kosha/$f" -o "$out/kosha/$f.zst"
done
ls -la "$out/kosha" "$out/cheda"
echo "Now run: cargo test --lib vidyut::"
