"""Build mode: what is placed in the world by hand, from the game and from a terminal (`scripts/build` in the game's repository).

The one list is kept here, in `now.json`: every change is in it before it is answered, with what is needed to undo it,
whoever made it. `save` writes `<area>.things.json`, the file the game itself reads (`assets/things/placed/<area>.json`).
A name with `_ground_` before it is no thing but one stroke of the ground brush: by how many millimetres the land is higher
or lower than it was baked, point by point, every half metre. They add up, in any order. `_` hides them from games too old for them.

The game hears of changes with the news of `/api/live`. New models lie in `models/`, and are fetched from here.
"""
import array
import base64
import binascii
import json
import math
import os
import re
import sys
import threading
import time
import zlib

import settings

DIR = os.path.join(settings.DATA, "build")
SHIPPED = os.path.join(settings.ROOT, "assets", "things", "placed")
NAME = re.compile(r"^[a-z0-9_]{1,64}$")
MODEL_PATH = re.compile(r"^/api/build/models/([a-z0-9_]{1,64})\.glb$")
SOLID = ("no", "roughly", "exactly")
MOST = 500  # as in src/world/things.rs
UNDO = 300
SAVES = 60
LARGEST = 32 * 1024 * 1024  # of a model; the game takes no more either
GROUND = "_ground_"
BRUSHES = ("raise", "lower", "smooth", "flatten", "many")
SIDE = 160  # points to a side of one stroke, at most; as in src/world/tiles/brush.rs
STROKES = 240  # more than this, and the older half becomes one
BLOCK = 128  # points to a side of what they become
WAIT = 6.0  # how long the game has to say where the player is

_lock = threading.RLock()
_heard = threading.Condition(_lock)
_asked = 0
_answers: list[dict] = []
_state: dict | None = None


def _write(path: str, text: str) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    fresh = f"{path}.new"
    with open(fresh, "w", encoding="utf-8") as fh:
        fh.write(text)
        fh.flush()
        os.fsync(fh.fileno())
    os.replace(fresh, path)


def _read(path: str):
    try:
        with open(path, encoding="utf-8") as fh:
            found = json.load(fh)
        return found if isinstance(found, dict) else None
    except (OSError, ValueError):
        return None


def _now() -> dict:
    global _state
    if _state is None:
        path = os.path.join(DIR, "now.json")
        found = _read(path)
        if found is None and os.path.exists(path):
            # Damaged: kept for whoever wants to look, and the last good one is taken.
            os.replace(path, f"{path}.damaged-{int(time.time())}")
        found = found or _read(os.path.join(DIR, "before.json")) or {}
        _state = {"rev": 0, "areas": {}, "undo": [], "done": [], **found}
    return _state


def _keep(state: dict) -> None:
    """Only what is on the disk counts: if it cannot be written, nothing has changed."""
    global _state
    path = os.path.join(DIR, "now.json")
    if os.path.exists(path) and _read(path) is not None:
        os.replace(path, os.path.join(DIR, "before.json"))
    _write(path, json.dumps(state, ensure_ascii=False) + "\n")
    _state = state


