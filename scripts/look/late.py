#!/usr/bin/env python3
"""Pictures that came late, live beside new. A mean hides them, and they are what one feels.

late.py <frames.json>                         the browser's tour: {"live": [round, ...], "new": [...]}, a round being
                                              {spot: [ms of every picture]}
late.py --desktop <new last.log> [<live's>]   the desktop's tour: its lines SPOT name mean slowest-twentieth worst count [late],
                                              WALK name mean 99-in-100 worst count late seconds places stuck
                                              and HITCH name ms second x z where-to

Late is over 33.3 ms: two turns of a 60 Hz screen. It only tells and never fails. The eye stands still at every spot;
a hitch that comes from walking shows on the desktop's walks only."""
import json, re, sys

LATE = 33.3


def table(rows, head):
    """rows: name, (late, all, worst) of live or None, the same of new; late is None if the program does not count them."""
    def cell(v):
        return "-".rjust(19) if v is None else f"{'?' if v[0] is None else v[0]:>4} of {v[1]:<5} {v[2]:6.1f}"
    print(head + ": late and worst, live | new")
    for name, was, is_ in rows:
        print(f"  {name:<14}{cell(was)}  |{cell(is_)}")


def total(rows, i):
    have = [r[i] for r in rows if r[i]]
    if not have or any(v[0] is None for v in have):
        return None
    return sum(v[0] for v in have), sum(v[1] for v in have), max(v[2] for v in have)


def verdict(rows, what, apart=""):
    # Without a count, what is known is whether the worst was late.
    was, is_ = total(rows, 1), total(rows, 2)
    worst = max((r[2] for r in rows if r[2]), key=lambda v: v[2])[2]
    bad = [r for r in rows if r[2] and r[2][2] > LATE]
    if not bad:
        print(f"{what}: no picture over {LATE} ms, the worst {worst:.1f}")
        return
    where = ", ".join(f"{r[0]} ({r[2][2]:.0f} ms)" for r in sorted(bad, key=lambda r: -r[2][2]))
    count = f"{is_[0]} of {is_[1]} pictures" if is_ else "pictures"
    beside = f"; live {was[0]} of {was[1]}, worst {was[2]:.0f} ms{apart}" if was else ""
    print(f"NOTE  {what}: {count} over {LATE} ms, at {where}{beside}")


def walks(path):
    """{name: (its words, its hitches)}"""
    found = {}
    try:
        lines = open(path, errors="replace").read().splitlines()
    except OSError:
        return found
    for line in lines:
        w = line.split(None, 9)
        if w[:1] == ["WALK"] and len(w) == 10:
            found[w[1]] = (w[2:], [])
        elif w[:1] == ["HITCH"] and w[1] in found:
            found[w[1]][1].append(line.split(None, 6)[2:])
    return found


def tell_walks(new, old):
    for name, how in (("cold", "right after the start"), ("warm", "once all has been seen")):
        if name not in new:
            continue
        def words(w):
            return f"{w[4]} of {w[3]} pictures over {LATE} ms, worst {float(w[2]):.0f}, 99 in 100 under {float(w[1]):.1f}, mean {float(w[0]):.1f}"
        w, hitches = new[name]
        beside = f"; live in its own check: {words(old[name][0])}" if name in old else ""
        halted = f"; STUCK {w[7]} times, {w[6]} places reached" if w[7] != "0" else ""
        print(f"{'NOTE  ' if w[4] != '0' or halted else ''}desktop, walking {w[5]} s {how}: {words(w)}{halted}{beside}")
        for ms, after, x, z, *to in hitches:
            print(f"      {float(ms):4.0f} ms after {after} s at {x} {z}, on the way: {' '.join(to)}")


if sys.argv[1] == "--desktop":
    def read(path):
        """The lines of start, first round and second round, each {name: (late, all, worst)}."""
        found = []
        for line in open(path, errors="replace"):
            m = re.match(r"SPOT (\S+) [\d.]+ [\d.]+ ([\d.]+) (\d+)(?: (\d+))?\s*$", line)
            if m:
                worst = float(m[2])
                late = int(m[4]) if m[4] else (0 if worst <= LATE else None)
                found.append((m[1], (late, int(m[3]), worst)))
        start = {n: v for n, v in found if n.startswith("start-")}
        rest = [f for f in found if not f[0].startswith("start-")]
        half = len(rest) // 2
        return start, dict(rest[:half]), dict(rest[half:])
    new = read(sys.argv[2])
    old = ({}, {}, {})
    if len(sys.argv) > 3:
        try:
            old = read(sys.argv[3])
        except OSError:
            pass
    for part, now, was in zip(("just started", "first time round", "second time round"), new, old):
        rows = [(n, was.get(n), v) for n, v in now.items()]
        if rows:
            table(rows, f"desktop, {part}")
            verdict(rows, f"desktop, {part}", " (measured in its own check, at another hour)")
    tell_walks(walks(sys.argv[2]), walks(sys.argv[3]) if len(sys.argv) > 3 else {})
else:
    data = json.load(open(sys.argv[1]))
    def of(rounds, name):
        ms = [t for r in rounds for t in r.get(name, [])]
        return (sum(t > LATE for t in ms), len(ms), max(ms)) if ms else None
    names = list(data["new"][0])
    rows = [(n, of(data["live"], n), of(data["new"], n)) for n in names]
    table(rows, "browser, all rounds together")
    verdict(rows, "browser")
