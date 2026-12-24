#!/usr/bin/env bash
# Download the ashtadhyayi.com data files (sūtras, commentaries, Dhātupāṭha,
# declensions) into dict_data/v2/ashtadhyayi/, pinned to a fixed commit and
# sha256-verified so imports are reproducible. Idempotent: verified files are
# not re-downloaded.
set -euo pipefail
cd "$(dirname "$0")/.."

COMMIT=1ad4bfdf66bf73763e4be689d37382e46288bfe4 # ashtadhyayi-com/data
DIR=dict_data/v2/ashtadhyayi
declare -A SHA256=(
  [dhatu/data.txt]=e8c0e929294c4ab68455b461ee81234e7a0febac1b72e6873ea832354a28b641
  [shabda/data2.txt]=f36b5ce9055dbce1c6f08c006d40ece9a92fd4a1918350190649d7be7b3bf6b7
  [sutraani/data.txt]=6a22591f418cd924ba4bd621944de2359cc06721b5ada79ef08d70f17a07bcc6
  [sutraani/sutrartha_english.txt]=75bcf8101cc2986051ed5c6f35c378e37ba9d7d1a5a5f04956c01f630ff5b3b0
  [sutraani/vasu_english.txt]=586543dd3d609ed1d40ee494b6b2167913d274b8972f157d9e44cc99bf361013
  [sutraani/kashika.txt]=f0f7461681e5c0ce60b5b8310bfe9e8faedb8e04a8890eb37ea18bdb0e72e3d0
  [sutraani/nyaas.txt]=d4a3c8cc4594abbca45f808a90ba860a4de4d3fcb65d78bb4427e7ad52b63d82
  [sutraani/laghukaumudi.txt]=ac02643c3e389022710ef9cb0c21fc8f94876f67d28956c214078297ff088862
  [sutraani/balamanorama.txt]=1d47b8404bfb7bfb566d0f6f4b476a0a24b139f796248a75eda1e4fa4c519999
  [sutraani/tattvabodhini.txt]=f330f9d5b225a784c8c949970aa20ba7ca981594bee42aa6b654bd995778ae6e
  [sutraani/bhashya.txt]=6ce286c683dadaf8d88891699add7c0f3139095c782adb799c6d198e7e49f954
  [sutraani/vartika.txt]=8a518ad629fb8bfeec3f702385a9c611b3cda79f49a77c64d73d95d97c4f3926
  [sutraani/sutra_prayogas.txt]=6e27e413f1523a82a986bdd409f199f0f0d7e31afcc8ef9e134afbc40e83bf09
)
for d in "${!SHA256[@]}"; do
  f="$DIR/$d"
  if [[ -f "$f" ]] && echo "${SHA256[$d]}  $f" | sha256sum -c --quiet - 2>/dev/null; then
    continue
  fi
  echo "downloading $d"
  mkdir -p "$(dirname "$f")"
  curl -sfL -o "$f.tmp" "https://raw.githubusercontent.com/ashtadhyayi-com/data/$COMMIT/$d"
  echo "${SHA256[$d]}  $f.tmp" | sha256sum -c --quiet -
  mv "$f.tmp" "$f"
done
echo "ashtadhyayi.com sources OK ($DIR)"
