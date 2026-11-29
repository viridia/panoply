#!/usr/bin/env python3
"""Print a MessagePack asset as JSON: terrain contours and maps, precincts, anything rmp_serde wrote.

    scripts/msgpack_dump.py assets/terrain/terrain.contours
    scripts/msgpack_dump.py assets/terrain/terrain.contours --select 3.height --bytes
    scripts/msgpack_dump.py assets/terrain/maps/playground.terrain --select shapes --length

A byte string prints as its length and first bytes, or with `--bytes` as every byte, signed if
`--signed`. `--select` takes a dotted path of map keys and array indices. `--length` prints only
the length of the selected array, map or byte string.
"""

import argparse
import json
import sys
from pathlib import Path

from asset_xref import unpack

PREVIEW = 16


def plain(value, full, signed):
    """`value` with byte strings made printable and map keys made strings."""
    if isinstance(value, bytes):
        values = [b - 256 if signed and b > 127 else b for b in value]
        if full:
            return values
        return {"bytes": len(value), "head": values[:PREVIEW]}
    if isinstance(value, dict):
        return {str(k): plain(v, full, signed) for k, v in value.items()}
    if isinstance(value, list):
        return [plain(v, full, signed) for v in value]
    return value


def render(value, depth=0):
    """`value` as indented JSON, with a list of scalars kept on one line."""
    pad = " " * (depth + 1)
    if isinstance(value, dict) and value:
        items = [f"{pad}{json.dumps(k)}: {render(v, depth + 1)}" for k, v in value.items()]
        return "{\n" + ",\n".join(items) + "\n" + " " * depth + "}"
    if isinstance(value, list) and any(isinstance(v, (dict, list)) for v in value):
        items = [f"{pad}{render(v, depth + 1)}" for v in value]
        return "[\n" + ",\n".join(items) + "\n" + " " * depth + "]"
    return json.dumps(value)


def select(value, path):
    for step in path.split("."):
        if isinstance(value, list):
            value = value[int(step)]
        elif isinstance(value, dict):
            key = next((k for k in value if str(k) == step), None)
            if key is None:
                sys.exit(f"no key {step!r}; keys: {', '.join(str(k) for k in value)}")
            value = value[key]
        else:
            sys.exit(f"cannot select {step!r} in a {type(value).__name__}")
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("file", type=Path)
    parser.add_argument("--select", help="a dotted path of keys and indices")
    parser.add_argument("--bytes", action="store_true", help="print byte strings whole")
    parser.add_argument("--signed", action="store_true", help="bytes as signed (i8)")
    parser.add_argument("--length", action="store_true", help="only the selection's length")
    args = parser.parse_args()

    value, _ = unpack(args.file.read_bytes())
    if args.select:
        value = select(value, args.select)
    if args.length:
        print(len(value))
        return
    print(render(plain(value, args.bytes, args.signed)))


if __name__ == "__main__":
    main()
