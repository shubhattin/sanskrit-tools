#!/usr/bin/env bash
# Download the indic-dict sources (Babylon + gaṇapāṭha CSV) into
# dict_data/v2/indic-dict/, pinned to fixed commits and sha256-verified so
# imports are reproducible, and stage the IndoWordNet table in
# dict_data/v2/iwn/. Idempotent: verified files are not re-downloaded.
set -euo pipefail
cd "$(dirname "$0")/.."

DIR=dict_data/v2/indic-dict
declare -A COMMIT=(
  [stardict-sanskrit]=e596a6c86d7598679001cf093ad75b6b9d0a46d9
  [stardict-sanskrit-vyAkaraNa]=b3950d64bc6f9f2669455d247aa6a8e8aa761ee1
  [stardict-sanskrit-kAvya]=8ae153b3cbaa63baf880466ec357c8e927ebcfd6
)
# sha256  repo (github.com/indic-dict/…)  path in the repo; saved under its basename
SOURCES=(
  "657e1302d82369f9b4772af141f1376120ec7544f0fe7d089431427d3a932b7b stardict-sanskrit sa-head/other-indic-entries/apte-hi/apte-hi.babylon"
  "bf8fd43f7700373cc0348e0a6fe7544c43f70272954a477edce6379b22267dca stardict-sanskrit sa-head/other-indic-entries/shabdArtha_kaustubha/shabdArtha_kaustubha.babylon"
  "c4a9265e41a299a5caa1a46f3317506a7794a79d541672a8c878e543932c8458 stardict-sanskrit sa-head/other-indic-entries/samskritam-tamizham_dictionary/samskritam-tamizham_dictionary.babylon"
  "31c8845267d6163a5ab6e7ff7f7dd6d1c450d7ec0b63c389491fcec506c83ebf stardict-sanskrit en-head/computer-shrIkAnta/computer-shrIkAnta.babylon"
  "b6cdf2fc34180d547961246ae7c0c807d83ed6c50e809b40fc24ad53513f3acd stardict-sanskrit sa-head/sa-entries/amara-onto/amara-onto.babylon"
  "bfa974e2f88895790d7b1ae5dd191093cbe01fa7b50386298db24582993b0b33 stardict-sanskrit sa-head/sa-entries/jhaLkI-bhIma-nyAya-koshaH/jhaLkI-bhIma-nyAya-koshaH.babylon"
  "197b9c6c050cc2f60c8139ee89a3664aabfd11676e492b3d4ff58025ce434406 stardict-sanskrit sa-head/sa-entries/upasargArthachandrikA/upasargArthachandrikA.babylon"
  "511879efe58b40573ee30cda11037d69c9e134288c05b6c58915b6a2cd64625f stardict-sanskrit-vyAkaraNa aShTAdhyAyI/gaNapAThaH/mUlam/gaNapATha.csv"
  "337dd06a0e40e7dfde50964967f58306083d9ae7e594312329af78e1b3f377c2 stardict-sanskrit-vyAkaraNa dhAtu/AkhyAtachandrikA/AkhyAtachandrikA.babylon"
  "745d40f3cbe2a0aabcbc42512e49980bfa3ccfe15cd704fb24a262d19ff70ee5 stardict-sanskrit-vyAkaraNa dhAtu/mAdhavIya-dhAtu-vRtti/mAdhavIya-dhAtu-vRtti.babylon"
  "3a9ab94147495c7bfc74fb2678f9f23c171d411edfea9a892dd3f7f2abedd6ab stardict-sanskrit-vyAkaraNa dhAtu/kShIratarangiNI/kShIratarangiNI.babylon"
  "7748fd974add3daad17186a07614213055ed17fbfff72bbe797b429a750afe5f stardict-sanskrit-vyAkaraNa dhAtu/dhAtupradIpa/dhAtupradIpa.babylon"
  "49f7027e29e0aa08cbdfd670d16d07c554a50f2f1ec16878a84875f3f8d71fb0 stardict-sanskrit-kAvya rAnADe-vedic-rituals/rAnADe-vedic-rituals.babylon"
  "c18aca4d13004882b8cbea137e50d42874ed960e5491677317f79670a253dde7 stardict-sanskrit-kAvya rv-padapATha-dev/rv-padapATha-dev.babylon"
  "3b78a39a3e630e51779afe4cc2fd9fe82b7d8820b87462062284e75ed954c8c0 stardict-sanskrit-kAvya rv-padasvara-dev/rv-padasvara-dev.babylon"
  "1f2df95f0d9b708a2f60137eb380f0b92f796137c67d5009f23a1e3bf2e027e0 stardict-sanskrit-kAvya bloomfield-vedic-sa/bloomfield-vedic-sa.babylon"
)
mkdir -p "$DIR"
for s in "${SOURCES[@]}"; do
  read -r sha repo path <<<"$s"
  f="$DIR/${path##*/}"
  if [[ -f "$f" ]] && echo "$sha  $f" | sha256sum -c --quiet - 2>/dev/null; then
    continue
  fi
  echo "downloading ${path##*/}"
  curl -sSfL --retry 3 -o "$f.tmp" "https://raw.githubusercontent.com/indic-dict/$repo/${COMMIT[$repo]}/$path"
  echo "$sha  $f.tmp" | sha256sum -c --quiet -
  mv "$f.tmp" "$f"
done
echo "indic-dict sources OK ($DIR)"

# IndoWordNet (English–Hindi–Sanskrit) has no pinned download: it is staged from
# the legacy dict_data/iwn-en/ copy, or comes with a scripts/backup-data.sh archive.
IWN=dict_data/v2/iwn/ehs.tsv
IWN_LEGACY=dict_data/iwn-en/ehs.tsv
IWN_SHA256=f5f4a06f3555ef4d558333af3927feb1605c757c81d158105f22e8b27ae27ad3
if [[ ! -f "$IWN" && -f "$IWN_LEGACY" ]]; then
  echo "copying $IWN_LEGACY"
  mkdir -p "$(dirname "$IWN")"
  cp "$IWN_LEGACY" "$IWN.tmp"
  mv "$IWN.tmp" "$IWN"
fi
if [[ ! -f "$IWN" ]]; then
  echo "IndoWordNet source missing: $IWN (no $IWN_LEGACY to copy either; restore it from a data:backup archive)" >&2
  exit 1
fi
if ! echo "$IWN_SHA256  $IWN" | sha256sum -c --status -; then
  echo "IndoWordNet source has the wrong sha256: $IWN (expected $IWN_SHA256)" >&2
  exit 1
fi
echo "IndoWordNet source OK ($IWN)"
