#!/usr/bin/env python3
"""Makes assets/fonts/SanskritToolsSymbols.ttf: the signs of the dictionaries (and of the app) that
the Noto fonts lack, from DejaVu Sans. `√` alone is in 15,600 entries; without this it is an empty
box where no system font has it. Needs fontTools: python3 symbols-font.py [DejaVuSans.ttf]"""
import os, sys
from fontTools import subset
from fontTools.ttLib import TTFont

NAME = "Sanskrit Tools Symbols"
SIGNS = "√≍●⋎←→⟨⟩˘" + "".join(map(chr, range(0x2160, 0x216C)))
# drawn with the shape of another sign
SAME = {"〈": "⟨", "〉": "⟩", "⏑": "˘"}

src = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/TTF/DejaVuSans.ttf"
font = TTFont(src)
o = subset.Options(hinting=False, layout_features=[], name_IDs=[0, 1, 2, 4, 6, 13], notdef_outline=True)
s = subset.Subsetter(o)
# GPUI takes a font as a family of its own only when it has an `m`
s.populate(text=SIGNS + "m ")
s.subset(font)
for table in font["cmap"].tables:
    if table.isUnicode():
        for to, of in SAME.items():
            table.cmap[ord(to)] = table.cmap[ord(of)]
for r in font["name"].names:
    if r.nameID in (1, 4):
        r.string = NAME
    elif r.nameID == 6:
        r.string = NAME.replace(" ", "")
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/fonts/SanskritToolsSymbols.ttf")
font.save(out)
print(os.path.getsize(out), "bytes")
