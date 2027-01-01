#!/usr/bin/env python3
"""Pictures of people made on the character page, many in one run, on one sheet (src/ui/desktop/album.rs).

scripts/people_sheet.py <list.json> <out folder> [columns]     through `scripts/mt turn`, for it draws on the card"""
import json, os, subprocess, sys
from pathlib import Path

shots, out, columns = sys.argv[1], Path(sys.argv[2]).resolve(), sys.argv[3] if len(sys.argv) > 3 else "6"
out.mkdir(parents=True, exist_ok=True)
for old in out.glob("*.png"): old.unlink()
env = os.environ | {"MINDTIDE_AREA": os.environ.get("MINDTIDE_AREA", "far_shore"), "MINDTIDE_PEOPLE": str(Path(shots).resolve()), "MINDTIDE_SHOTS": str(out), "MINDTIDE_ON": "person_maker", "MINDTIDE_OFFSCREEN": "1280x720", "RUST_LOG": "warn,mindtide::ui::desktop::album=info", "BEVY_ASSET_ROOT": os.getcwd()}
run = subprocess.run(["timeout", "400", "target/debug/mindtide"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
print(run.stdout[-6000:])
made, wanted = sorted(out.glob("*.png")), len(json.load(open(shots)))
if made: subprocess.run(["magick", "montage", "-limit", "memory", "1GiB", "-label", "%t", *[f"{p}[330x462]" for p in made], "-tile", f"{columns}x", "-geometry", "330x462+3+3", str(out / "sheet.jpg")])
print(f"{len(made)} of {wanted} pictures in {out}"); sys.exit(run.returncode or len(made) != wanted)
