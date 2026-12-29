"""The owner's dashboard: what waits for them, what agents show, and their answers.

`server.py` asks this module for everything under /dashboard and /api/dashboard. Agents post with `scripts/dash`, which
writes `items/` and `bench.json`. Only this server writes `answers.jsonl`, answers and toggles both, each with its time and
the address it came from; the page shows both, so that a false one is noticed. There is no passcode.

On one computer the owner and the agents have the same address, so what is pressed there counts as the owner's: NO AGENT
EVER ANSWERS, TOGGLES OR PRESSES ANYTHING ON THE PAGE. Where agents have a computer to themselves, "agents_only" in the settings
makes what comes from there be written down and shown, but not count; only BUSY does, since it can do no more than stop them.
Whatever the setting, an answer is about looks, plans and going live. Deleting, money, security, permissions and the
rules need the owner's own word in chat.
"""
import datetime
import hashlib
import hmac
import ipaddress
import json
import os
import re
import secrets
import subprocess
import threading
import time
from urllib.parse import urlsplit

import settings

try:
    import pulse
except Exception as exc:  # noqa: BLE001  # the page works without it, and the server must start
    pulse = None
    print(f"<3>pulse not loaded: {type(exc).__name__}: {exc}", flush=True)

try:
    import stream
except Exception as exc:  # noqa: BLE001  # the same
    stream = None
    print(f"<3>stream not loaded: {type(exc).__name__}: {exc}", flush=True)

DIR = os.path.join(settings.DATA, "dashboard")
BOARD_DIR = settings.DATA
CHECKED_DIR = os.path.join(settings.WORK, ".checked")
# One folder for each model, finished as soon as there is a done/ with a README.md and pictures in it.
MODELS_DIR = os.path.join(settings.WORK, "models")
STATES = ("on the shelf", "being tried", "live")
# Marks what this server wrote, so that a line added to a file by hand does not count.
SEAL_FILE = os.path.join(settings.PRIVATE, "seal")
PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "dashboard.html")

MACHINES = tuple(m["name"] for m in settings.MACHINES if m["toggle"])
KINDS = {"look": "A look", "model": "A model", "plan": "A plan", "live": "Going live"}
MOST_OPEN = 10
TELLS = ("tell", "first", "pause", "differently")
PICTURE_RE = re.compile(r"^/api/dashboard/pictures/((?:\d{1,6}-(?:now|before)|bench)\.jpg)$")
MODEL_RE = re.compile(r"^/api/dashboard/models/([a-z0-9][a-z0-9_-]{0,60})/([A-Za-z0-9][A-Za-z0-9_-]{0,60}\.(?:jpg|png))$")
NAME_RE = re.compile(re.escape(settings.WORK) + r"/([a-z][a-z0-9]*(?:-\d+)?)")

_lock = threading.Lock()
_kept: dict = {"at": 0.0, "data": None}


def at_home(address: str) -> bool:
    try:
        ip = ipaddress.ip_address(address)
    except ValueError:
        return False
    ip = getattr(ip, "ipv4_mapped", None) or ip
    return any(ip in net for net in settings.HOME if net.version == ip.version)


def by_name(host: str | None) -> bool:
    """Was the page asked for under a name of ours?"""
    try:
        return urlsplit("//" + (host or "")).hostname in settings.NAMES
    except ValueError:
        return False


def agents_at(address: str, ours: str = "") -> str:
    """The computer behind this address if only agents work there, so that nothing pressed there counts, else "".

    `ours` is our own end of the line: whoever comes from the address we answer at sits at this computer, by whatever name.
    Another one is known by its network card or its address; the router may give it a new address any day, so the card is better."""
    try:
        ip = ipaddress.ip_address(address)
    except ValueError:
        return "an unknown computer"
    ip = getattr(ip, "ipv4_mapped", None) or ip
    if ip.is_loopback or str(ip) in settings.MACHINES[0]["addresses"] or address == ours:
        return settings.THIS if settings.MACHINES[0]["agents_only"] else ""
    kept = [m for m in settings.MACHINES[1:] if m["agents_only"]]
    named = next((m["name"] for m in kept if str(ip) in m["addresses"]), "")
    if named or not any(m["cards"] for m in kept):
        return named
    for line in _read("/proc/net/arp").decode().splitlines()[1:]:
        words = line.split()
        if len(words) > 3 and words[0] == str(ip) and words[3] != "00:00:00:00:00:00":
            return next((m["name"] for m in kept if words[3].lower() in m["cards"]), "")
    return "an unknown computer"