def _number(value, least: float, most: float, what: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or not least <= value <= most:
        raise ValueError(f"{what} takes a number from {least:g} to {most:g}")
    return round(float(value), 4)


def thing(words) -> dict:
    """One of them as the file has it, or ValueError in plain words."""
    if not isinstance(words, dict):
        raise ValueError("A thing is a list of words, like its model and where it stands")
    words = dict(words)
    model, at = words.pop("model", None), words.pop("at", None)
    if not isinstance(model, str) or not NAME.match(model):
        raise ValueError("model takes a name in small letters, digits and _")
    if not isinstance(at, list) or len(at) != 2:
        raise ValueError("at takes two numbers, north and east")
    out = {"model": model, "at": [_number(v, -3000, 3000, "at") for v in at]}
    high = words.pop("high", None)
    if high is not None:
        out["high"] = _number(high, -200, 1000, "high")
    turn = words.pop("turn", 0)
    out["turn"] = _number(turn, -1e6, 1e6, "turn") % 360
    out["size"] = _number(words.pop("size", 1), 0.05, 20, "size")
    solid = words.pop("solid", "exactly")
    if solid not in SOLID:
        raise ValueError("solid takes one of " + ", ".join(SOLID))
    if solid != "exactly":
        out["solid"] = solid
    if words:
        raise ValueError(f"There is nothing called {sorted(words)[0]!r}")
    return out


def _points(words: dict) -> array.array:
    """The millimetres of a stroke, row by row."""
    try:
        packed = base64.b64decode(words["by"], validate=True)
        opened = zlib.decompressobj()
        raw = opened.decompress(packed, 2 * SIDE * SIDE + 1)
    except (binascii.Error, zlib.error, ValueError, TypeError):
        raise ValueError("by cannot be read") from None
    if not opened.eof or len(raw) != 2 * words["size"][0] * words["size"][1]:
        raise ValueError("by is not as long as size says")
    out = array.array("h", raw)
    if sys.byteorder == "big":
        out.byteswap()
    return out


def _whole(value, least: int, most: int, what: str) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or not least <= value <= most:
        raise ValueError(f"{what} takes a whole number from {least} to {most}")
    return value


def stroke(words) -> dict:
    """One stroke of the ground brush, or ValueError in plain words."""
    if not isinstance(words, dict) or set(words) != {"brush", "at", "wide", "least", "size", "by"}:
        raise ValueError("A stroke has a brush, at, wide, least, size and by")
    if words["brush"] not in BRUSHES:
        raise ValueError("brush takes one of " + ", ".join(BRUSHES))
    for key in ("at", "least", "size"):
        if not isinstance(words[key], list) or len(words[key]) != 2:
            raise ValueError(f"{key} takes two numbers")
    out = {"brush": words["brush"], "at": [_number(v, -3000, 3000, "at") for v in words["at"]], "wide": _number(words["wide"], 0, 200, "wide"),
           "least": [_whole(v, -6000, 6000, "least") for v in words["least"]], "size": [_whole(v, 1, SIDE, "size") for v in words["size"]], "by": words["by"]}
    _points(out)
    return out


def _one(name: str, words) -> dict:
    return stroke(words) if name.startswith(GROUND) else thing(words)


def _merge(things: dict, undo: list, area: str) -> list:
    """The older half of too many strokes becomes one, cut into blocks. They cannot be undone any more, nor what was done before them."""
    names = sorted(n for n in things if n.startswith(GROUND) and things[n]["brush"] != "many")
    if len(names) <= STROKES:
        return undo
    old = names[:len(names) - STROKES // 2]
    sums: dict = {}
    for name in old:
        words = things[name]
        (x0, y0), (wide, _) = words["least"], words["size"]
        for k, up in enumerate(_points(words)):
            if up:
                x, y = x0 + k % wide, y0 + k // wide
                block = sums.setdefault((x // BLOCK, y // BLOCK), [0] * (BLOCK * BLOCK))
                block[y % BLOCK * BLOCK + x % BLOCK] += up
    named = lambda x, y: f"{GROUND}0_{x + 500:04d}_{y + 500:04d}"
    for at, block in sums.items():
        for k, up in enumerate(_points(things[named(*at)]) if named(*at) in things else ()):
            block[k] += up
    if any(not -32768 <= v <= 32767 for block in sums.values() for v in block):
        return undo
    for name in old:
        del things[name]
    for (x, y), block in sums.items():
        raw = array.array("h", block)
        if sys.byteorder == "big":
            raw.byteswap()
        things.pop(named(x, y), None)
        if any(block):
            things[named(x, y)] = {"brush": "many", "at": [(x + 0.5) * BLOCK / 2, -(y + 0.5) * BLOCK / 2], "wide": BLOCK / 2, "least": [x * BLOCK, y * BLOCK],
                                                             "size": [BLOCK, BLOCK], "by": base64.b64encode(zlib.compress(raw.tobytes(), 6)).decode()}
    gone = set(old)
    last = max((i for i, u in enumerate(undo) if u["area"] == area and gone & set(u["was"])), default=-1)
    return undo[last + 1:]


def _things(state: dict, area: str) -> dict:
    """What stands in an area. One nobody has built in yet is as the game was shipped."""
    if area in state["areas"]:
        return state["areas"][area]
    found = _read(os.path.join(DIR, f"{area}.things.json")) or _read(os.path.join(SHIPPED, f"{area}.json")) or {}
    out = {}
    for name, words in found.items():
        try:
            if NAME.match(name):
                out[name] = _one(name, words)
        except ValueError:
            continue
    return out


def change(body: dict) -> dict:
    """`set`: whole things by name, or null to take one away. `change`: only some words of ones that stand.
    `undo`, `save`. The same `id` twice is done once: the game asks again if it did not hear the answer."""
    ident = body.get("id")
    if not isinstance(ident, str) or not 1 <= len(ident) <= 80:
        raise ValueError("Every change needs an id of its own")
    by = str(body.get("by") or "?")[:40]
    with _lock:
        old = _now()
        if ident in old["done"]:
            return {"ok": True, "rev": old["rev"], "again": True}
        state = json.loads(json.dumps(old))
        said = {}
        if body.get("undo"):
            if not state["undo"]:
                raise ValueError("There is nothing to undo")
            last = state["undo"].pop()
            things = _things(state, last["area"])
            for name, was in last["was"].items():
                if was is None:
                    things.pop(name, None)
                else:
                    things[name] = was
            state["areas"][last["area"]] = things
            said = {"undone": sorted(last["was"]), "by": last["by"], "area": last["area"], "set": last["was"]}
        else:
            area = body.get("area")
            if not isinstance(area, str) or not NAME.match(area):
                raise ValueError("In which area?")
            things = _things(state, area)
            if body.get("save"):
                # Before a list that was never touched is written, it has to be known.
                state["areas"][area] = things
                said = {"saved": _save(area, things), "things": sum(not n.startswith(GROUND) for n in things)}
            else:
                wanted = {}
                for name, words in (body.get("change") or {}).items():
                    if name not in things or name.startswith(GROUND):
                        raise ValueError(f"Nothing here is called {name}")
                    if not isinstance(words, dict):
                        raise ValueError("change takes words and what they are to be")
                    wanted[name] = thing({**things[name], **words})
                for name, words in (body.get("set") or {}).items():
                    if not NAME.match(name):
                        raise ValueError("A name takes small letters, digits and _")
                    wanted[name] = None if words is None else _one(name, words)
                if not wanted:
                    raise ValueError("Nothing was asked")
                state["undo"] = (state["undo"] + [{"by": by, "area": area, "was": {n: things.get(n) for n in wanted}}])[-UNDO:]
                for name, words in wanted.items():
                    if words is None:
                        things.pop(name, None)
                    else:
                        things[name] = words
                state["undo"] = _merge(things, state["undo"], area)
                if sum(not n.startswith(GROUND) for n in things) > MOST:
                    raise ValueError(f"More than {MOST} things in one area are too many")
                state["areas"][area] = things
        state["rev"] += 1
        state["done"] = (state["done"] + [ident])[-400:]
        _keep(state)
        return {"ok": True, "rev": state["rev"], **said}


def _save(area: str, things: dict) -> str:
    text = "{\n" + ",\n".join(f"  {json.dumps(n)}: {json.dumps(things[n], ensure_ascii=False)}" for n in sorted(things)) + "\n}\n"
    path = os.path.join(DIR, f"{area}.things.json")
    if os.path.isfile(path):
        saves = os.path.join(DIR, "saves")
        os.makedirs(saves, exist_ok=True)
        with open(path, encoding="utf-8") as fh:
            _write(os.path.join(saves, f"{area}-{time.strftime('%Y%m%d-%H%M%S')}.json"), fh.read())
        for gone in sorted(n for n in os.listdir(saves) if n.startswith(f"{area}-"))[:-SAVES]:
            os.remove(os.path.join(saves, gone))
    _write(path, text)
    return path


def models() -> dict:
    """Name and stamp of each: a new stamp is a new model, and the game fetches it again."""
    out = {}
    try:
        for one in os.scandir(os.path.join(DIR, "models")):
            name, kind = os.path.splitext(one.name)
            if kind == ".glb" and NAME.match(name) and one.is_file(follow_symlinks=False) and one.stat().st_size <= LARGEST:
                info = one.stat()
                out[name] = f"{info.st_mtime_ns:x}-{info.st_size:x}"
    except OSError:
        pass
    return dict(sorted(out.items()))


def stamp() -> str:
    """Changes whenever the game would want to hear."""
    with _lock:
        return f"{_now()['rev']}.{_asked}.{'.'.join(models().values())}"


def news() -> dict:
    with _lock:
        state = _now()
        unsaved = [a for a, t in state["areas"].items() if t != (_read(os.path.join(DIR, f"{a}.things.json")) or {})]
        return {"rev": state["rev"], "ask": _asked, "areas": state["areas"], "models": models(), "unsaved": unsaved}


def whole() -> dict:
    """For `scripts/build`: also what is not saved, and what could be undone."""
    with _lock:
        state = _now()
        last = state["undo"][-1] if state["undo"] else None
        return {**news(), "folder": DIR, "undo": len(state["undo"]), "last": last and {"by": last["by"], "names": sorted(last["was"])}}


def ask() -> list[dict]:
    """Where is the player, and at what do they look? Every game that runs answers; the first one, and whoever is as quick."""
    global _asked
    with _heard:
        _asked = mine = max(_asked + 1, int(time.time() * 1000))
        until = time.monotonic() + WAIT
        while time.monotonic() < until and not any(a["ask"] >= mine for a in _answers):
            _heard.wait(until - time.monotonic())
    time.sleep(0.25)
    with _lock:
        return [a for a in _answers if a["ask"] >= mine]


def answer(body: dict, host: str) -> None:
    with _heard:
        if not isinstance(body.get("ask"), int) or not isinstance(body.get("area"), str):
            raise ValueError("That is no answer")
        _answers.append({**body, "host": host, "at": time.time()})
        del _answers[:-20]
        _heard.notify_all()
