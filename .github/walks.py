#!/usr/bin/env python3
"""The walks of tests/routes on a machine without a graphics card, several side by side.

    walks.py list                             what would be walked, a line each
    walks.py walk <program> <part> <parts>    this machine's share
    walks.py sieve <program> <part> <parts>   its share of the squares of the whole island: does anybody fall through? src/sieve.rs
    walks.py pics <program> <part> <parts>    its share of the pictures in .github/pics.json, drawn by the processor
    walks.py sum <folder> <parts>             what all shares together said: every stretch there, and somebody on land at all

Every route the full check takes: the cove's, and the island's where the game opens on it; one that `needs` a switch waits
for that. What fails is said as a note on the run, which can be read without signing in.
"""
import glob, json, os, re, signal, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

AT_ONCE = 2       # each world takes up to 4 GB, the machine has 16
LONGEST = 1560    # seconds; the game itself gives up a walk after 25 minutes here, for some machines are slower than the clock
TOLD = re.compile(r"^SIEVE (\d+) walkers, (\d+) fell through; (\d+) places were taken, (\d+) squares never came(?:, (\d+) holes)?(?:; on ground that a place brought along (\d+) walkers, (\d+) places taken)?$", re.M)
SQUARES = 1024    # the island's, of 32 m; should there be more one day, the last share takes them
WRONG = "cannot open"  # the game says so when it has not the right island, and opens the small cove instead
SECONDS = {"new_sounds": 430, "cannon": 840}  # where the number of legs says nothing about how long it takes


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


def run(program, what, area, **asked):
    """One world without drawing. What it ended with, what it said, and how long it took."""
    home, log = os.path.abspath(f"walked/{what}"), f"walked/{what}.log"
    os.makedirs(home)
    env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
    env |= {"BEVY_ASSET_ROOT": os.getcwd(), "MINDTIDE_BLIND": "1", "MINDTIDE_PATIENCE": "1500", "MINDTIDE_AREA": area, "MINDTIDE_SERVER": "http://127.0.0.1:9",
            "NO_COLOR": "1", "RUST_LOG": "error,bevy_extract=off", "XDG_CACHE_HOME": home, "XDG_CONFIG_HOME": home, "XDG_STATE_HOME": home, **asked}
    began, longest = time.time(), LONGEST if "MINDTIDE_ROUTE" in asked else 3 * LONGEST
    with open(log, "w") as out:
        try:
            code = subprocess.run([program], env=env, stdout=out, stderr=subprocess.STDOUT, timeout=longest).returncode
        except subprocess.TimeoutExpired:
            code = f"stopped after {longest} s"
    return code, open(log, errors="replace").read(), time.time() - began


def judge(what, code, said, took, good, telling):
    print(f"{'ok  ' if good else 'FAIL'} {what} {took:.0f} s", flush=True)
    if not good:
        lines = said.splitlines()
        why = [l for l in lines if re.match(telling, l) or "panicked" in l or WRONG in l] or lines[-12:]
        note("error", f"{what} (ended with {code})\n" + "\n".join(why))
    return bool(good)


def walk(program, route):
    code, said, took = run(program, name(route), json.load(open(route))["area"], MINDTIDE_ROUTE=route)
    good = code == 0 and WRONG not in said and re.search(r"^\d+ legs, 0 failed$", said, re.M)
    return judge(name(route), code, said, took, good, r"FAIL|\s+it says:|\d+ legs")


def sieve(program, lot):
    first, end = lot
    asked = {"MINDTIDE_SIEVE": "2", "MINDTIDE_SIEVE_FROM": str(first)} | ({"MINDTIDE_SIEVE_TO": str(end)} if end < SQUARES else {})
    code, said, took = run(program, f"squares-{first}-{end}", "island_cove", **asked)
    last = TOLD.search(said)
    good = code == 0 and WRONG not in said and last and last[2] == last[4] == (last[5] or "0") == "0"
    if good:
        # A stretch without a walker is nothing but sea. That not all of them are, `add_up` sees to.
        print(last[0] if last[1] != "0" else f"squares {first} to {end}: only sea")
    return judge(f"squares {first} to {end}", code, said, took, good, "FELL|HOLE|SIEVE")


AS = {"photos": "MINDTIDE_PHOTOS", "spots": "MINDTIDE_SPOTS", "people": "MINDTIDE_PEOPLE", "routes": "MINDTIDE_ROUTE"}


def draw(command, env, out, wanted, longest=3600, still=45):
    """Runs the program until it ends. Where the number of pictures is known, it is over as soon as all of them lie there and nothing
    has changed for a while: now and then the game draws its last picture and does not close, and held a computer for the whole hour."""
    game, began, seen, since = subprocess.Popen(command, env=env, stdout=out, stderr=subprocess.STDOUT, start_new_session=True), time.time(), None, time.time()
    while True:
        try:
            return game.wait(5)
        except subprocess.TimeoutExpired:
            pass
        sizes = sorted((f, os.path.getsize(os.path.join(d, f))) for d, _, fs in os.walk("drawn") for f in fs if f.endswith((".png", ".jpg")))
        if sizes != seen:
            seen, since = sizes, time.time()
        done = wanted is not None and len(sizes) >= wanted and all(size for _, size in sizes) and time.time() - since > still
        if done or time.time() - began > longest:
            os.killpg(game.pid, signal.SIGKILL)
            game.wait()
            return 0 if done else "stopped after an hour"


