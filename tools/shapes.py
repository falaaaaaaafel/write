#!/usr/bin/env python3
"""Writes assets/shapes/presets.txt from the definitions of preset shapes that come with Apache POI.

usage: shapes.py <poi.jar>

One word at the start of a line says what it is: `=` a shape, `v` a value that a document can change,
`g` a guide, `r` the area for text, `p` a path (width, height, shade, whether it has a line) and then its
steps: `m` move, `l` line, `q` and `c` curves, `a` arc, `z` close.
"""
import sys
import xml.etree.ElementTree as ET
import zipfile

NAME = "org/apache/poi/sl/draw/geom/presetShapeDefinitions.xml"
STEPS = {"moveTo": "m", "lnTo": "l", "quadBezTo": "q", "cubicBezTo": "c", "arcTo": "a", "close": "z"}


def local(e):
    return e.tag.rsplit("}", 1)[-1]


def main():
    root = ET.fromstring(zipfile.ZipFile(sys.argv[1]).read(NAME))
    print("# Preset shapes, from Apache POI 5.3.0, licensed under Apache-2.0. Written by tools/shapes.py.")
    for shape in sorted(root, key=local):
        print("=", local(shape))
        for part in shape:
            kind = local(part)
            if kind in ("avLst", "gdLst"):
                for g in part:
                    print("v" if kind == "avLst" else "g", g.get("name"), g.get("fmla"))
            elif kind == "rect":
                print("r", *(part.get(k) for k in "ltrb"))
            elif kind == "pathLst":
                for p in part:
                    line = p.get("stroke", "true") not in ("false", "0")
                    print("p", p.get("w", "0"), p.get("h", "0"), p.get("fill", "norm"), "line" if line else "bare")
                    for s in p:
                        points = [v for pt in s for v in (pt.get("x"), pt.get("y"))]
                        if local(s) == "arcTo":
                            points = [s.get(k) for k in ("wR", "hR", "stAng", "swAng")]
                        print(STEPS[local(s)], *points)


main()
