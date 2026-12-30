#!/usr/bin/env python3
"""Cut a film together: films/make.py films/01-hero [--size 1080x1920] [--draw]

Takes the pictures and the sound of every shot from target/films/<name>/pictures (`scripts/film`; with --draw it draws what
is missing or has changed), works out the music from score.json, and lays all of it together: target/films/<name>/<name>.mp4
"""
import argparse, hashlib, json, subprocess, sys
from pathlib import Path
import numpy as np

HERE = Path(__file__).resolve().parent.parent
R = 48000
a = argparse.ArgumentParser()
a.add_argument("film", type=Path)
a.add_argument("--size", help="the film's own, if not said")
a.add_argument("--draw", action="store_true")
a.add_argument("--sound", action="store_true", help="only the sound, no pictures")
a = a.parse_args()
film = a.film.resolve()
subprocess.run([sys.executable, str(film / "film.py")], check=True, env={**__import__("os").environ, "PYTHONPATH": str(HERE / "films"), "PYTHONDONTWRITEBYTECODE": "1"})
reel, plan = json.loads((film / "reel.json").read_text()), json.loads((film / "cuts.json").read_text())
a.size = a.size or plan["size"]
out = HERE / "target/films" / film.name
shots = out / "pictures"
shots.mkdir(parents=True, exist_ok=True)
rate = plan["rate"]
made = lambda s: hashlib.sha256((json.dumps(s, sort_keys=True) + a.size).encode()).hexdigest()
if a.draw:
    stale = [s["name"] for s in reel["shots"] if not (shots / f"{s['name']}.made").exists() or (shots / f"{s['name']}.made").read_text() != made(s)]
    print("to draw:", stale, flush=True)
    if stale:
        subprocess.run([sys.executable, str(HERE / "scripts/film"), str(film), "--size", a.size, "--only", ",".join(stale)], check=True)
        for s in reel["shots"]:
            if s["name"] in stale:
                (shots / f"{s['name']}.made").write_text(made(s))

total = sum(round((c["b"] - c["a"]) * rate) for c in plan["cuts"])
long = int(total / rate * R)
mix = np.zeros((long + R, 2))
frames, at = [], 0
for c in plan["cuts"]:
    n = round((c["b"] - c["a"]) * rate)
    first = round(c["a"] * rate)
    frames += [str(shots / f"{c['shot']}-{first + i:04}.png") if c["shot"] else None for i in range(n)]
    begin = int(at / rate * R)
    f = shots / f"{c['shot']}.f32"
    if c["shot"] and f.exists():
        own = np.fromfile(f, dtype=np.float32).reshape(-1, 2).astype(float)[int(c["a"] * R):int(c["b"] * R)]
        own = np.nan_to_num(own)
        g = c["gain"]
        t = np.arange(len(own)) / R
        g = np.interp(t, [k[0] for k in g], [k[1] for k in g]) if isinstance(g, list) else np.full(len(own), float(g))
        # A cut must not click.
        edge = min(480, len(own) // 4)
        g[:edge] *= np.linspace(0, 1, edge)
        g[-edge:] *= np.linspace(1, 0, edge)
        mix[begin:begin + len(own)] += (own * g[:, None])[:max(0, len(mix) - begin)]
    at += n
if (film / "score.json").exists():
    raw = out / "score.raw"
    subprocess.run([str(HERE / "sound/bench/core/target/release/examples/song"), f"../../../films/{film.name}/score", str(raw)], check=True)
    music = np.fromfile(raw, dtype=np.float32).reshape(-1, 2).astype(float) * plan["music"]
    n = min(len(music), len(mix))
    mix[:n] += music[:n]
mix = mix[:long]
if mix.any():
    fade = min(long, R // 5)
    mix[-fade:] *= np.linspace(1, 0, fade)[:, None]
    (out / "mix.raw").write_bytes(mix.astype(np.float32).tobytes())
    raw = ["-f", "f32le", "-ar", str(R), "-ac", "2", "-i", str(out / "mix.raw")]
    said = subprocess.run(["ffmpeg", "-hide_banner", *raw, "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True).stderr
    is_ = float(said.rsplit("I:", 1)[1].split()[0])
    gain = plan["level"] - is_
    print(f"loudness {is_:.1f} LUFS, so {gain:+.1f} dB")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *raw, "-af", f"volume={gain}dB,alimiter=limit=0.89:attack=3:release=120:level=false", str(out / "mix.wav")], check=True)
if a.sound:
    sys.exit()
dark = out / "black.png"
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", f"color=black:s={a.size}", "-frames:v", "1", "-update", "1", str(dark)], check=True)
lacking = [f for f in frames if f and not Path(f).exists()]
if lacking:
    sys.exit(f"{len(lacking)} pictures are missing, the first {lacking[0]}")
(out / "list.txt").write_text("ffconcat version 1.0\n" + "".join(f"file '{f or dark}'\nduration {1 / rate:.8f}\n" for f in frames))
end = out / f"{film.name}.mp4"
sound = ["-i", str(out / "mix.wav"), "-c:a", "aac", "-b:a", "256k"] if mix.any() else []
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-r", str(rate), "-f", "concat", "-safe", "0", "-i", str(out / "list.txt"), *sound, "-r", str(rate), "-frames:v", str(total),
                "-c:v", "libx264", "-preset", "slow", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(end)], check=True)
print(end, f"{total} pictures, {total / rate:.2f} s")
