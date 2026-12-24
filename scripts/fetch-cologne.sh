#!/usr/bin/env bash
# Download the Cologne (CDSL) dictionaries (csl-orig text) into
# dict_data/v2/cologne/, pinned to a fixed csl-orig commit and sha256-verified
# so imports are reproducible. Idempotent: verified files are not re-downloaded.
set -euo pipefail
cd "$(dirname "$0")/.."

COMMIT=6fc1ae9665faeac7297a693c717f944a2e98217d # sanskrit-lexicon/csl-orig
DIR=dict_data/v2/cologne
# mw Monier-Williams · ap Apte (1957 revised) · vcp Vācaspatyam · skd Śabdakalpadruma
# shs Śabdasāgara · bhs Edgerton BHS · krm Kṛdantarūpamālā · pui Purāṇa Index
# md Macdonell · abch Abhidhānacintāmaṇi · armh Abhidhānaratnamālā
# English→Sanskrit: ae Apte · mwe Monier-Williams · bor Borooah
declare -A SHA256=(
  [mw]=e4641dc4384de459408368a9b34b2a13c90a19b0ecd4671f92c055b7578d0129
  [ap]=222dae081dfc3049881570be9dcec3191277b8e574c1a018a5ac9a87e3906b78
  [vcp]=18e50a21f57c625c0ba4ff7b40dbe89b8f0f24647c170235992ff00b25aeab6a
  [skd]=c7d7c8a89a81b14e264ccde5963241c5549bfe820e60777504c7de5f7c5d4cec
  [shs]=85a006c8e66c5b5523fa8e1b7567cb547e1eca0d46cd3d0e1cc276d6df8375f2
  [bhs]=1cf4a001a250b14b9b76477bab21748a60d7e9948276274704cd1d33756dd13f
  [krm]=ca1d4d1587084c60f08a3b44ba22e4331f18c916d938f2c2a59a5ea809f3de97
  [pui]=fa441540d251ab5bcaf26b8cce4b4e73c41f4ebd4dd61440830d8a7e7465869d
  [ae]=515b9876a53b0feef618290e33d37adc82ec38148ebba2263f33ae18b47acab7
  [mwe]=2a2a5b9dd1e1b1c3594d26d916d466708a81435c2e2c173cce9d165934bbbcbd
  [bor]=d905bbf34f6f6a25d7a40b55e4337c512198d8954cab4039a0c70d4c986b2198
  [md]=e099479d7264d07b6e461bb5beab693566802334460e70370465efc36a4f8ce1
  [abch]=8bcece892591e071cf2d69d8646d5fb0eafca87bb5d9b6acb62644c46771a0ce
  [armh]=13c20e3eabfe44c7ee45554907bc1c1503c02ca0f326e792fd957fc8b86c45ef
)
mkdir -p "$DIR"
for d in mw ap vcp skd shs bhs krm pui ae mwe bor md abch armh; do
  f="$DIR/$d.txt"
  if [[ -f "$f" ]] && echo "${SHA256[$d]}  $f" | sha256sum -c --quiet - 2>/dev/null; then
    continue
  fi
  echo "downloading $d"
  curl -sSfL --retry 3 -o "$f.tmp" "https://raw.githubusercontent.com/sanskrit-lexicon/csl-orig/$COMMIT/v02/$d/$d.txt"
  echo "${SHA256[$d]}  $f.tmp" | sha256sum -c --quiet -
  mv "$f.tmp" "$f"
done
echo "cologne sources OK ($DIR)"
