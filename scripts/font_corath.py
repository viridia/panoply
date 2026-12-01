#!/usr/bin/env -S uv run --script
# /// script
# dependencies = ["fonttools"]
# ///
"""Build Corath, the game UI's font: Macondo Swash Caps with Macondo Regular's plainer E.

    scripts/font_corath.py

Reads both Macondo fonts from `artwork/fonts/Macondo/` and writes
`assets/fonts/Corath/Corath-Regular.ttf`. Macondo's licence reserves its name, so the result has a
name of its own throughout. The output is the same bytes on every run, so git shows a change only
when the inputs or this script change.
"""

from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "artwork/fonts/Macondo"
OUTPUT = ROOT / "assets/fonts/Corath/Corath-Regular.ttf"

# Every E in Swash Caps' character set. Two of Swash Caps' accented E's are built from its E and two
# are drawn whole, so all five are taken from Regular, where each is drawn whole.
E_GLYPHS = ["E", "Eacute", "Egrave", "Ecircumflex", "Edieresis"]

FAMILY = "Corath"
VERSION = "Version 1.000"
NAMES = {
    0: "Copyright (c) 1997 - 2011, John Vargas Beltran (www.johnvargasbeltran.com), "
    "with Reserved Font Name Macondo. Copyright (c) 2026, Talin, for the changes in Corath.",
    1: FAMILY,
    3: f"{FAMILY} Regular: {VERSION}",
    4: f"{FAMILY} Regular",
    5: VERSION,
    6: f"{FAMILY}-Regular",
    9: "John Vargas Beltran; Corath's E from Macondo Regular, by Talin",
}
# Macondo's trademark notice names Macondo, not Corath.
DROPPED_NAMES = [7]


def main() -> None:
    # Keep the sources' timestamps, so that the output does not change from run to run.
    font = TTFont(SOURCES / "MacondoSwashCaps-Regular.ttf", recalcTimestamp=False)
    regular = TTFont(SOURCES / "Macondo-Regular.ttf")

    if regular["head"].unitsPerEm != font["head"].unitsPerEm:
        raise SystemExit("the fonts' units per em differ; the glyphs would need scaling")
    for glyph in E_GLYPHS:
        font["glyf"][glyph] = regular["glyf"][glyph]
        font["hmtx"][glyph] = regular["hmtx"][glyph]

    name = font["name"]
    for record in name.names:
        if record.nameID in NAMES:
            record.string = NAMES[record.nameID]
    for name_id in DROPPED_NAMES:
        name.removeNames(nameID=name_id)
    font["head"].fontRevision = 1.0

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    font.save(OUTPUT)
    print(f"wrote {OUTPUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