def _now() -> str:
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _iso(ts: float) -> str:
    return datetime.datetime.fromtimestamp(ts, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _load(path: str) -> dict:
    try:
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def _read(path: str) -> bytes:
    try:
        with open(path, "rb") as fh:
            return fh.read()
    except OSError:
        return b""


# ---- the seal ----

def _secret() -> bytes:
    try:
        with open(SEAL_FILE, "rb") as fh:
            return fh.read().strip()
    except FileNotFoundError:
        os.makedirs(os.path.dirname(SEAL_FILE), exist_ok=True)
        made = secrets.token_hex(32).encode()
        fd = os.open(SEAL_FILE, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "wb") as fh:
            fh.write(made)
        return made


def _seal(entry: dict) -> str:
    plain = json.dumps({k: v for k, v in entry.items() if k != "seal"}, sort_keys=True, ensure_ascii=False)
    return hmac.new(_secret(), plain.encode(), hashlib.sha256).hexdigest()


def _sealed(entry: dict) -> bool:
    return hmac.compare_digest(str(entry.get("seal") or "").encode("utf-8", "replace"), _seal(entry).encode())


# ---- what agents post, and the answers ----

_prints: dict = {}
_broken: list[int] = []  # numbers of the posts that could not be read, the last time


def _print_of(path: str) -> str:
    """A picture's fingerprint, worked out again only when the file is another. "" if there is none."""
    try:
        s = os.stat(path)
    except OSError:
        return ""
    known = (s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns)
    if _prints.get(path, (None,))[0] != known:
        _prints[path] = (known, hashlib.sha256(_read(path)).hexdigest())
    return _prints[path][1]


def _items() -> list[dict]:
    folder = os.path.join(DIR, "items")
    found, broken = [], []
    try:
        names = os.listdir(folder)
    except OSError:
        return []
    for name in names:
        if not re.fullmatch(r"\d{1,6}\.json", name):
            continue
        raw = _read(os.path.join(folder, name))
        try:
            item = json.loads(raw)
            number = int(name[:-5])
            shown = {
                "id": number, "ask": item.get("ask") is True, "kind": str(item.get("kind") or "look"),
                "text": str(item["text"])[:200], "who": str(item.get("who") or "?")[:40],
                "commit": str(item.get("commit") or "")[:40], "at_iso": str(item.get("at_iso") or ""),
                "withdrawn": str(item.get("withdrawn") or "")[:200],
            }
            if shown["ask"] and shown["kind"] == "live" and not re.fullmatch(r"[0-9a-f]{40}", shown["commit"]):
                raise ValueError("a branch moves on, and the Yes would move with it")
        except (ValueError, KeyError, TypeError, AttributeError):
            broken.append(int(name[:-5]))
            continue
        # A Yes is for this very item: the words, who asks, the commit and the pictures.
        mark = hashlib.sha256(json.dumps([shown[k] for k in ("id", "ask", "kind", "text", "who", "commit")]).encode())
        for which in ("before", "now"):
            picture = _print_of(os.path.join(folder, f"{number}-{which}.jpg"))
            mark.update(f"{which}:{picture};".encode())
            shown[which] = f"/api/dashboard/pictures/{number}-{which}.jpg?{picture}" if picture else None
        shown["mark"] = mark.hexdigest()
        found.append(shown)
    _broken[:] = sorted(broken)
    return sorted(found, key=lambda i: i["id"])


def _said() -> list[dict]:
    """Those this server wrote, each once and in order: a copied line does not count a second time."""
    good, last = [], 0
    for line in _read(os.path.join(DIR, "answers.jsonl")).decode("utf-8", "replace").splitlines():
        try:
            entry = json.loads(line)
            if _sealed(entry) and entry["n"] > last and entry["what"] in ("answer", "machine", "tell"):
                last = entry["n"]
                good.append(entry)
        except (ValueError, KeyError, TypeError, AttributeError):
            continue
    return good


def _write_down(what: str, entry: dict) -> None:
    """Under `_lock`. The number goes up by one each time, so an old line put back is out of order."""
    entry = {"n": max((a["n"] for a in _said()), default=0) + 1, "what": what, **entry, "at_iso": _now()}
    entry["seal"] = _seal(entry)
    path = os.path.join(DIR, "answers.jsonl")
    torn = _read(path)[-1:] not in (b"", b"\n")
    with open(path, "a", encoding="utf-8") as fh:
        fh.write(("\n" if torn else "") + json.dumps(entry, ensure_ascii=False) + "\n")


def _answers() -> list[dict]:
    return [a for a in _said() if a["what"] == "answer"]


def _counts(entry: dict) -> bool:
    return not entry.get("by") or (entry["what"] == "machine" and entry.get("free") is False)


def _with_answers() -> list[dict]:
    """Every item with its state: open, yes, no, withdrawn, or changed since it was answered."""
    items = _items()
    by_id: dict = {}
    for a in _answers():
        by_id.setdefault(a.get("id"), []).append(a)
    for item in items:
        every = by_id.get(item["id"], [])
        said = [a for a in every if _counts(a)]
        item["said"] = [{k: a.get(k) for k in ("answer", "comment", "at_iso", "from")} for a in said]
        item["uncounted"] = [{k: a.get(k) for k in ("answer", "comment", "at_iso", "by")} for a in every if not _counts(a)][-3:]
        item["state"] = "open"
        for a in said:
            if a["answer"] in ("yes", "no"):
                item["state"] = a["answer"] if a.get("mark") == item["mark"] else "changed"
            elif a["answer"] == "undo":
                item["state"] = "open"
        if item["withdrawn"] and item["state"] in ("open", "changed"):
            item["state"] = "withdrawn"
    return items


def _machines() -> dict:
    out = {name: {"free": None, "at_iso": None, "uncounted": None} for name in MACHINES}  # None: never set, free while no game runs
    for entry in _said():
        if entry["what"] == "machine" and entry.get("name") in out:
            if _counts(entry):
                out[entry["name"]] = {"free": entry.get("free") is True, "at_iso": entry["at_iso"], "uncounted": None}
            else:
                out[entry["name"]]["uncounted"] = {"by": entry["by"], "at_iso": entry["at_iso"]}
    return out


def act(what: str, body: dict, address: str, by: str) -> dict:
    """What was pressed on the page, from where, and `by` whom (agents_at). ValueError: it makes no sense."""
    came = {"from": address, "by": by}
    with _lock:
        os.makedirs(DIR, exist_ok=True)
        if what == "machine":
            name, free = body.get("name"), body.get("free")
            if name not in MACHINES or not isinstance(free, bool):
                raise ValueError("Which machine, and free or busy?")
            _write_down("machine", {"name": name, "free": free, **came})
            return {"name": name, "free": free, **came, "counts": not came["by"] or not free}
        if what == "answer":
            answer = body.get("answer")
            if answer not in ("yes", "no", "comment", "undo"):
                raise ValueError("Yes, no or a comment?")
            item = next((i for i in _with_answers() if i["id"] == body.get("id") and i["ask"]), None)
            if item is None:
                raise ValueError("That question is no longer there")
            if body.get("mark") != item["mark"]:
                raise ValueError("It has changed since you opened the page. Look again, then answer")
            if answer == "undo" and item["state"] not in ("yes", "no", "changed"):
                raise ValueError("There is no answer to take back")
            if answer != "undo" and item["state"] not in ("open", "changed"):
                raise ValueError("It is answered or withdrawn already")
            comment = str(body.get("comment") or "").strip()[:1000]
            if answer == "comment" and not comment:
                raise ValueError("There are no words in it")
            _write_down("answer", {"id": item["id"], "mark": item["mark"], "answer": answer, "comment": comment,
                                   "text": item["text"], "who": item["who"], "commit": item["commit"], **came})
            return {"id": item["id"], "answer": answer, **came, "counts": not came["by"]}
        if what == "tell":
            # To the orchestrator. It counts for order, looks, building and going live; deleting, money, security,
            # permissions and the rules the owner still says in chat.
            how, about = body.get("how"), body.get("about")
            if how not in TELLS:
                raise ValueError("Tell, this first, pause, or differently?")
            words = str(body.get("text") or "").strip()[:1000]
            if how in ("tell", "differently") and not words:
                raise ValueError("There are no words in it")
            if how != "tell" and not str(about or "").strip():
                raise ValueError("Which one?")
            _write_down("tell", {"how": how, "about": str(about or "").strip()[:200], "text": words, **came})
            return {"how": how, **came, "counts": not came["by"]}
    raise ValueError("Unknown")


def _told() -> list[dict]:
    """What the owner told the orchestrator. Sent from where agents work it is shown, and does not count."""
    out = []
    for a in _said():
        if a["what"] == "tell":
            head = {"first": "This first: ", "pause": "Pause: ", "differently": "I see it differently: "}.get(a.get("how"), "")
            text = head + " - ".join(w for w in (a.get("about"), a.get("text")) if w)
            out.append({"n": a["n"], "at_iso": a["at_iso"], "how": a.get("how"), "about": a.get("about") or None, "text": text,
                        "counts": not a.get("by"), "by": a.get("by") or None})
    return out


# ---- the board, the queue, what is live ----

def _board() -> dict:
    sections: dict = {}
    here = None
    for line in _read(os.path.join(BOARD_DIR, "BOARD.md")).decode("utf-8", "replace").splitlines():
        if line.startswith("## "):
            here = sections.setdefault(line[3:].strip(), [])
        elif here is not None and line.startswith("- ") and not line.startswith(("- Nothing right now.", "- Nothing yet")):
            claim = re.match(r"^(.*) \[(\S+), since ([^,\]]+), last heard ([^,\]]+)(?:, holds ([^\]]+))?\]$", line[2:])
            number = re.match(r"^`#(\d+)` ", line[2:])
            text = claim[1] if claim else line[2:]
            here.append({"n": int(number[1]) if number else None, "text": re.sub(r"^`#\d+` ", "", text),
                         "who": claim[2] if claim else None, "heard": claim[4] if claim else None, "latest": ""})
        elif here and line.startswith("  Latest: "):
            here[-1]["latest"] = line[10:]
    return sections


def _bus() -> dict | None:
    """The shared builds, as `scripts/desk bus` wrote them, and what was compiled since midnight (scripts/mt counts)."""
    told = _load(os.path.join(BOARD_DIR, "bus.json"))
    today, count, since = datetime.date.today().isoformat(), {"build": 0, "tests": 0}, None
    for line in _read(os.path.join(DIR, "compiles.log")).decode("utf-8", "replace").splitlines():
        words = line.split(" ")
        if len(words) == 4 and words[1] in count:
            since = since or words[0]
            if words[0].startswith(today):
                count[words[1]] += 1
    if not told and not since:
        return None
    buses = [{**{k: str(b.get(k) or "") for k in ("at", "closes", "state", "version", "verdict")},
              "parts": [{k: str(p.get(k) or "") for k in ("what", "who", "state", "where")} for p in b.get("parts") or [] if isinstance(p, dict)]}
             for b in told.get("buses") or [] if isinstance(b, dict)]
    goal = told.get("goal") if isinstance(told.get("goal"), dict) else {}
    return {"every": str(told.get("every") or ""), "buses": buses, "counts": {
        "today": {"builds": count["build"], "tests": count["tests"]},
        "since": since if since and since.startswith(today) else None,  # the counting began today: the hours before are missing
        "goal": {k: goal.get(k) if isinstance(goal.get(k), int) else most for k, most in (("builds", 50), ("tests", 100))}}}


def _command(pid: int) -> tuple[list[str], str]:
    words = _read(f"/proc/{pid}/cmdline").decode("utf-8", "replace").split("\0")
    try:
        return words, os.readlink(f"/proc/{pid}/cwd")
    except OSError:
        return words, ""


def _kin(pid: int) -> list[int]:
    """The job itself, whoever started it, and what it started: one of them says whose it is."""
    parent, children = {}, {}
    for name in os.listdir("/proc"):
        if name.isdigit():
            after = _read(f"/proc/{name}/stat").rpartition(b")")[2].split()
            if len(after) > 1:
                parent[int(name)] = int(after[1])
                children.setdefault(int(after[1]), []).append(int(name))
    below, at = [pid], 0
    while at < len(below) < 40:
        below += children.get(below[at], [])
        at += 1
    above, up = [], parent.get(pid, 1)
    while up > 1 and len(above) < 3:
        above.append(up)
        up = parent.get(up, 1)
    return below + above


def _name_of(pid: int) -> tuple[str, str]:
    """Which agent a waiting or running job belongs to, and what it is."""
    who, what = "", ""
    for one in _kin(pid):
        words, place = _command(one)
        if not what:
            what = next((say for word, say in (("deploy", "going live"), ("batch", "a full check"), ("check", "a full check"),
                                               ("speed", "a speed test"), ("photo", "pictures"), ("walk", "test walks")) if word in words), "")
        if not who:
            own = NAME_RE.findall(" ".join(words) + " " + place)
            who = own[-1] if own else ""
        if who and what:
            break
    return who or "somebody", what or "a trial or pictures"


def _queue() -> dict:
    waiting = []
    try:
        names = sorted(os.listdir(os.path.join(BOARD_DIR, ".testing.line")))
    except OSError:
        names = []
    for name in names:
        m = re.fullmatch(r"(\d)-(\d+)-(\d+)-(\d+)", name)
        if not m or not os.path.exists(f"/proc/{m[4]}"):
            continue
        who, what = _name_of(int(m[4]))
        waiting.append({"who": who, "what": what, "since": _iso(os.stat(os.path.join(BOARD_DIR, ".testing.line", name)).st_mtime)})
    return {"running": _holder(".testing"), "building": _holder(".compiling"), "waiting": waiting}


def _holder(lock: str) -> dict | None:
    """Whoever has the lock now. The one that took it is often gone, and those it started go on holding it."""
    path = os.path.realpath(os.path.join(BOARD_DIR, lock))
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            for fd in os.listdir(f"/proc/{name}/fd"):
                if os.readlink(f"/proc/{name}/fd/{fd}") == path and b"\nlock:" in _read(f"/proc/{name}/fdinfo/{fd}"):
                    who, what = _name_of(int(name))
                    return {"who": who, "what": what}
        except OSError:
            continue  # gone meanwhile, or not ours to look at
    return None


def _live(root: str) -> dict:
    try:
        said = subprocess.run(["git", "-C", root, "log", "-1", "--format=%h%x00%cI"], capture_output=True, text=True, timeout=5).stdout.strip()
        commit, when = said.split("\0")
    except (OSError, ValueError, subprocess.SubprocessError):
        commit, when = "", ""
    version = _load(os.path.join(root, "dist", "desktop", "version.json"))
    try:
        released = _iso(os.stat(os.path.join(root, "dist", "desktop", "version.json")).st_mtime)
    except OSError:
        released = None
    number = str(version.get("version") or "")
    speed = re.search(rb"^average.*\(\d+ and (\d+) frames", _read(os.path.join(CHECKED_DIR, number, "speed.txt")), re.M) if re.fullmatch(r"[0-9a-f]+", number) else None
    return {"commit": commit, "changed_iso": when, "what": str(version.get("what") or ""), "version": number,
            "released_iso": released, "fps": int(speed[1]) if speed else None}


def _bench() -> dict:
    """What is being made right now, and its newest picture: `scripts/dash bench`."""
    told = _load(os.path.join(DIR, "bench.json"))
    try:
        when = os.stat(os.path.join(DIR, "bench.jpg")).st_mtime_ns
    except OSError:
        when = None
    state = told.get("state") if told.get("state") in ("working", "waiting", "stopped") else "stopped"
    heat = told.get("temperature")
    return {"name": str(told.get("name") or "")[:80], "step": str(told.get("step") or "")[:160], "state": state, "on": str(told.get("on") or "")[:30],
            "temperature": heat if isinstance(heat, (int, float)) and not isinstance(heat, bool) else None,
            "at_iso": str(told.get("at_iso") or "") or None, "picture": f"/api/dashboard/pictures/bench.jpg?{when}" if when else None}


def _models() -> list[dict]:
    """Every finished model, newest first, out of what its maker wrote: "# Name", "N triangles", "Goes: ...", "State: ..."."""
    found = []
    try:
        names = os.listdir(MODELS_DIR)
    except OSError:
        return []
    for name in names:
        done = os.path.join(MODELS_DIR, name, "done")
        words = _read(os.path.join(done, "README.md")).decode("utf-8", "replace")
        if not words or not MODEL_RE.match(f"/api/dashboard/models/{name}/x.jpg"):
            continue
        files = sorted(os.listdir(done))
        shots = [f for f in files if MODEL_RE.match(f"/api/dashboard/models/{name}/{f}")][:6]
        # When it was finished: the model itself, for the README changes with its state.
        when = [os.stat(os.path.join(done, f)).st_mtime for f in files if f.endswith(".glb")] or [os.stat(done).st_mtime]
        title, size, goes, state = (re.search(r, words, re.M) for r in (r"^# (.+)$", r"(\d[\d,.]*) triangles", r"\bGoes: (.+?)(?:\.(?:\s|$)|$)", r"^State: (.+?)\.?\s*$"))
        said = state[1].strip().lower() if state else STATES[0]
        found.append({"id": name, "name": title[1][:80] if title else name, "triangles": size[1] if size else None,
                      "goes": goes[1][:300] if goes else "", "state": said if said in STATES else STATES[0], "at_iso": _iso(max(when)),
                      "pictures": [f"/api/dashboard/models/{name}/{f}?{_print_of(os.path.join(done, f))}" for f in shots]})
    return sorted(found, key=lambda m: (m["at_iso"], m["id"]), reverse=True)


def _models_or_none() -> list[dict]:
    try:
        return _models()
    except OSError:
        return []  # a folder changed under our hands: there again in five seconds


def everything(root: str, notes: list[dict]) -> dict:
    with _lock:
        if _kept["data"] is None or time.monotonic() - _kept["at"] > 2:
            board = _board()
            data = {
                "shelf": board.get("Shelf"),
                "agents": board.get("Doing now", []),
                "queue": _queue(),
                "live": _live(root),
                "done": board.get("Done", [])[:6],
                "next": board.get("Next", [])[:8],
                "owner": board.get("Needs the owner", []),
                "bus": _bus(),
            }
            _kept.update(at=time.monotonic(), data=data)
        # What is asked, answered and allowed is never from memory.
        items = _with_answers()
        asked = [i for i in items if i["ask"]]
        data = {
            **_kept["data"],
            "machines": _machines(),
            "needs": [i for i in asked if i["state"] in ("open", "changed")][:MOST_OPEN],
            "history": sorted((i for i in asked if i["said"]), key=lambda i: i["said"][-1]["at_iso"], reverse=True)[:40],
            "broken": list(_broken),
            "bench": _bench(),
            "models": _models_or_none(),
            "pictures": [i for i in reversed(items) if not i["ask"] and not i["withdrawn"]][:12],
        }
    mine = [{k: n.get(k) for k in ("id", "text", "area", "near", "left_iso", "done", "replies", "picture", "signed")} for n in reversed(notes)]
    # Outside the lock, and never waited for: a thread of its own gathers it.
    try:
        seen = pulse.now(_board, _told) if pulse else None
    except Exception as exc:  # noqa: BLE001
        print(f"<4>pulse gave nothing: {type(exc).__name__}: {exc}", flush=True)
        seen = None
    whole = {**data, "notes": mine, "pulse": {k: v for k, v in seen.items() if k != "at_iso"} if seen else None}
    whole["rev"] = hashlib.sha256(json.dumps(whole, sort_keys=True).encode()).hexdigest()[:16]
    if seen:  # not part of rev: it alone changes every five seconds
        whole["pulse"]["at_iso"] = seen["at_iso"]
    return whole


def picture(path: str, asked: str) -> bytes | None:
    """A picture, only as the very one its address names: never another under the same number."""
    of_model = MODEL_RE.match(path)
    if of_model:
        data = _read(os.path.join(MODELS_DIR, of_model[1], "done", of_model[2]))
        return data if data and hashlib.sha256(data).hexdigest() == asked else None
    m = PICTURE_RE.match(path)
    if not m:
        return None
    if m[1] == "bench.jpg":
        return _read(os.path.join(DIR, m[1])) or None
    data = _read(os.path.join(DIR, "items", m[1]))
    return data if data and hashlib.sha256(data).hexdigest() == asked else None
