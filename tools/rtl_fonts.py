#!/usr/bin/env python3
"""Makes the fonts for right-to-left text in assets/fonts from the files their makers publish.

    python3 tools/rtl_fonts.py <folder with the originals> assets/fonts

Needs fontTools. The originals, with the commit they came from, are listed in SOURCES. Nothing is
drawn anew: fonts with axes are fixed at the weights that Write uses, the stand-ins for Microsoft's
fonts keep only what right-to-left text needs and have their widest letters drawn narrower, and
the Madina font gets the curves that every system can draw, a space for text whose lines are not
filled, and two signs under the numbers that other texts of the Qur'an have for them.
"""

import copy
import hashlib
import sys
from pathlib import Path

from fontTools import subset
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont, newTable
from fontTools.varLib import instancer

GOOGLE = "github.com/google/fonts d50d12f162ef, ofl/"
CF = "github.com/compatifont/compatifont 770afe0ccbc4, fonts/"

# Where each original is from.
SOURCES = {
    "Amiri-Regular.ttf": GOOGLE + "amiri",
    "Amiri-Bold.ttf": GOOGLE + "amiri",
    "AmiriQuran-Regular.ttf": GOOGLE + "amiriquran",
    "ScheherazadeNew-Regular.ttf": GOOGLE + "scheherazadenew",
    "ScheherazadeNew-Bold.ttf": GOOGLE + "scheherazadenew",
    "DavidLibre-Regular.ttf": GOOGLE + "davidlibre",
    "DavidLibre-Bold.ttf": GOOGLE + "davidlibre",
    "NotoNaskhArabic_wght.ttf": GOOGLE + "notonaskharabic",
    "NotoSansArabic_wdth-wght.ttf": GOOGLE + "notosansarabic",
    "NotoNastaliqUrdu_wght.ttf": GOOGLE + "notonastaliqurdu",
    "FrankRuhlLibre_wght.ttf": GOOGLE + "frankruhllibre",
    "NotoSansThaana_wght.ttf": GOOGLE + "notosansthaana",
    "NotoSansSyriac_wght.ttf": GOOGLE + "notosanssyriac",
    "ArimoCF-Regular.ttf": CF + "arimo-cf",
    "ArimoCF-Bold.ttf": CF + "arimo-cf",
    "TinosCF-Regular.ttf": CF + "tinos-cf",
    "TinosCF-Bold.ttf": CF + "tinos-cf",
    "CelebornCF-Regular.ttf": CF + "celeborn-cf",
    "CelebornCF-Bold.ttf": CF + "celeborn-cf",
    "CurunirCF-Regular.ttf": CF + "curunir-cf",
    "CurunirCF-Bold.ttf": CF + "curunir-cf",
    "madina.otf": "github.com/DigitalKhatt/madinafont c1ce73d2df3e",
}

# These come as they are.
WHOLE = [n for n in SOURCES if n.startswith(("Amiri", "Scheherazade", "DavidLibre"))]

# The letters of right-to-left scripts, and what stands between them or beside them: the characters of ASCII,
# marks and signs.
RIGHT_TO_LEFT = [
    *range(0x20, 0x7F),
    *(0xA0, 0xA7, 0xAB, 0xAD, 0xB0, 0xB1, 0xB7, 0xBB, 0xD7, 0xF7),
    *range(0x300, 0x370),
    *range(0x590, 0x780),
    *range(0x860, 0x900),
    *range(0x2000, 0x2070),
    *(0x20AA, 0x2212, 0x25CC),
    *range(0xFB1D, 0xFE00),
    *range(0xFE70, 0xFF00),
]


def rename(font, family, style):
    names = font["name"]
    names.names = [n for n in names.names if n.nameID not in (1, 2, 3, 4, 6, 16, 17, 21, 22, 25)]
    full = family if style == "Regular" else f"{family} {style}"
    known = {1: family, 2: style, 3: full + ", for Write", 4: full, 6: family.replace(" ", "") + "-" + style}
    for number, text in known.items():
        names.setName(text, number, 3, 1, 0x409)


def cut(font, letters):
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.glyph_names = False
    options.notdef_outline = True
    options.hinting = False
    options.drop_tables += ["hdmx", "VDMX", "LTSH", "DSIG", "STAT", "kern"]
    s = subset.Subsetter(options)
    s.populate(unicodes=letters if letters is not None else font.getBestCmap())
    s.subset(font)


