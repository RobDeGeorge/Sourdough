#!/usr/bin/env python3
"""The walks of tests/routes on a machine without a graphics card, several side by side.

    walks.py list                             what would be walked, a line each
    walks.py walk <program> <part> <parts>    this machine's share

Every route the full check takes: the cove's, and the island's where the game opens on it; one that `needs` a switch waits
for that. What fails is said as a note on the run, which can be read without signing in.
"""
import glob, json, os, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

AT_ONCE = 2       # each world takes up to 4 GB, the machine has 16
LONGEST = 1500    # seconds; the game itself gives up a walk after 15 minutes
SECONDS = {"new_sounds": 430}  # where the number of legs says nothing about how long it takes


def routes():
    out = sorted(glob.glob("tests/routes/*.json"))
    on = json.load(open("assets/switches.json"))
    if re.search(r"^island_cove ", open("assets/made.txt").read(), re.M) and on["island"]["on"]:
        land = sorted(glob.glob("tests/routes/island/*.json")) or sys.exit("no routes for the island")
        out += [f for f in land if (n := json.load(open(f)).get("needs")) is None or on[n]["on"]]
    return out


def name(route):
    return os.path.basename(route)[:-5]


def long(route):
    return SECONDS.get(name(route), 25 + 5 * len(json.load(open(route))["legs"]))


def share(part, parts):
    """The longest first, each to whoever has least: the same on every machine."""
    lots = [[0, n, []] for n in range(parts)]
    for route in sorted(routes(), key=lambda r: (-long(r), r)):
        lot = min(lots)
        lot[0] += long(route)
        lot[2].append(route)
    return lots[part][2]


def note(kind, text):
    text = text[:3500].replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    print(f"::{kind}::{text}", flush=True)


def walk(program, route):
    home = os.path.abspath(f"walked/{name(route)}")
    os.makedirs(home)
    env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
    env |= {"BEVY_ASSET_ROOT": os.getcwd(), "MINDTIDE_BLIND": "1", "MINDTIDE_AREA": json.load(open(route))["area"], "MINDTIDE_ROUTE": route,
            "MINDTIDE_SERVER": "http://127.0.0.1:9", "NO_COLOR": "1", "RUST_LOG": "error,bevy_extract=off",
            "XDG_CACHE_HOME": home, "XDG_CONFIG_HOME": home, "XDG_STATE_HOME": home}
    began, log = time.time(), f"walked/{name(route)}.log"
    with open(log, "w") as out:
        try:
            code = subprocess.run([program], env=env, stdout=out, stderr=subprocess.STDOUT, timeout=LONGEST).returncode
        except subprocess.TimeoutExpired:
            code = "stopped after %d s" % LONGEST
    said = open(log, errors="replace").read()
    good = code == 0 and re.search(r"^\d+ legs, 0 failed$", said, re.M)
    print(f"{'ok  ' if good else 'FAIL'} {name(route)} {time.time() - began:.0f} s", flush=True)
    if not good:
        why = [l for l in said.splitlines() if re.match(r"FAIL|\d+ legs", l) or "panicked" in l] or said.splitlines()[-12:]
        note("error", f"{name(route)} (ended with {code})\n" + "\n".join(why))
    return bool(good)


def main():
    if sys.argv[1:] == ["list"]:
        return print("\n".join(f"{long(r):4} {r}" for r in routes()))
    program, part, parts = os.path.abspath(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
    mine = share(part, parts)
    os.makedirs("walked")
    began = time.time()
    with ThreadPoolExecutor(AT_ONCE) as two:
        good = list(two.map(lambda r: walk(program, r), mine))
    note("notice" if all(good) else "error", f"part {part + 1} of {parts}: {sum(good)} of {len(good)} walks passed in {(time.time() - began) / 60:.0f} min")
    sys.exit(not all(good) or not good)


if __name__ == "__main__":
    main()