def pics(program, part, parts):
    """{"area": …, "env": {"MINDTIDE_ON": …}, "views": [{"name", "pos", "target", "hour"}, …]}; all of them in one world.
    "as": "spots" films instead, every picture a fixed step of time, however slowly it is drawn; "people" is the character page's figures;
    "routes" walks {"name", "route"} and draws it, one to a computer, its pictures called <name>-…"""
    asked = json.load(open(".github/pics.json"))
    mine, how = asked["views"][part::parts], asked.get("as", "photos")
    if not mine:
        return True
    os.makedirs("drawn")
    if how == "routes" and len(mine) > 1:  # each has a world of its own
        return judge(f"pictures {part + 1} of {parts}", 1, "FAIL more routes than computers", 0, False, "FAIL")
    json.dump(mine, open("walked/views.json", "w"))
    env = {k: v for k, v in os.environ.items() if k != "WAYLAND_DISPLAY"} | {k: str(v) for k, v in asked.get("env", {}).items() if k.startswith("MINDTIDE_")}
    home = os.path.abspath("walked/home")
    env |= {"BEVY_ASSET_ROOT": os.getcwd(), "MINDTIDE_AREA": asked.get("area", "island_cove"), AS[how]: mine[0]["route"] if how == "routes" else "walked/views.json", "MINDTIDE_SHOTS": "drawn",
            "MINDTIDE_SERVER": "http://127.0.0.1:9", "NO_COLOR": "1", "RUST_LOG": "warn", "XDG_CACHE_HOME": home, "XDG_CONFIG_HOME": home, "XDG_STATE_HOME": home}
    if how == "routes":  # a route may have an hour or a switch of its own
        env |= {k: str(v) for k, v in mine[0].get("env", {}).items() if k.startswith("MINDTIDE_")}
    if how != "photos":
        env["MINDTIDE_OFFSCREEN"] = "1280x720"
    began, log = time.time(), "walked/pics.log"
    with open(log, "w") as out:
        code = draw(["xvfb-run", "-a", "-s", "-screen 0 1280x720x24", program], env, out, len(mine) if how in ("photos", "people") else None)
    if how == "routes":
        for d, _, fs in list(os.walk("drawn")):
            for f in fs:
                os.rename(os.path.join(d, f), os.path.join("drawn", f"{mine[0]['name']}-{f}"))
    if how == "people":  # the game counts them: 000-name.png
        for d, _, fs in list(os.walk("drawn")):
            for f in fs:
                os.rename(os.path.join(d, f), os.path.join(d, re.sub(r"^\d{3}-", "", f)))
    there = {os.path.splitext(f)[0] for _, _, fs in os.walk("drawn") for f in fs if f.endswith((".png", ".jpg"))}
    missing = [v["name"] for v in mine if not any(t == v["name"] or how != "photos" and t.startswith(v["name"] + "-") for t in there)]
    said = open(log, errors="replace").read()
    return judge(f"pictures {part + 1} of {parts}", code, said + (f"\nFAIL missing: {', '.join(missing)}" if missing else ""), time.time() - began, code == 0 and not missing and WRONG not in said, "FAIL")


def stretches(parts):
    lots = parts * AT_ONCE
    cuts = [SQUARES * k // lots for k in range(lots + 1)]
    return list(zip(cuts, cuts[1:]))


def add_up(folder, parts):
    logs = {lot: f"{folder}/squares-{lot[0]}-{lot[1]}.log" for lot in stretches(parts)}
    told = {lot: TOLD.search(open(f, errors="replace").read()) for lot, f in logs.items() if os.path.exists(f)}
    missing = [f"{a} to {b}" for a, b in logs if not told.get((a, b))]
    walked, fell, _, late, holes, placed, full = (sum(int(t[k] or 0) for t in told.values() if t) for k in range(1, 8))
    unsought = any(t and t[5] is None for t in told.values())  # versions before 30 December took a hole for sea
    sea = sum(t[1] == "0" for t in told.values() if t)
    good = not missing and walked > 0 and fell == late == holes == 0
    text = f"the whole island: {walked} walkers, {fell} fell through, {"holes not looked for" if unsought else f"{holes} holes"}, {late} squares never came, {sea} of {len(logs)} stretches only sea"
    text += f"; on ground that a place brought along {placed} walkers, {full} places taken" if placed or full else ""
    note("notice" if good else "error", text + (f"; NO RESULT from squares {', '.join(missing)}" if missing else "") + ("" if walked else "; nobody walked at all"))
    sys.exit(not good)


def main():
    if sys.argv[1:] == ["list"]:
        return print("\n".join(f"{long(r):4} {r}" for r in routes()))
    if sys.argv[1:2] == ["sum"]:
        return add_up(sys.argv[2], int(sys.argv[3]))
    how, program, part, parts = sys.argv[1], os.path.abspath(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
    if how == "pics":
        os.makedirs("walked")
        sys.exit(not pics(program, part, parts))
    if how == "sieve":
        if not os.path.exists("src/sieve.rs") or "MINDTIDE_SIEVE_TO" not in open("src/sieve.rs").read():
            return note("warning", "NOT walked: this version cannot go over a part of the island, src/sieve.rs is missing or older")
        mine, one, called = stretches(parts)[part * AT_ONCE:][:AT_ONCE], sieve, "stretches of the island"
    elif how == "walk":
        mine, one, called = share(part, parts), walk, "walks"
    else:
        sys.exit(__doc__)
    os.makedirs("walked")
    began = time.time()
    with ThreadPoolExecutor(AT_ONCE) as two:
        good = list(two.map(lambda what: one(program, what), mine))
    note("notice" if all(good) else "error", f"part {part + 1} of {parts}: {sum(good)} of {len(good)} {called} passed in {(time.time() - began) / 60:.0f} min")
    sys.exit(not all(good) or not good)


if __name__ == "__main__":
    main()
