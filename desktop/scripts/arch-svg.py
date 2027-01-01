#!/usr/bin/env python3
"""assets/arch.svg: the varṇamālā as an arch, अ to ह (the website's `VarnamalaArch`). GPUI draws an
SVG in one colour and has no rotated text, so the letters are outlines. Needs fonttools."""
import math
from pathlib import Path
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parent.parent
font = TTFont(root / "assets/fonts/NotoSansDevanagari.ttf")
glyphs, cmap = font.getGlyphSet(), font.getBestCmap()
letters = ["अ", "आ", "इ", "ई", "उ", "ऊ", "ऋ", "ॠ", "ऌ", "ए", "ऐ", "ओ", "औ", "अं", "अः"]
letters += list("कखगघङचछजझञटठडढणतथदधनपफबभमयरलवशषसह")
scale = 17 / font["head"].unitsPerEm
out = []
for i, letter in enumerate(letters):
    a = math.radians(-90 + (i + 0.5) * 180 / len(letters))
    names = [cmap[ord(c)] for c in letter]
    x = -sum(glyphs[n].width for n in names) * scale / 2
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    for n in names:
        # glyph units (y up) → its place on the arch, turned with it
        c, s = math.cos(a), math.sin(a)
        t = (scale * c, scale * s, scale * s, -scale * c, x * c + 369 * s, x * s - 369 * c)
        glyphs[n].draw(TransformPen(pen, t))
        x += glyphs[n].width * scale
    # fades towards both feet, as the page's mask does
    out.append(f'<path opacity="{0.06 + 0.94 * math.cos(a):.2f}" d="{pen.getCommands()}"/>')
svg = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-400 -400 800 400" width="800" height="400">'
    '<defs><linearGradient id="f" gradientUnits="userSpaceOnUse" x1="0" y1="-400" x2="0" y2="0">'
    '<stop offset=".2" stop-color="#000"/><stop offset=".85" stop-color="#000" stop-opacity="0"/>'
    "</linearGradient></defs>"
    '<g fill="none" stroke="url(#f)" stroke-opacity=".5"><circle r="396"/><circle r="358"/></g>'
    + "".join(out)
    + "</svg>\n"
)
(root / "assets/arch.svg").write_text(svg, encoding="utf-8")
