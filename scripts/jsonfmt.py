#!/usr/bin/env python3
"""Lays out exemplar and catalog JSON as the editor writes it, so that saving a file there changes
only what was edited: two-space indent, an array of numbers on one line, whole floats as integers,
a newline at the end (`panoply_editor/src/json.rs`, whose test holds the files to the same). Fields
left at their defaults stay as they are.

    jsonfmt.py                 rewrite every file in assets/exemplars and assets/catalog
    jsonfmt.py FILE...         rewrite these
    jsonfmt.py --check [FILE...]   name those that would change, and change none
"""

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FOLDERS = ["assets/exemplars", "assets/catalog"]
# The largest magnitude at which every integer is exact in a float.
EXACT_INTEGERS = 2**53


class Number(str):
    """A number as it is to be written. Its digits are the file's own, unless it is whole."""


def read_float(text):
    value = float(text)
    if value.is_integer() and abs(value) <= EXACT_INTEGERS:
        return Number(int(value))
    return Number(text)


def read_object(pairs):
    found = dict(pairs)
    if len(found) < len(pairs):
        keys = [key for key, _ in pairs]
        twice = sorted({key for key in keys if keys.count(key) > 1})
        raise ValueError(f"written twice in one object: {', '.join(twice)}")
    return found


def reject_constant(text):
    raise ValueError(f"{text} is not JSON")


def write(value, indent=""):
    if isinstance(value, Number):
        return str(value)
    if not isinstance(value, (dict, list)) or not value:
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, list) and all(isinstance(item, Number) for item in value):
        return f"[{', '.join(value)}]"
    inner = indent + "  "
    if isinstance(value, list):
        lines = [write(item, inner) for item in value]
        opened, closed = "[]"
    else:
        lines = [
            f"{json.dumps(key, ensure_ascii=False)}: {write(item, inner)}"
            for key, item in value.items()
        ]
        opened, closed = "{}"
    body = ",\n".join(inner + line for line in lines)
    return f"{opened}\n{body}\n{indent}{closed}"


def laid_out(text):
    value = json.loads(
        text,
        parse_float=read_float,
        parse_int=lambda digits: Number(int(digits)),
        parse_constant=reject_constant,
        object_pairs_hook=read_object,
    )
    return write(value) + "\n"


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--check", action="store_true")
    parser.add_argument("files", nargs="*", type=Path)
    args = parser.parse_args()
    files = args.files or sorted(
        path for folder in FOLDERS for path in (ROOT / folder).rglob("*.json")
    )
    failed = False
    for path in files:
        try:
            text = path.read_text(encoding="utf-8")
            # An empty file is no catalog.
            wanted = laid_out(text) if text else text
        except (OSError, ValueError) as error:
            print(f"{path}: {error}")
            failed = True
            continue
        if wanted == text:
            continue
        if args.check:
            print(f"{path}: not laid out as the editor writes it; run scripts/jsonfmt.py")
            failed = True
        else:
            path.write_text(wanted, encoding="utf-8")
            print(f"rewrote {path}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
