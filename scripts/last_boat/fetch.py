#!/usr/bin/env python3
"""Brings the models of the game Last Boat from https://horrd.com/nvidia: scripts/last_boat/fetch.py <folder>
Each is checked against the sum in models.json; what is there already is left alone."""
import hashlib, json, pathlib, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor

to = pathlib.Path(sys.argv[1])
to.mkdir(parents=True, exist_ok=True)
models = json.loads((pathlib.Path(__file__).parent / "models.json").read_text())


def bring(m):
    file = to / f"{m['name']}.glb"
    if not file.exists():
        ask = urllib.request.Request(f"https://horrd.com/api/simready?id={m['id']}&visual=2", headers={"User-Agent": "asset-fetch/1.0"})
        data = urllib.request.urlopen(ask, timeout=600).read()
        if hashlib.sha256(data).hexdigest() != m["sha256"]:
            return f"{m['name']}: not the file it was"
        file.write_bytes(data)


with ThreadPoolExecutor(5) as pool:
    wrong = [w for w in pool.map(bring, models) if w]
sys.exit("\n".join(wrong) or None)
