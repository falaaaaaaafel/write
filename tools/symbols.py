#!/usr/bin/env python3
"""Writes assets/symbols/symbols.txt from the npm package dingbat-to-unicode.

usage: symbols.py <package/dist/dingbats.js>

A line that starts with `=` names a font. Below it are its characters: the code in the font and the character in
Unicode, both hexadecimal. These are the characters that Noto Symbols CF holds, too.
"""
import json
import re
import sys

NAMES = {"SYMBOL": "Symbol", "WEBDINGS": "Webdings", "WINGDINGS": "Wingdings"}
# Symbol has nothing at F0, and Noto Symbols CF has the mathematical angle brackets.
CHANGED = {("Symbol", 0xE1): 0x27E8, ("Symbol", 0xF1): 0x27E9, ("Symbol", 0xF0): None}


def main():
    source = open(sys.argv[1], encoding="utf-8").read()
    body = re.search(r"var dingbats = (\{.*?\n\});", source, re.S)[1]
    fonts = json.loads(re.sub(r",(\s*\})", r"\1", re.sub(r"(\d+):", r'"\1":', body)))
    print("# Symbols by font, from dingbat-to-unicode 1.0.2, licensed under BSD-2-Clause. Written by tools/symbols.py.")
    for font, codes in fonts.items():
        name = NAMES.get(font, font.title())
        print("=", name)
        for code, char in codes.items():
            char = CHANGED.get((name, int(code)), char)
            if char and int(code) <= 0xFF:
                print(f"{int(code):02X} {char:X}")


if __name__ == "__main__":
    main()
