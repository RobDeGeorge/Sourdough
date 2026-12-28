#!/usr/bin/env python3
"""The speeds of the desktop version, live beside new, and the verdict.

speed.py <spots.json> <speed.txt> <live's speed.txt> --live <log> <log> --new <log> <log>
    the logs of tour.sh; of each its last round counts
speed.py --close <spots.json> --live <log> --new <log> <log>
    ends with 3 if live need not go round once more, for new is nowhere within 1 ms of the limit, or 2 ms dearer than live
speed.py --mean <first speed.txt> <second speed.txt> <speed.txt> <live's speed.txt>
    two measurements of the same build: the mean counts

The last line is SPEED OK or TOO SLOW. The limit is 16.7 ms at every spot. Where live itself is over it, new may not be
slower than live, give or take 0.5 ms that cannot be measured; but not twice running at the same spot, or it creeps up by
that much with every release: so live's own speed.txt is asked whether it was LET THROUGH there (it may be missing).
--isle <spots>, before --live: more spots, which only a version with the island has. Has live none of them, they are held to
the limit alone, stand with a dash for live, and are not in the average.
NOTE names what is more than 2 ms dearer than live: told, no failure."""
import json, os, re, sys

LIMIT, SLIP, NOISE = float(os.environ.get("LIMIT_MS", 16.7)), 2.0, 0.5
THROUGH = "NOTE  LET THROUGH, a little slower than live where live is over the limit too: "
mean = lambda v: sum(v) / len(v)


def let_through(path):
    """The spots at which this one was let through."""
    try:
        said = [l[len(THROUGH):] for l in open(path) if l.startswith(THROUGH)]
    except OSError:
        return set()
    return {part.split()[0] for l in said for part in l.split(", ")}


def verdict(rows, more, before):
    """rows: (name, live ms, new ms); before: live's speed.txt"""
    out = ["spot          live ms   new ms   change"]
    line = lambda n, a, b: f"{n:<13}{a:8.1f}{b:9.1f}{b - a:+9.1f}"
    alone = [r for r in rows if r[1] is None]
    rows = [r for r in rows if r[1] is not None]
    out += [line(*r) for r in rows]
    a, b = mean([r[1] for r in rows]), mean([r[2] for r in rows])
    out += [line("average", a, b) + f"   ({1000 / a:.0f} and {1000 / b:.0f} frames a second)"] + more
    out += [f"{n:<13}{'-':>8}{b:9.1f}      new" for n, _, b in alone]
    if alone:
        out.append(f"island        {mean([r[2] for r in alone]):16.1f}      on average, live has none of it")
    over = [r for r in rows if r[2] > LIMIT]
    again = let_through(before)
    slow = [r for r in over if r[2] > r[1] + NOISE or r[1] <= LIMIT or (r[2] > r[1] and r[0] in again)]
    through = [r for r in over if r not in slow and r[2] > r[1]]
    was = [r[0] for r in over if r[2] <= r[1]]
    dear = [f"{r[0]} ({r[2] - r[1]:+.1f} ms)" for r in rows if r[2] - r[1] > SLIP]
    if was:
        out.append(f"NOTE  over {LIMIT} ms, as live is, and no slower than live: {', '.join(was)}")
    if through:
        out.append(THROUGH + ", ".join(f"{n} {b:.1f} ms (live {a:.1f})" for n, a, b in through))
    twice = [r[0] for r in slow if r[0] in again]
    if twice:
        out.append(f"NOTE  live was let through already at {', '.join(twice)}: not twice running")
    if dear:
        out.append(f"NOTE  more than {SLIP:.0f} ms dearer than live: {', '.join(dear)}")
    slow += [r for r in alone if r[2] > LIMIT]
    out.append(f"TOO SLOW: over {LIMIT} ms at " + ", ".join(f"{r[0]} ({r[2]:.1f})" for r in slow) if slow else "SPEED OK")
    return out


def table(path):
    rows = []
    for text in open(path):
        m = re.match(r"(\S+)\s+([\d.]+|-)\s+([\d.]+)\s+(?:[+-][\d.]+|new)", text)
        if m and m[1] != "average":
            rows.append((m[1], None if m[2] == "-" else float(m[2]), float(m[3])))
    return rows


isle = []
if "--isle" in sys.argv:
    at = sys.argv.index("--isle")
    isle = [s["name"] for s in json.load(open(sys.argv[at + 1]))]
    del sys.argv[at:at + 2]
close = sys.argv[1] == "--close"
if close:
    sys.argv[1:3] = [sys.argv[2], "", ""]
if sys.argv[1] == "--mean":
    one, two = table(sys.argv[2]), table(sys.argv[3])
    if not one or [r[0] for r in one] != [r[0] for r in two]:
        sys.exit("FAIL  the two tables are not of the same spots")
    rows = [(a[0], None if None in (a[1], b[1]) else mean([a[1], b[1]]), mean([a[2], b[2]])) for a, b in zip(one, two)]
    out, to = verdict(rows, ["desktop version, the mean of two measurements: speed-1.txt and speed-2.txt"], sys.argv[5]), sys.argv[4]
else:
    names, to = [s["name"] for s in json.load(open(sys.argv[1]))], sys.argv[2]
    at = sys.argv.index("--new")
    def last_round(path, names):
        ms = [(m[1], float(m[2])) for m in (re.match(r"SPOT (\S+) ([\d.]+) ", l) for l in open(path, errors="replace")) if m and m[1] != "average"]
        ms = ms[-len(names):]
        if [n for n, _ in ms] != names:
            sys.exit(f"FAIL  {path} does not end with a whole round of the spots")
        return [v for _, v in ms]
    has = lambda path: bool(isle) and any(l.startswith(f"SPOT {isle[-1]} ") for l in open(path, errors="replace"))
    live = [last_round(p, names + isle if has(p) else names) for p in sys.argv[5:at]]
    new = [last_round(p, names + isle) for p in sys.argv[at + 1:]]
    rows = [(n, mean([r[i] for r in live]) if all(len(r) > i for r in live) else None, mean([r[i] for r in new])) for i, n in enumerate(names + isle)]
    if close:
        why = [n for n, a, b in rows if a is not None and (b > LIMIT - 1 or b - a > SLIP)]
        if why:
            print("live goes round once more, for " + ", ".join(why))
        sys.exit(0 if why else 3)
    who, own = ("live", live) if len(live) > 1 else ("new", new)
    apart = max(max(r[i] for r in own) - min(r[i] for r in own) for i in range(len(names)))
    out = verdict(rows, [f"desktop version, by turns, {len(live)} of live and {len(new)} of new; {who} differed from itself by up to {apart:.1f} ms at one spot"], sys.argv[3])
with open(to, "w") as f:
    f.write("\n".join(out) + "\n")
print("\n".join(out))