def at_weight(path, family, weight, style):
    font = TTFont(path)
    place = {"wght": weight}
    if any(a.axisTag == "wdth" for a in font["fvar"].axes):
        place["wdth"] = 100
    font = instancer.instantiateVariableFont(font, place)
    cut(font, None)
    rename(font, family, style)
    font["OS/2"].usWeightClass = weight
    bold = style == "Bold"
    font["OS/2"].fsSelection = font["OS/2"].fsSelection & ~0x61 | (0x20 if bold else 0x40)
    font["head"].macStyle = int(bold)
    return font


def tables_of(font, tag, kind):
    """The parts of a table for letters of one kind, also those that are kept elsewhere."""
    extension = {"GSUB": 7, "GPOS": 9}[tag]
    for lookup in font[tag].table.LookupList.Lookup:
        for part in lookup.SubTable:
            if lookup.LookupType == extension:
                part = part.ExtSubTable
            if part.LookupType == kind:
                yield part


def fit(font):
    """Makes Arabic letters as wide as the space that they take.

    The stand-ins for Arial, Times New Roman, Calibri and Courier New have the letters of another font in the places of
    those. Many are wider there than their place, so that a dal runs into the letter that it is joined to and the word
    Allah into the words next to it. Those are drawn narrower, and the marks on them move along. The space they take stays.
    """
    glyf, spaces, drawn = font["glyf"], font["hmtx"].metrics, font.getGlyphSet()
    whole = {}
    for name in font.getGlyphOrder():
        if glyf[name].isComposite():
            pen = DecomposingRecordingPen(drawn)
            drawn[name].draw(pen)
            whole[name] = TTGlyphPen(None)
            pen.replay(whole[name])
    for name, glyph in whole.items():
        glyf[name] = glyph.glyph()
    shown = font.getBestCmap()
    arabic = set(cursive(font))
    lam, second, heh = (shown.get(c) for c in (0xFEDF, 0xFEE0, 0xFEEA))
    allah = {shown.get(0xFDF2)}
    for part in tables_of(font, "GSUB", 4):
        for first, all in part.ligatures.items():
            allah |= {one.LigGlyph for one in all if ([first] + one.Component)[-3:] == [lam, second, heh]}
    moved = {}
    for name in arabic | allah - {None}:
        glyph, wide = glyf[name], spaces[name][0]
        if glyph.numberOfContours <= 0 or wide == 0:
            continue
        glyph.recalcBounds(glyf)
        # Letters reach a little into the next one, where they are joined.
        left = -143 if glyph.xMin < -160 else glyph.xMin
        right = wide + 116 if glyph.xMax > wide + 160 else glyph.xMax
        if name in allah:
            left, right = max(glyph.xMin, 30), min(glyph.xMax, wide - 30)
        if (left, right) == (glyph.xMin, glyph.xMax):
            continue
        by = (right - left) / (glyph.xMax - glyph.xMin)
        place = moved[name] = lambda x, by=by, move=left - glyph.xMin * by: round(x * by + move)
        for i, (x, y) in enumerate(glyph.coordinates):
            glyph.coordinates[i] = (place(x), y)
        glyph.recalcBounds(glyf)
        spaces[name] = (wide, glyph.xMin)
    for part in tables_of(font, "GPOS", 5):
        for name, all in zip(part.LigatureCoverage.glyphs, part.LigatureArray.LigatureAttach):
            for component in all.ComponentRecord if name in moved else []:
                move_anchors(component.LigatureAnchor, moved[name])
    for part in tables_of(font, "GPOS", 4):
        for name, record in zip(part.BaseCoverage.glyphs, part.BaseArray.BaseRecord):
            if name in moved:
                move_anchors(record.BaseAnchor, moved[name])


def move_anchors(anchors, place):
    # Letters may share an anchor, so each gets one of its own.
    for i, anchor in enumerate(anchors):
        if anchor is not None:
            anchors[i] = copy.copy(anchor)
            anchors[i].XCoordinate = place(anchor.XCoordinate)


