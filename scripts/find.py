#!/usr/bin/env python3
"""Find the ledger entries and doc passages closest in meaning to a description.

    scripts/find.py "an aspect that pulls in another one"
    scripts/find.py -n 20 "..."        more results (default 10)
    scripts/find.py --model M "..."    another Ollama embedding model (default DEFAULT_MODEL)

The description's words need not appear in what it finds: a local Ollama model embeds each unit of
the docs and the description, and units are ranked by cosine similarity. A unit is a ledger entry
(xref.py's `LEDGERS`, an open chunk in the roadmap, a landed one in the changelog), or a passage of
any other Markdown in docs/ or AGENTS.md: a top-level list item, or consecutive paragraphs under one
heading up to about MAX_CHARS, embedded with its file and heading path.

Embeddings are cached under ~/.cache/panoply-find/ (or $XDG_CACHE_HOME), one file per model, keyed
by a hash of the text embedded, so a unit is embedded again only when its text changes. A machine's
first run embeds everything. Needs Ollama running and the model pulled (`ollama pull <model>`).
Reads only; writes only the cache.

    --host URL    Ollama's address (default http://localhost:11434)
"""

import argparse
import array
import base64
import hashlib
import json
import math
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

from xref import CHANGELOG, CHUNK, DOCS, LEDGERS, ROADMAP, ROOT, entry_def, prose

# Chosen on 2026-12-12 by the search that prompted this script ("making the engine asset-driven
# instead of hard-coding things in Rust, to reuse it for adjacent games that make other aesthetic or
# behavioural choices"), whose three targets it ranked 1, 2 and 4, with the widest margin between
# the first and the rest; nomic-embed-text ranked the third target 7th and embeddinggemma missed it.
DEFAULT_MODEL = "qwen3-embedding:0.6b"

# What each model family wants before a query and before a document, from its model card.
PREFIXES = {
    "nomic-embed-text": ("search_query: ", "search_document: "),
    "embeddinggemma": ("task: search result | query: ", "title: none | text: "),
    "mxbai-embed-large": ("Represent this sentence for searching relevant passages: ", ""),
    "qwen3-embedding": (
        "Instruct: Given a description of an idea in a game's design, find the passage of the "
        "game's documents that states it\nQuery: ",
        "",
    ),
}

# A doc passage grows paragraph by paragraph up to this many characters. A single longer
# paragraph is a passage alone.
MAX_CHARS = 1500
BATCH = 32
# Superseded by the ledgers, kept for reference; its hits would be stale.
SKIPPED = {DOCS / "TODO-old.md"}
HEADING = re.compile(r"^(#+)\s+(.*)")
# A top-level list item; nested ones stay with their parent.
ITEM = re.compile(r"^(?:[-*]|\d+\.)\s")
WIDTH = 100


class Unit:
    def __init__(self, path, line, label, text, context):
        self.path, self.line, self.label, self.text = path, line, label, text
        # What is embedded: the text, after what places it (file, heading path).
        self.embedded = f"{context}\n\n{text}"


def ledger_units(path, prefix):
    lines = path.read_text(encoding="utf-8").split("\n")
    pattern = entry_def(prefix)
    for n, line in prose(path):
        m = pattern.match(line)
        if not m:
            continue
        end = n
        while end < len(lines) and lines[end].startswith((" ", "\t")):
            end += 1
        text = "\n".join(lines[n - 1 : end])
        yield Unit(path, n, m.group(1), text, path.name)


