#!/usr/bin/env python3
"""Draw the roadmap's chunk dependencies as an HTML page, from each chunk's `*Needs:*` field.

    scripts/chunk_deps.py docs/deps.html                   write the page, at its tracked path
    scripts/chunk_deps.py docs/deps.html --note "TEXT"     with a line on what changed

The page is `chunk_deps.html` beside this script, its `{{...}}` filled in: a mermaid graph grouped
by roadmap section, the longest chains, the chunks that can start now and the standalone chunks. A
need on a lettered chunk as a whole is drawn from each of its open parts. It prints a summary,
including any need that names nothing open.
"""

import argparse
import datetime
import functools
import html
import re
from pathlib import Path

from xref import CHUNK, LEDGERS, ROADMAP

TEMPLATE = Path(__file__).resolve().parent / "chunk_deps.html"
ENTRY = re.compile(rf"- \*\*({CHUNK}\d+[a-z]?) ([^*]*?)\.?\*\*(.*)")
NEEDS = re.compile(r"\s*\*Needs:\*\s*([^.]*)\.")
NEXT = re.compile(rf"\*\*Next: ({CHUNK}\d+)\.\*\*")


def read_roadmap():
    """Return ({id: (title, section, needs)}, ids in roadmap order, next id)."""
    chunks, order, section, next_id = {}, [], None, "?"
    lines = ROADMAP.read_text().splitlines()
    for i, line in enumerate(lines):
        if line.startswith("## "):
            section = line[3:].strip()
            continue
        if m := NEXT.search(line):
            next_id = m.group(1)
        if not (m := ENTRY.match(line)):
            continue
        cid, title, rest = m.groups()
        # A long list of needs wraps onto the entry's next lines.
        for more in lines[i + 1:]:
            if not more.startswith("  ") or more.lstrip().startswith("- "):
                break
            rest += " " + more.strip()
        n = NEEDS.match(rest)
        if not n and rest.lstrip().startswith("*Needs:*"):
            raise SystemExit(f"{cid}: its *Needs:* has no closing period")
        needs = [x.strip() for x in n.group(1).split(",")] if n else []
        chunks[cid] = (title.strip().rstrip("."), section, needs)
        order.append(cid)
    return chunks, order, next_id