def cursive(font):
    """The letters of Arabic, with all the shapes they can take."""
    shown = font.getBestCmap()
    found = {n for c, n in shown.items() if 0x620 <= c <= 0x6FF or 0x750 <= c <= 0x8B4 or 0xFB50 <= c <= 0xFEFC}
    size = 0
    while size != len(found):
        size = len(found)
        for part in tables_of(font, "GSUB", 1):
            found |= {new for old, new in part.mapping.items() if old in found}
        for part in tables_of(font, "GSUB", 4):
            found |= {one.LigGlyph for first, all in part.ligatures.items() if first in found for one in all}
    return found


def with_simple_curves(font):
    """Glyphs with quadratic curves in place of a table that few programs can draw."""
    order, glyphs = font.getGlyphOrder(), {}
    drawn = font.getGlyphSet()
    for name in order:
        pen = TTGlyphPen(None)
        drawn[name].draw(Cu2QuPen(pen, max_err=0.8, reverse_direction=True))
        glyphs[name] = pen.glyph()
    glyf = font["glyf"] = newTable("glyf")
    glyf.glyphOrder, glyf.glyphs = order, glyphs
    font["loca"] = newTable("loca")
    most = font["maxp"]
    most.tableVersion = 0x00010000
    most.maxZones = 1
    unused = ("TwilightPoints", "Storage", "FunctionDefs", "InstructionDefs", "StackElements", "ComponentElements")
    for name in [f"max{n}" for n in unused] + ["maxSizeOfInstructions"]:
        setattr(most, name, 0)
    for table in ("CFF2", "HVAR", "STAT", "DSIG"):
        if table in font:
            del font[table]
    metrics = font["hmtx"].metrics
    for name in order:
        g = glyphs[name]
        g.recalcBounds(glyf)
        metrics[name] = (metrics[name][0], getattr(g, "xMin", 0))
    font.sfntVersion = "\x00\x01\x00\x00"
    return font


def for_any_text(font):
    """Makes the Madina font fit for text that is not set line by line as in a printed mushaf."""
    # Its own space is as narrow as it can get in a full line. This is that of the font of the King Fahd Complex, whose
    # letters are as wide.
    font["hmtx"].metrics["space"] = (220, 0)
    # The mushaf of Madinah has a filled dot for both, under a letter that leans and over one that is said with the lips
    # only. The Tanzil text has the signs with an empty one, once each.
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap[0x6EA] = table.cmap[0x65C]
            table.cmap[0x6EB] = table.cmap[0x6EC]
            table.cmap[0xA0] = table.cmap[0x20]


def main():
    old, new = Path(sys.argv[1]), Path(sys.argv[2])
    made = []

    def keep(font, name):
        font.save(new / name)
        made.append(name)

    for name in WHOLE:
        (new / name).write_bytes((old / name).read_bytes())
        made.append(name)
    for file, family in [
        ("NotoNaskhArabic_wght", "Noto Naskh Arabic"),
        ("NotoSansArabic_wdth-wght", "Noto Sans Arabic"),
        ("NotoNastaliqUrdu_wght", "Noto Nastaliq Urdu"),
        ("FrankRuhlLibre_wght", "Frank Ruhl Libre"),
        ("NotoSansThaana_wght", "Noto Sans Thaana"),
        ("NotoSansSyriac_wght", "Noto Sans Syriac"),
    ]:
        for weight, style in [(400, "Regular"), (700, "Bold")]:
            keep(at_weight(old / f"{file}.ttf", family, weight, style), f"{family.replace(' ', '')}-{style}.ttf")
    for family in ["Arimo", "Tinos", "Celeborn", "Curunir"]:
        for style in ["Regular", "Bold"]:
            font = TTFont(old / f"{family}CF-{style}.ttf")
            cut(font, RIGHT_TO_LEFT)
            fit(font)
            rename(font, f"{family} Rtl CF", style)
            keep(font, f"{family}RtlCF-{style}.ttf")
    font = instancer.instantiateVariableFont(TTFont(old / "madina.otf"), {"SCLX": 100})
    font = with_simple_curves(font)
    for_any_text(font)
    cut(font, None)
    keep(font, "DigitalKhattNewMadina-Regular.ttf")
    for name in made:
        data = (new / name).read_bytes()
        print(f"{len(data):>9}  {hashlib.sha256(data).hexdigest()[:16]}  {name}")
    print(f"{sum((new / n).stat().st_size for n in made):>9}  in all")


main()