def doc_units(path):
    headings = []
    passage, start = [], None

    def flush():
        if passage:
            trail = " > ".join([path.name] + headings)
            yield Unit(path, start, " > ".join(headings) or path.name, "\n".join(passage), trail)

    paragraph, para_start = [], None
    for n, line in list(prose(path)) + [(None, "")]:
        heading = HEADING.match(line)
        item = ITEM.match(line)
        if line.strip() and not heading and not (item and paragraph):
            if not paragraph:
                para_start = n
            paragraph.append(line)
            continue
        # A paragraph ended: add it to the passage, or start a new passage when it would overflow.
        # A list item is a passage alone, so that one bullet's idea is not diluted by its siblings.
        if paragraph:
            text = "\n".join(paragraph)
            listed = ITEM.match(paragraph[0])
            if passage and (listed or sum(len(p) for p in passage) + len(text) > MAX_CHARS):
                yield from flush()
                passage = []
            if not passage:
                start = para_start
            passage.append(text)
            if listed:
                yield from flush()
                passage = []
            paragraph = []
        if item:
            para_start, paragraph = n, [line]
            continue
        if heading:
            yield from flush()
            passage = []
            level = len(heading.group(1))
            headings = headings[: level - 1] + [heading.group(2).strip()]
    yield from flush()


def units():
    ledgers = {path: prefix for prefix, path, _ in LEDGERS}
    ledgers[ROADMAP] = ledgers[CHANGELOG] = CHUNK
    found = []
    for path, prefix in ledgers.items():
        found.extend(ledger_units(path, prefix))
    for path in sorted(DOCS.glob("*.md")) + [ROOT / "AGENTS.md"]:
        if path not in ledgers and path not in SKIPPED:
            found.extend(doc_units(path))
    return found


def embed(host, model, texts):
    body = {"model": model, "input": texts, "truncate": True}
    request = urllib.request.Request(
        f"{host}/api/embed",
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=600) as response:
        return [normalized(v) for v in json.load(response)["embeddings"]]


def normalized(vector):
    length = math.sqrt(sum(x * x for x in vector)) or 1.0
    return array.array("f", (x / length for x in vector))


def cache_path(model):
    base = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache")
    return base / "panoply-find" / (re.sub(r"[^A-Za-z0-9._-]+", "_", model) + ".json")


def load_cache(path):
    if not path.exists():
        return {}
    stored = json.loads(path.read_text(encoding="utf-8"))
    return {key: array.array("f", base64.b64decode(value)) for key, value in stored.items()}


def save_cache(path, cache):
    path.parent.mkdir(parents=True, exist_ok=True)
    stored = {key: base64.b64encode(vector.tobytes()).decode() for key, vector in cache.items()}
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(stored), encoding="utf-8")
    temporary.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("description", nargs="+")
    parser.add_argument("-n", type=int, default=10)
    parser.add_argument("--model", default=DEFAULT_MODEL)
    parser.add_argument("--host", default="http://localhost:11434")
    args = parser.parse_args()

    query_prefix, doc_prefix = PREFIXES.get(args.model.split(":")[0], ("", ""))
    found = units()
    keys = [hashlib.sha256((doc_prefix + u.embedded).encode()).hexdigest() for u in found]

    path = cache_path(args.model)
    cached = load_cache(path)
    missing = sorted({k: u for k, u in zip(keys, found) if k not in cached}.items())
    try:
        if missing:
            print(f"embedding {len(missing)} of {len(found)} units with {args.model}",
                  file=sys.stderr)
        for i in range(0, len(missing), BATCH):
            batch = missing[i : i + BATCH]
            vectors = embed(args.host, args.model, [doc_prefix + u.embedded for _, u in batch])
            cached.update((k, v) for (k, _), v in zip(batch, vectors))
        query = embed(args.host, args.model, [query_prefix + " ".join(args.description)])[0]
    except urllib.error.URLError as err:
        print(f"{args.host}: {err}; is Ollama running, with {args.model} pulled?", file=sys.stderr)
        return 1
    finally:
        # Keep what was embedded, and drop what no unit uses any more.
        live = set(keys)
        save_cache(path, {k: v for k, v in cached.items() if k in live})

    scored = sorted(
        ((sum(a * b for a, b in zip(query, cached[k])), u) for k, u in zip(keys, found)),
        key=lambda pair: -pair[0],
    )
    for score, unit in scored[: args.n]:
        where = f"{unit.path.relative_to(ROOT)}:{unit.line}"
        first = next(l for l in unit.text.split("\n") if l.strip()).strip()
        print(f"{score:.3f}  {where}  {unit.label}")
        print(f"       {first[: WIDTH - 7]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