def gate_titles():
    """Return {id: short title} for the deferrals and issues a need may name."""
    titles = {}
    for prefix, path, _ in LEDGERS:
        if prefix not in ("X", "I"):
            continue
        for line in path.read_text().splitlines():
            if m := re.match(rf"- \*\*({prefix}\d+)\*\* (.*)", line):
                words = m.group(2).split(":")[0].split(".")[0]
                titles[m.group(1)] = words[:48] + ("…" if len(words) > 48 else "")
    return titles


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--note", default="")
    args = ap.parse_args()

    chunks, order, next_id = read_roadmap()
    gates = gate_titles()

    def expand(need):
        if need in chunks or need in gates:
            return [need]
        parts = [c for c in order if re.fullmatch(re.escape(need) + r"[a-z]", c)]
        return parts or [need]

    edges = [(src, cid) for cid in order for need in chunks[cid][2] for src in expand(need)]
    linked = {n for e in edges for n in e}
    succ, pred = {}, {}
    for s, d in edges:
        succ.setdefault(s, []).append(d)
        pred.setdefault(d, []).append(s)

    @functools.lru_cache(None)
    def depth(n):
        return 1 + max((depth(d) for d in succ.get(n, [])), default=0)

    def chains(n, length):
        if length == 1:
            return [[n]]
        return [[n] + p for d in succ.get(n, []) if depth(d) == length - 1
                for p in chains(d, length - 1)]

    maxlen = max(map(depth, linked))
    longest = [p for n in sorted(linked) if n not in pred and depth(n) == maxlen
               for p in chains(n, maxlen)]
    crit_nodes = {n for p in longest for n in p}
    crit_edges = {(p[i], p[i + 1]) for p in longest for i in range(len(p) - 1)}

    starts = [n for n in order if n in linked and n not in pred]
    gate_nodes = sorted(n for n in linked if n in gates)
    unknown = sorted(n for n in linked if n not in chunks and n not in gates)
    standalone = [n for n in order if n not in linked]

    def label(n):
        t = chunks[n][0] if n in chunks else gates.get(n, "?")
        return f'{n}["{n} {t.replace(chr(34), chr(39))}"]'

    # A directive, since the artifact host renders with its own configuration, not the page's.
    lines = [
        '%%{init: {"flowchart": {"rankSpacing": 30, "nodeSpacing": 20, "wrappingWidth": 130, '
        '"padding": 8}}}%%',
        "flowchart LR",
    ]
    by_section = {}
    for n in order:
        if n in linked:
            by_section.setdefault(chunks[n][1], []).append(n)
    for i, (sec, ns) in enumerate(by_section.items()):
        lines.append(f'  subgraph S{i}["{sec}"]')
        lines += ["    " + label(n) for n in ns]
        lines.append("  end")
    lines += ["  " + label(g) for g in gate_nodes]
    lines += [f"  {s} --> {d}" for s, d in edges]
    lines += [
        "  classDef crit stroke:#d0683c,stroke-width:3px",
        "  classDef start stroke:#4f9a73,stroke-width:2px,stroke-dasharray:5 3",
        "  classDef critstart stroke:#d0683c,stroke-width:3px,stroke-dasharray:5 3",
        "  classDef gate stroke:#8a8f99,stroke-width:2px,stroke-dasharray:2 3",
    ]
    crit = [n for n in order if n in crit_nodes and n not in starts]
    crit_start = [n for n in starts if n in crit_nodes]
    start = [n for n in starts if n not in crit_nodes]
    for names, cls in ((crit, "crit"), (crit_start, "critstart"), (gate_nodes, "gate"),
                       (start, "start")):
        if names:
            lines.append(f"  class {','.join(names)} {cls}")
    link_crit = [str(i) for i, e in enumerate(edges) if e in crit_edges]
    link_gate = [str(i) for i, (s, _) in enumerate(edges) if s in gates]
    if link_crit:
        lines.append(f"  linkStyle {','.join(link_crit)} stroke:#d0683c,stroke-width:3px")
    if link_gate:
        lines.append(f"  linkStyle {','.join(link_gate)} stroke-dasharray:2 3")

    e = html.escape
    chain_html = "\n".join(
        '<p class="chain">' + " → ".join(f"<b>{e(n)}</b>" for n in p) + "</p>" for p in longest)
    q = (len(standalone) + 3) // 4  # four columns, roadmap order down each
    cols = [standalone[i * q:(i + 1) * q] for i in range(4)]
    col_html = "\n".join(
        "<section><ul>"
        + "".join(f'<li><span class="id">{e(n)}</span> {e(chunks[n][0])}</li>' for n in c)
        + "</ul></section>" for c in cols if c)
    start_html = ", ".join(f'<span class="id">{e(n)}</span>' for n in start + crit_start)

    today = datetime.date.today()
    page = TEMPLATE.read_text()
    for key, value in {
        "MERMAID": e("\n".join(lines)),
        "CHAINS": chain_html,
        "STEPS": str(maxlen - 1),
        "NCHAINS": str(len(longest)),
        "STANDALONE": col_html,
        "STARTS": start_html,
        "NEXT": next_id,
        "DATE": f"{today.day} {today:%B %Y}",
        "NOTE": e(args.note),
    }.items():
        page = page.replace("{{" + key + "}}", value)
    args.out.write_text(page)

    print(f"{len(order)} chunks, {len(edges)} edges, {len(standalone)} standalone")
    print(f"longest: {maxlen - 1} steps, {len(longest)} chains")
    for p in longest:
        print("  " + " -> ".join(p))
    print("can start:", ", ".join(start + crit_start))
    print("gates:", ", ".join(gate_nodes) or "none")
    if unknown:
        print("needs naming nothing open:", ", ".join(unknown))


if __name__ == "__main__":
    main()
