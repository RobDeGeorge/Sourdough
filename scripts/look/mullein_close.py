#!/usr/bin/env python3
"""Pictures from close by have to know where the plants stand. Run once with
RUST_LOG=warn,mindtide=debug scripts/mt photo twinmoon_cove mullein > find.log 2>&1
then this with find.log: it writes the close views into tests/views/twinmoon_cove_mullein.json."""
import json, math, re, sys

text = re.sub(r"\x1b\[[0-9;]*m", "", open(sys.argv[1], errors="replace").read())
plants = sorted({tuple(map(float, m)) for m in re.findall(r"mullein at (\S+) (\S+) (\S+)", text)})
assert plants, "no plants in the log: was RUST_LOG set to debug?"
plants.sort(key=lambda p: math.hypot(p[0] + 3, p[2] - 24.8))
path = "tests/views/twinmoon_cove_mullein.json"
hour = 16.5
up = math.radians((hour - 6.7) * 15)
sun = (-0.42, math.cos(up))  # as in src/world/moons.rs, seen from above
long = math.hypot(*sun)


def view(name, plant, back, high, turn):
    """`turn` 0 has the sun behind you, 180 behind the plant."""
    a = math.atan2(sun[1] / long, sun[0] / long) + math.radians(turn)
    s = [round(plant[0] + back * math.cos(a), 2), round(plant[2] + back * math.sin(a), 2)]
    return {"name": name, "pos": [s[0], round(plant[1] + 1.6, 2), s[1]], "stand": s, "target": [plant[0], round(plant[1] + high, 2), plant[2]], "hour": hour}


made = [view("1-close-sun-on-it", plants[0], 1.7, 0.8, 25), view("5-sun-behind-it", plants[0], 1.7, 0.9, 160), view("6-spike", plants[0], 0.9, 1.35, 60), view("7-leaf", plants[0], 0.8, 0.7, 120)]
names = {v["name"] for v in made} | {"1-close", "5-spike"}
kept = [v for v in json.load(open(path)) if v["name"] not in names]
open(path, "w").write("[\n" + ",\n".join(" " + json.dumps(v) for v in sorted(kept + made, key=lambda v: v["name"])) + "\n]\n")
print(len(plants), "plants; the nearest", plants[0])
