#!/usr/bin/env -S uv run --script
# /// script
# dependencies = ["fonttools"]
# ///
"""Build Firava Italic as a face of the Firava family, for the editor's value text.

    scripts/font_firava.py

Reads `artwork/fonts/Firava/FiravaItalic.ttf` and writes `assets/fonts/Firava/FiravaItalic.ttf`.
As released, the italic names itself family "Firava Italic" and sets no italic flag, so text asking
for Firava in italic would get the upright face, slanted. The output names family Firava and sets
the italic flags, which is all a font matcher reads. The upright `Firava.ttf` ships as released.
The output is the same bytes on every run, so git shows a change only when the input or this
script change.
"""

from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "artwork/fonts/Firava/FiravaItalic.ttf"
OUTPUT = ROOT / "assets/fonts/Firava/FiravaItalic.ttf"

FAMILY = "Firava"
NAMES = {
    1: FAMILY,
    2: "Italic",
    4: f"{FAMILY} Italic",
    6: f"{FAMILY}-Italic",
}

# OS/2 `fsSelection` and head `macStyle` bits.
FS_ITALIC = 1 << 0
FS_REGULAR = 1 << 6
MAC_ITALIC = 1 << 1


def main() -> None:
    # Keep the source's timestamps, so that the output does not change from run to run.
    font = TTFont(SOURCE, recalcTimestamp=False)

    name = font["name"]
    for record in name.names:
        if record.nameID in NAMES:
            record.string = NAMES[record.nameID]
    os2 = font["OS/2"]
    os2.fsSelection = (os2.fsSelection | FS_ITALIC) & ~FS_REGULAR
    font["head"].macStyle |= MAC_ITALIC

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    font.save(OUTPUT)
    print(f"wrote {OUTPUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
