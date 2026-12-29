#!/usr/bin/env python3
"""Works the character page by keys and mouse, twice: makes two people, and looks after a new start whether they are still
there (src/ui/desktop/hand.rs). Also says how long pictures took meanwhile. Settings go into a folder of their own.

scripts/people_hand.py     through `scripts/mt turn`, for it draws on the card; needs `cargo build --features autotest`"""
import os, re, subprocess, sys, tempfile
from pathlib import Path

tmp = Path.home() / "mindtide-work/.tmp"
bad = 0
with tempfile.TemporaryDirectory(prefix="hand-", dir=tmp if tmp.is_dir() else None) as home:
    for which in ("first", "again"):
        env = os.environ | {"MINDTIDE_AREA": os.environ.get("MINDTIDE_AREA", "far_shore"), "MINDTIDE_HAND": which, "MINDTIDE_ON": "person_maker", "MINDTIDE_OFFSCREEN": "1280x720", "XDG_CONFIG_HOME": home, "RUST_LOG": "warn,mindtide::ui::desktop=info", "BEVY_ASSET_ROOT": os.getcwd()}
        run = subprocess.run(["timeout", "300", os.environ.get("MINDTIDE_PROGRAM", "target/debug/mindtide")], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        said = re.sub(r"\x1b\[[0-9;]*m", "", run.stdout)
        print(f"-- {which}", *re.findall(r"(?:RIGHT|WRONG|TIME|HAND) .*", said), sep="\n")
        if run.returncode or "HAND done, 0 wrong" not in said: bad = 1; print("\n".join(said.splitlines()[-12:]) if "HAND done" not in said else "")
sys.exit(bad)
