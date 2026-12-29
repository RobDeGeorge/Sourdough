"""The owner's looking glass: who works on what, on which computer, and what just happened.

`dashboard.py` puts `now()` under "pulse". A thread of its own gathers it: this computer every 5 seconds, others every 25,
the graphics card every 30, and only while somebody has the page open. Nobody ever waits for it.
It only reads. What is not known is None, never a guess. Conversations are never opened: of a Claude session
only its number, its folder and "busy" or "idle" are looked at. Whatever leaves here goes through `plain`,
which takes out addresses, paths and long keys.
"""
import datetime
import json
import os
import re
import shlex
import subprocess
import threading
import time

import settings

HOME = os.path.expanduser("~")
GAME, WORK, BOARD = settings.ROOT, settings.WORK, settings.DATA
NOTES = os.path.join(BOARD, "notes")
DAYS = os.path.join(BOARD, "dashboard", "days.json")  # one line a day, if somebody counts
DESK = os.path.join(BOARD, "desk.jsonl")  # written by scripts/desk
PREVIEW = os.path.join(settings.PREVIEW, "dist", "desktop", "version.json")
SESSIONS = os.path.join(HOME, ".claude", "sessions")
KEPT = os.path.join(settings.PRIVATE, "pulse.json")

ROLES = {a["name"]: a["role"] for a in settings.AGENTS}
NAMED = {called: a["name"] for a in settings.AGENTS for called in a["sessions"]}  # what a session is called -> whose it is
# One that has no session of its own: it is started for a single job, by this command, and nothing else is known of it.
CALLED = {a["command"]: a["name"] for a in settings.AGENTS if a["command"]}
THIS, AFAR = settings.THIS, {m["name"]: m for m in settings.MACHINES[1:]}
DOES = {m["name"]: m["does"] for m in settings.MACHINES}
SENDS = {command: m["name"] for m in settings.MACHINES for command in m["commands"]}  # scripts/<command> works on that computer
THIS_EVERY, AFAR_EVERY, CARD_EVERY, UNSEEN_EVERY = 5, 25, 30, 30
WATCHED = 120  # so long after the last look the page counts as open
FRESH = 6 * 3600  # a claim or a review older than this is no longer what somebody is doing
STALE = 90  # so old, what another computer said counts no more
TICK = os.sysconf("SC_CLK_TCK")

_lock = threading.Lock()
_wake = threading.Event()
_state: dict = {"asked": 0.0, "running": False, "data": None}
_afar: dict = {}
_card: dict = {"at": 0.0, "percent": None}
_owner_of: dict = {}  # a session, as "pid-start" -> the agent it was seen to be
_busy: dict = {"day": "", "whole": False, "at": 0.0, "seconds": {}}
_files: dict = {}
_told: dict = {}


def _say(level: int, words: str) -> None:
    """Once, not every five seconds."""
    if _told.get(words, 0) < time.monotonic() - 3600:
        _told[words] = time.monotonic()
        print(f"<{level}>pulse: {words}", flush=True)


# ---- small things ----

def _read(path: str) -> str:
    try:
        with open(path, "rb") as fh:
            return fh.read().decode("utf-8", "replace")
    except OSError:
        return ""


def _json(path: str):
    try:
        return json.loads(_read(path))
    except ValueError:
        return None


def _iso(ts: float | None) -> str | None:
    return datetime.datetime.fromtimestamp(ts).astimezone().isoformat(timespec="seconds") if ts else None


def _stamp(text) -> float | None:
    try:
        return datetime.datetime.fromisoformat(str(text)).timestamp()
    except ValueError:
        return None


def _when_changed(path: str, make, *more):
    """`make(path)`, done again only when the file (or folder) is another."""
    known = []
    for one in (path, *more):
        try:
            s = os.stat(one)
            known.append((s.st_ino, s.st_size, s.st_mtime_ns))
        except OSError:
            known.append(None)
    if _files.get((path, make), (0,))[0] != known:
        _files[(path, make)] = (known, make(path))
    return _files[(path, make)][1]


def plain(text, most: int = 600) -> str:
    text = " ".join(str(text or "").split())
    text = re.sub(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "(address)", text)
    text = re.sub(r"\b(?:\d{1,3}\.){3}\d{1,3}(?::\d+)?\b", "(address)", text)
    text = re.sub(r"\b[\w./-]*(?:token|secret|passw\w*|api[_-]?key)\w*\s*[=:]\s*\S+", "(left out)", text, flags=re.I)
    text = re.sub(r"\bsk-[\w-]{8,}|\b[0-9a-fA-F]{32,}\b|\b[A-Za-z0-9+/_]{48,}={0,2}", "(left out)", text)
    text = re.sub(r"(?<![\w/])(?:~|/home|/tmp|/run|/srv|\.tmp)/[^\s,;)]*[^\s,;).:]", "(file)", text)
    return text if len(text) <= most else text[:most].rsplit(" ", 1)[0] + " …"


def title(text, most: int = 90) -> str:
    """The first thing it says, for a card."""
    text = re.sub(r"^(?:note \d+[^:]{0,20}|Model|Plan)\s*:\s*", "", plain(text), flags=re.I)
    head = re.split(r"(?<=[^\d])[.:;(]\s|\s\(|, (?=near|from|with|of)", text, maxsplit=1)[0]
    head = text if len(head) < 24 else head  # "Note 25" alone says nothing
    head = head if len(head) <= most else head[:most].rsplit(" ", 1)[0] + " …"
    return head[:1].upper() + head[1:]


# ---- what runs on this computer ----

def _processes() -> dict:
    """pid -> parent, start in ticks, words. The words are read only for processes not seen before."""
    before, found = _files.get("processes", {}), {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        after = _read(f"/proc/{name}/stat").rpartition(")")[2].split()
        if len(after) < 20:
            continue
        pid, parent, start = int(name), int(after[1]), int(after[19])
        old = before.get(pid)
        # A shell that becomes the program it was started for keeps its number: so the young are read again.
        if old and old["start"] == start and old["settled"]:
            found[pid] = {**old, "parent": parent}
        else:
            words = _read(f"/proc/{name}/cmdline").split("\0")[:60] if parent != 2 else []
            age = float(_read("/proc/uptime").split()[0] or 0) - start / TICK
            found[pid] = {"parent": parent, "start": start, "words": [w[:300] for w in words], "settled": age > 20}
    _files["processes"] = found
    return found


def _boot() -> float:
    m = re.search(r"^btime (\d+)", _read("/proc/stat"), re.M)
    return float(m[1]) if m else 0.0


def _above(pid: int, processes: dict) -> list[int]:
    line = []
    while pid in processes and pid > 1 and len(line) < 40:
        line.append(pid)
        pid = processes[pid]["parent"]
    return line


def _as(words: list[str]) -> str:
    for a, b in zip(words, words[1:]):
        if a == "--as" and b in ROLES:
            return b
    return ""


def _folder_of(pid: int) -> str | None:
    """<work>/builder-1-lamps is builder-1's; the longest name that fits."""
    try:
        m = re.match(re.escape(WORK) + r"/([a-z0-9-]+)", os.readlink(f"/proc/{pid}/cwd"))
    except OSError:
        return None
    return max((w for w in ROLES if m and (m[1] + "-").startswith(w + "-")), key=len, default=None)


def _sessions(processes: dict) -> dict:
    """pid -> who, busy, since. A file whose process is gone, or is another by now, is left aside."""
    found = {}
    try:
        names = [n for n in os.listdir(SESSIONS) if re.fullmatch(r"\d+\.json", n)]
    except OSError:
        return {}
    for name in names:
        told = _when_changed(os.path.join(SESSIONS, name), _json)
        pid = int(name[:-5])
        if not isinstance(told, dict) or pid not in processes or str(told.get("procStart")) != str(processes[pid]["start"]):
            continue
        since = told.get("statusUpdatedAt")
        found[pid] = {"key": f"{pid}-{processes[pid]['start']}", "name": str(told.get("name") or ""), "status": str(told.get("status") or ""),
                      "since": since / 1000 if isinstance(since, (int, float)) else None}
    # Who is it? What it starts says so: "--as builder-1". Kept, for most of the time nothing of the kind runs.
    learnt = False
    for pid, process in processes.items():
        who = _as(process["words"])
        session = next((p for p in _above(pid, processes) if p in found), None) if who else None
        if session and _owner_of.get(found[session]["key"]) != who:
            # One name, one session: the newest to use it.
            for key in [k for k, v in _owner_of.items() if v == who]:
                del _owner_of[key]
            _owner_of[found[session]["key"]] = who
            learnt = True
    # Else by the name the owner gave it, or by the folder something of it runs in: that is its namesake's.
    # Only a name that no living session has, and only if a single one is left to choose.
    def taken() -> set:
        return {_owner_of[one["key"]] for one in found.values() if one["key"] in _owner_of}
    for one in found.values():
        who = NAMED.get(one["name"])
        if who and one["key"] not in _owner_of and who not in taken():
            _owner_of[one["key"]] = who
            learnt = True
    if any(one["key"] not in _owner_of for one in found.values()):
        folders = {}
        for pid in processes:
            session = next((p for p in _above(pid, processes) if p in found), None)
            if session and found[session]["key"] not in _owner_of and (who := _folder_of(pid)):
                folders.setdefault(found[session]["key"], set()).add(who)
        for key, names in folders.items():
            left = names - taken()
            if len(left) == 1:
                _owner_of[key] = left.pop()
                learnt = True
    for one in found.values():
        one["who"] = _owner_of.get(one["key"])
    if learnt:
        _keep()
    return found


BY_CALL = "at work: "
SAYS = {"deploy": "going live", "back": "putting the last version back", "batch": "full check", "check": "full check", "check-here": "full check",
        "quick": "unit tests", "test": "test walks", "speed": "measuring speed", "photo": "pictures", "walk": "test walk", "compile": "building",
        "build": "building", "land": "baking the land", "export": "getting a scene ready", "turn": "a trial of its own", "spare": "work on the side"}


def _job_of(words: list[str]) -> tuple[str, str] | None:
    """(computer, what it does) if this process is one of our tools at work."""
    for i, word in enumerate(words[:3]):
        tool, rest = os.path.basename(word), [w for w in words[i + 1:] if w]
        if " " in word:
            return None
        if tool in SENDS and "scripts" in word:
            order = next((w for w in rest if not w.startswith("-")), "")
            if order not in SAYS:
                return None
            what, after = SAYS[order], [w for w in rest[rest.index(order) + 1:] if not w.startswith("-")]
            if order == "photo" and len(after) > 1 and re.fullmatch(r"[\w-]{1,40}", after[1]):
                what += f": {after[1].replace('_', ' ').replace('-', ' ')}"
            return SENDS[tool], what
        if tool in CALLED:  # only with a job given to it; a window of the owner's own is not looked at further
            return (THIS, BY_CALL + CALLED[tool]) if "-p" in words else None
    return None


def _locks() -> tuple[dict, set]:
    """Who holds which lock file, by inode, and who waits for one. Read from the kernel's own list, never tried."""
    holds, waits = {}, set()
    for line in _read("/proc/locks").splitlines():
        words = line.split()
        if "->" in words:
            words.remove("->")
            if len(words) > 4:
                waits.add(int(words[4]))
        elif len(words) > 5:
            holds.setdefault(int(words[4]), set()).add(int(words[5].rpartition(":")[2]))
    return holds, waits


def _inodes(folder: str, pattern: str) -> set:
    found = set()
    try:
        for entry in os.scandir(folder):
            if re.fullmatch(pattern, entry.name):
                found.add(entry.inode())
    except OSError:
        pass
    return found


def _in_line() -> set:
    """The numbers of those who stand in one of this computer's lines."""
    found = set()
    for line in (".testing.line", ".compiling.line"):
        try:
            found |= {int(m[1]) for m in (re.search(r"-(\d+)$", n) for n in os.listdir(os.path.join(BOARD, line))) if m}
        except OSError:
            pass
    return found


def _jobs(processes: dict, sessions: dict) -> list[dict]:
    children: dict = {}
    for pid, process in processes.items():
        children.setdefault(process["parent"], []).append(pid)
    jobs = {pid: job for pid, process in processes.items() if (job := _job_of(process["words"]))}
    (holds, waits), line, boot, found = _locks(), _in_line(), _boot(), []
    # A place on another computer is a lock on `.<name>-build-1.lock` or `.<name>-game-1.lock` in the work folder.
    places = {name: _inodes(WORK, rf"\.{re.escape(name)}-(?:build|game)-\d+\.lock") for name in AFAR}
    for pid, (machine, what) in jobs.items():
        above = _above(pid, processes)
        below, at = [pid], 0
        while at < len(below) < 400:
            below += children.get(below[at], [])
            at += 1
        # The outermost here, the innermost elsewhere: a job here may hand its work on.
        if any(jobs[p][0] == machine for p in above[1:] if p in jobs):
            continue
        if machine == THIS and any(jobs[p][0] != THIS for p in below[1:] if p in jobs):
            continue
        session = next((sessions[p] for p in above if p in sessions), None)
        who = (session or {}).get("who") or _as(processes[pid]["words"])
        if what.startswith(BY_CALL):
            who, what = what[len(BY_CALL):], "thinking and writing"
        if not who:
            who = _folder_of(pid)
        if machine == THIS:
            waiting = any(p in line for p in below)
        else:  # it takes a place there before it does anything; without one it stands in line
            waiting = not any(holds.get(p, set()) & places[machine] for p in below) and bool(places[machine])
        found.append({"machine": machine, "what": what, "who": who, "since_iso": _iso(boot + processes[pid]["start"] / TICK), "waiting": waiting})
    return sorted(found, key=lambda j: (j["waiting"], j["since_iso"] or ""))


# ---- the computers ----

def _number(text, whole: bool = False):
    try:
        value = float(text)
    except (TypeError, ValueError):
        return None
    return int(round(value)) if whole else round(value, 1)


def _memory(text: str) -> tuple:
    kb = dict(re.findall(r"^(MemTotal|MemAvailable):\s+(\d+)", text, re.M))
    if len(kb) < 2:
        return None, None
    total, free = int(kb["MemTotal"]) / 1048576, int(kb["MemAvailable"]) / 1048576
    return round(total - free, 1), round(total, 1)


def _heat(pairs) -> int | None:
    """Of the processor: AMD's or Intel's own sensor."""
    for name, value in pairs:
        if name in ("k10temp", "coretemp") and _number(value) is not None:
            return int(round(float(value) / 1000))
    return None


def _here() -> dict:
    if time.monotonic() - _card["at"] > CARD_EVERY:
        _card.update(at=time.monotonic(), percent=None)
        try:
            said = subprocess.run(["nvidia-smi", "--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=4)
            _card["percent"] = _number(said.stdout.strip().split("\n")[0], True)
        except (OSError, subprocess.SubprocessError):
            pass
    used, total = _memory(_read("/proc/meminfo"))
    sensors = []
    try:
        for name in sorted(os.listdir("/sys/class/hwmon")):
            sensors.append((_read(f"/sys/class/hwmon/{name}/name").strip(), _read(f"/sys/class/hwmon/{name}/temp1_input").strip()))
    except OSError:
        pass
    try:
        disk = os.statvfs(WORK if os.path.isdir(WORK) else GAME)
        free = int(disk.f_bavail * disk.f_frsize / 1e9)
    except OSError:
        free = None
    return {"on": True, "load": _number((_read("/proc/loadavg").split() or [None])[0]), "cores": os.cpu_count(), "memory_used_gb": used,
            "memory_gb": total, "card_percent": _card["percent"], "temperature": _heat(sensors), "disk_free_gb": free}


# It only reads. Where the settings name a "user", it says nothing under any other name and ends.
ASK = r"""echo "load $(cut -d' ' -f1 /proc/loadavg)"; echo "cores $(nproc)"; grep -E '^Mem(Total|Available):' /proc/meminfo
echo "disk $(df --output=avail -B1 "$HOME" | tail -1)"
for d in /sys/class/hwmon/hwmon*; do echo "sensor $(cat $d/name) $(cat $d/temp1_input 2>/dev/null)"; done
c=$(timeout 2 nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits 2>/dev/null | head -1)
[ -n "$c" ] || c=$(cat /sys/class/drm/card*/device/gpu_busy_percent 2>/dev/null | sort -n | tail -1)
echo "card $c"; echo whole"""
UNKNOWN = {"on": None, "load": None, "cores": None, "memory_used_gb": None, "memory_gb": None, "card_percent": None, "temperature": None, "disk_free_gb": None}


def _ask(name: str) -> None:
    """One call, seven seconds at most. The line stays open for the next one, so nobody logs in every time."""
    room, user = os.path.join(settings.PRIVATE, "ssh"), AFAR[name]["user"]
    first = f'[ "$(whoami)" = {shlex.quote(user)} ] || exit 77\n' if user else ""
    try:
        os.makedirs(room, mode=0o700, exist_ok=True)
        said = subprocess.run(["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=2",
                               "-o", "ControlMaster=auto", "-o", f"ControlPath={room}/%C", "-o", "ControlPersist=60", "--", AFAR[name]["ssh"], first + ASK],
                              stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, timeout=7)
        code, text = said.returncode, said.stdout
    except subprocess.TimeoutExpired:
        code, text = 255, ""
    except OSError:
        code, text = -1, ""
    if code == 77:
        _say(4, f"on {name} we are not {user}: it is not looked at")
    if code == 255:
        found = {**UNKNOWN, "on": False}  # off, asleep, or out of reach
    elif code or not text.rstrip().endswith("whole"):
        found = dict(UNKNOWN)
    else:
        said = dict(re.findall(r"^(load|cores|disk|card) (\S+)", text, re.M))
        used, total = _memory(text)
        disk = _number(said.get("disk"))
        found = {"on": True, "load": _number(said.get("load")), "cores": _number(said.get("cores"), True), "memory_used_gb": used, "memory_gb": total,
                 "card_percent": _number(said.get("card"), True), "temperature": _heat(re.findall(r"^sensor (\S+) (\d+)", text, re.M)),
                 "disk_free_gb": int(disk / 1e9) if disk is not None else None}
    _afar[name].update(found=found, at=time.monotonic(), busy=False)


def _afar_now() -> dict:
    out = {}
    for name in AFAR:
        if not AFAR[name]["ssh"]:
            out[name] = dict(UNKNOWN)
            continue
        kept = _afar.setdefault(name, {"found": None, "at": -1e9, "begun": -1e9, "busy": False})
        if not kept["busy"] and time.monotonic() - kept["begun"] > AFAR_EVERY:
            kept.update(busy=True, begun=time.monotonic())
            threading.Thread(target=_ask, args=(name,), daemon=True).start()
        fresh = kept["found"] and time.monotonic() - kept["at"] < STALE
        out[name] = dict(kept["found"]) if fresh else dict(UNKNOWN)
    return out


# ---- the board, and what happened ----

LINE = re.compile(r"^(?:#(\d+) )?(\S+?) (starts|done|releases|takes over from|adds to|strikes from)\b ?([^:]*?): (.*)$|^#(\d+) (\S+?): (.*)$")


def _board_log(_path: str) -> list[dict]:
    said = subprocess.run(["git", "-C", BOARD, "log", "-400", "--format=%ct%x09%s"], capture_output=True, text=True, timeout=10).stdout
    found = []
    for line in said.splitlines():
        when, _, words = line.partition("\t")
        m = LINE.match(words)
        if not m:
            continue
        if m[7]:
            n, who, kind, where, text = m[6], m[7], "note", "", m[8]
        else:
            n, who, where, text = m[1], m[2], m[4].lower(), m[5]
            kind = {"starts": "start", "done": "done", "releases": "rest", "takes over from": "start"}.get(m[3], "list")
            if m[3] == "strikes from":
                text = f"Off the {where}: {text}" if where == "shelf" else f"Off the list: {text}"
        if kind == "note" and re.match(r"rests?\b", text, re.I):
            kind = "rest"
        found.append({"at": float(when), "who": who, "kind": kind, "n": int(n) if n else None, "where": where, "text": plain(text)})
    return found


def _log() -> list[dict]:
    return _when_changed(os.path.join(BOARD, ".git", "logs", "HEAD"), _board_log)


def _deploys(_path: str) -> list[dict]:
    """What went live and when, from the main folder's own diary."""
    said = subprocess.run(["git", "-C", GAME, "log", "-g", "-60", "--date=unix", "--format=%gd%x09%gs%x09%H", "main"], capture_output=True, text=True, timeout=10).stdout
    found, version = [], _json(os.path.join(GAME, "dist", "desktop", "version.json")) or {}
    try:
        released = os.stat(os.path.join(GAME, "dist", "desktop", "version.json")).st_mtime
    except OSError:
        released = 0
    for line in said.splitlines():
        where, how, commit = (line.split("\t") + ["", ""])[:3]
        m = re.search(r"\{(\d+)", where)
        if m and how.startswith("merge "):
            found.append({"at": float(m[1]), "commit": commit, "text": None})
    # The sentence of the game's own release belongs to the merge that went with it.
    near = min(found, key=lambda d: abs(d["at"] - released), default=None)
    if near and released and abs(near["at"] - released) < 900:
        near["text"] = plain(version.get("what"), 200) or None
        near["game"] = True
    return found


def _live() -> list[dict]:
    return _when_changed(os.path.join(GAME, ".git", "logs", "refs", "heads", "main"), _deploys, os.path.join(GAME, "dist", "desktop", "version.json"))


def _reviews(folder: str) -> list[dict]:
    """The files are called after the whole commit; in each, a line per verdict: who, ok or no, what was seen."""
    found = []
    try:
        entries = list(os.scandir(folder))
    except OSError:
        return []
    for entry in entries:
        if not re.fullmatch(r"[0-9a-f]{40}", entry.name):
            continue
        for line in _read(entry.path).splitlines():
            m = re.match(r"(\S+) (ok|no)\b ?(.*)", line)
            if m:
                found.append({"at": entry.stat().st_mtime, "commit": entry.name, "who": m[1], "ok": m[2] == "ok",
                              "text": plain(re.sub(r"^[0-9a-f]{7,40}\s*:\s*", "", m[3]), 300)})
    return found


def _checked() -> list[dict]:
    return _when_changed(os.path.join(WORK, ".reviews"), _reviews)


def _desk(_path: str) -> list[dict]:
    found = []
    for line in _read(DESK).splitlines():
        try:
            entry = json.loads(line)
            if entry["do"] in ("now", "next", "decide", "hand", "state", "slip", "told") and _stamp(entry["at_iso"]):
                found.append(entry)
        except (ValueError, KeyError, TypeError):
            continue
    return found


def orchestrator(told: list[dict] | None = None) -> dict:
    """What the orchestrator writes with scripts/desk, and what the owner told it on the page."""
    now, coming, decisions, handed, slips, states = None, [], [], {}, [], {}
    for e in _when_changed(DESK, _desk):
        if e["do"] == "now":
            now = {"text": plain(e.get("what"), 300), "at_iso": e["at_iso"]}
        elif e["do"] == "next":
            coming = [{"what": plain(i.get("what"), 200), "who": i.get("who")} for i in e.get("list") or [] if isinstance(i, dict)]
        elif e["do"] == "decide":
            decisions.append({"n": e.get("n"), "at_iso": e["at_iso"], "what": plain(e.get("what"), 300), "why": plain(e.get("why"), 400),
                              "by": e.get("by") if e.get("by") in ("owner", "rule", "own") else None, "who": e.get("who")})
        elif e["do"] == "hand":
            handed[e.get("n")] = {"n": e.get("n"), "at_iso": e["at_iso"], "to": e.get("to"), "what": plain(e.get("what"), 300), "state": "given",
                                  "changed_iso": e["at_iso"]}
        elif e["do"] == "state" and e.get("n") in handed and e.get("state") in ("taken", "done"):
            handed[e["n"]].update(state=e["state"], changed_iso=e["at_iso"])
        elif e["do"] == "slip":
            slips.append({"at_iso": e["at_iso"], "what": plain(e.get("what"), 400)})
        elif e["do"] == "told" and e.get("state") in ("read", "done"):
            states[e.get("n")] = e["state"]
    return {"now": now["text"] if now else None, "now_iso": now["at_iso"] if now else None, "next": coming,
            "decisions": decisions[::-1][:40], "handed": list(handed.values())[::-1][:40], "slips": slips[::-1][:20],
            "rules": _when_changed(os.path.join(GAME, "AGENTS.md"), _rules),
            "told": [{**t, "state": states.get(t["n"], "sent")} for t in (told or [])][::-1][:40]}


def _rules(path: str) -> list[dict]:
    """The owner's own page of rules, word for word, under its headings."""
    part = re.search(r"^## The owner's working rules[^\n]*\n(.*?)(?=^## )", _read(path), re.M | re.S)
    found, head = [], ""
    for line in part[1].splitlines() if part else []:
        if m := re.match(r"\*\*(.+?)\*\*$", line.strip()):
            head = m[1]
        elif m := re.match(r"- (?:(\d+)\. )?(.+)", line):
            found.append({"title": head, "n": int(m[1]) if m[1] else None, "text": plain(m[2])})
    return found


def _made_by() -> dict:
    return {e["n"]: e["who"] for e in reversed(_log()) if e["kind"] == "list" and e["where"] == "shelf" and e["n"]}


def _heads(_path: str) -> dict:
    said = subprocess.run(["git", "-C", GAME, "for-each-ref", "--format=%(refname:short) %(objectname)", "refs/heads/work"], capture_output=True, text=True, timeout=10).stdout
    return dict(line.split(" ", 1) for line in said.splitlines() if " " in line)


def _branches(make):
    """Asked of git once in half a minute, not at every look."""
    kept = _files.get(("branches", make))
    if not kept or time.monotonic() - kept[0] > 30:
        kept = _files[("branches", make)] = (time.monotonic(), make(""))
    return kept[1]


def _merged(_path: str) -> set:
    said = subprocess.run(["git", "-C", GAME, "for-each-ref", "--merged", "main", "--format=%(refname:short)", "refs/heads/work"], capture_output=True, text=True, timeout=10).stdout
    return set(said.split())


def _pipeline(board: dict, jobs: list[dict]) -> list[dict]:
    """Only what is written somewhere: the shelf, a claimed task, a verdict on its newest commit, an offer, a release."""
    found, by = [], _made_by()
    for item in board.get("Shelf") or []:
        if re.match(r"Model\b", item["text"]):
            found.append({"title": title(item["text"]), "stage": "made", "who": by.get(item["n"]), "n": item["n"], "at_iso": None})
    heads = _branches(_heads)
    ok = {r["commit"] for r in _checked() if r["ok"]}
    checking = {j["who"] for j in jobs if j["what"] == "full check"}
    for item in board.get("Doing now") or []:
        # The coordinator builds nothing, and a claim not heard of for hours is not being built.
        if item["who"] in (None, "", settings.ORCHESTRATOR) or re.match(r"rests?\b", item["latest"], re.I) or (_stamp(item["heard"]) or 0) < time.time() - FRESH:
            continue
        branches = re.findall(r"\bwork/[a-z0-9][a-z0-9-]*", item["latest"] + " " + item["text"])
        passed = any(heads.get(b) in ok for b in branches[:1])
        found.append({"title": title(item["text"]), "stage": "checking" if passed or (item["who"] in checking and branches) else "building",
                      "who": item["who"], "n": item["n"], "at_iso": _iso(_stamp(item["heard"]))})
    offer = _when_changed(PREVIEW, _json)
    if isinstance(offer, dict) and offer.get("version"):
        when = _stamp(offer.get("when"))
        found.append({"title": title(offer.get("what"), 140) or "Test version" + (time.strftime(" of %H:%M, %d %B", time.localtime(when)) if when else ""),
                      "stage": "test", "who": offer.get("who") if offer.get("who") in ROLES else None, "n": None, "at_iso": _iso(when)})
    # "Done" on the board can be a decision or a tool. Live is only what has a branch, and that is in the live game.
    since, merged, branches = time.time() - 86400, _branches(_merged), {}
    for e in _log():
        if e["n"]:
            branches.setdefault(e["n"], set()).update(re.findall(r"\bwork/[a-z0-9][a-z0-9-]*", e["text"]))
    for e in _log():
        if e["kind"] == "done" and e["at"] > since and not re.match(r"settled|given up", e["text"], re.I) and branches.get(e["n"], set()) & merged:
            found.append({"title": title(e["text"]), "stage": "live", "who": e["who"], "n": e["n"], "at_iso": _iso(e["at"])})
    return found


def _notes_left(folder: str) -> list[dict]:
    found = []
    try:
        names = [n for n in os.listdir(folder) if re.fullmatch(r"\d+\.json", n)]
    except OSError:
        return []
    for name in sorted(names, key=lambda n: int(n[:-5]))[-30:]:
        note = _json(os.path.join(folder, name))
        if isinstance(note, dict) and (when := _stamp(note.get("left_iso"))):
            found.append({"at": when, "who": "owner" if note.get("signed") else None, "kind": "asked", "n": None, "text": f"Note {name[:-5]}: {plain(note.get('text'), 300)}"})
    return found


def _activity(told: list[dict]) -> list[dict]:
    events = [{k: e[k] for k in ("at", "who", "kind", "n", "text")} for e in _log()[:150]]
    events += [{"at": d["at"], "who": None, "kind": "live", "n": None, "text": f"The game has a new version: {d['text']}" if d["text"] else "A new version is out"}
               for d in _live() if d.get("game")]
    names = {commit: branch for branch, commit in _branches(_heads).items()}
    for r in _checked():
        what = names.get(r["commit"], "").removeprefix("work/")
        events.append({"at": r["at"], "who": r["who"], "kind": "review", "n": None, "text": ("Looked at and good" if r["ok"] else "Looked at, not yet good") + (f" ({what})" if what else "") + f": {r['text']}"})
    events += _when_changed(NOTES, _notes_left)
    for e in _when_changed(DESK, _desk):
        words = {"decide": ("decision", f"Decided: {e.get('what')}"), "hand": ("handed", f"To {e.get('to')}: {e.get('what')}"), "slip": ("slip", f"Went wrong: {e.get('what')}")}.get(e["do"])
        if words:
            events.append({"at": _stamp(e["at_iso"]), "who": settings.ORCHESTRATOR or None, "kind": words[0], "n": None, "text": plain(words[1])})
    events += [{"at": _stamp(t["at_iso"]) or 0, "who": "owner", "kind": "told", "n": None, "text": plain(t["text"], 300)} for t in told if t["counts"]]
    events.sort(key=lambda e: e["at"], reverse=True)
    return [{"at_iso": _iso(e["at"]), **{k: v for k, v in e.items() if k != "at"}} for e in events[:120]]


def _number_or_words(value, deep: int = 2):
    """What is added later goes through as it is, only never an address or a path."""
    if isinstance(value, dict) and deep:
        return {plain(k, 40): _number_or_words(v, deep - 1) for k, v in list(value.items())[:20]}
    return plain(value, 200) if isinstance(value, str) else value if isinstance(value, (int, float)) else None


def _days(_path: str):
    """One line a day, oldest first. What was not counted stays None."""
    told, found = _json(DAYS), []
    for day in told if isinstance(told, list) else []:
        if isinstance(day, dict) and re.fullmatch(r"\d{4}-\d\d-\d\d", str(day.get("day"))):
            known = {k: None for k in ("live", "hours_to_live", "notes_new", "notes_done")}
            found.append({**known, **{plain(k, 40): _number_or_words(v) for k, v in list(day.items())[:40]}, "day": day["day"]})
    return sorted(found, key=lambda d: d["day"])[-30:] or None


# ---- the crew ----

def _count_busy(sessions: dict, jobs: list[dict]) -> None:
    """Minutes at work today, counted by looking. A day not seen from its beginning is not known, and stays None."""
    now, day = time.time(), datetime.date.today().isoformat()
    gap = now - _busy["at"]
    if _busy["day"] != day:
        midnight = datetime.datetime.combine(datetime.date.today(), datetime.time()).timestamp()
        _busy.update(day=day, whole=_busy["at"] > midnight - 600 and now < midnight + 600, seconds={})
    elif gap > 600:
        _busy["whole"] = False
    elif gap > 0:
        for who in {s["who"] for s in sessions.values() if s["who"] and s["status"] == "busy"} | {j["who"] for j in jobs if j["who"] in CALLED.values()}:
            _busy["seconds"][who] = _busy["seconds"].get(who, 0) + gap
    _busy["at"] = now


def _looked_at(review: dict, board: dict) -> str:
    """A verdict names only the commit; the board says what that branch is for."""
    branch = next((b for b, c in _branches(_heads).items() if c == review["commit"]), None)
    task = next((i for i in board.get("Doing now") or [] if branch and re.search(re.escape(branch) + r"(?![a-z0-9-])", i["latest"] + " " + i["text"])), None)
    return "Reviewed: " + (title(task["text"], 120) if task else branch or title(review["text"], 120)) + ("" if review["ok"] else " (not yet)")


def _agents(board: dict, sessions: dict, jobs: list[dict], desk: dict) -> list[dict]:
    last = {}
    for e in _log():
        last.setdefault(e["who"], e["at"])
    for r in _checked():
        last[r["who"]] = max(last.get(r["who"], 0), r["at"])
    out = []
    for who, role in ROLES.items():
        mine = [s for s in sessions.values() if s["who"] == who]
        running = any(j["who"] == who and not j["waiting"] for j in jobs)
        if who in CALLED.values():
            state = "working" if running else "idle"  # it is called for one job at a time, and has no session
        elif not mine:
            # Nothing seen of it since this began to look: not known, which is not the same as stopped.
            state = "stopped" if os.access(SESSIONS, os.R_OK) and all(s["who"] for s in sessions.values()) else None
        else:
            state = "working" if running or any(s["status"] == "busy" for s in mine) else "idle"
        tasks = [i for i in board.get("Doing now") or [] if i["who"] == who and not re.match(r"rests?\b", i["latest"], re.I)]
        task = max(tasks, key=lambda i: i["heard"] or "", default=None)
        given = next((h for h in desk["handed"] if str(h["to"]).lower() == who and h["state"] != "done"), None)
        looked = max((r for r in _checked() if r["who"] == who and r["at"] > time.time() - FRESH), key=lambda r: r["at"], default=None)
        if who == settings.ORCHESTRATOR:
            doing, n = desk["now"], None
        elif task:
            doing, n = title(task["text"], 140), task["n"]
        else:
            doing, n = given["what"] if given else _looked_at(looked, board) if looked else None, None
        # "Heard" is when it last did something, not when it was last looked at.
        heard = max([last.get(who, 0), time.time() if running else 0] + [time.time() if s["status"] == "busy" else s["since"] or 0 for s in mine])
        out.append({"name": who, "role": role, "state": state, "doing": doing, "n": n, "heard_iso": _iso(heard),
                    "busy_today_min": int(_busy["seconds"].get(who, 0) / 60) if _busy["whole"] else None})
    return out


# ---- the thread ----

def _keep() -> None:
    try:
        os.makedirs(os.path.dirname(KEPT), exist_ok=True)
        with open(KEPT + ".new", "w", encoding="utf-8") as fh:
            json.dump({"sessions": _owner_of, "busy": _busy}, fh)
        os.replace(KEPT + ".new", KEPT)
    except OSError as exc:
        _say(4, f"not kept: {exc}")


def _remember() -> None:
    kept = _json(KEPT)
    if isinstance(kept, dict):
        _owner_of.update({k: v for k, v in (kept.get("sessions") or {}).items() if v in ROLES})
        if isinstance(kept.get("busy"), dict) and set(kept["busy"]) == set(_busy):
            _busy.update(kept["busy"])


def _part(what: str, make, otherwise):
    """One part that fails takes nothing else with it."""
    try:
        return make()
    except Exception as exc:  # noqa: BLE001
        _say(4, f"{what} not gathered: {type(exc).__name__}: {exc}")
        return otherwise


def gather(board: dict, told: list[dict]) -> dict:
    processes = _processes()
    sessions = _part("sessions", lambda: _sessions(processes), {})
    jobs = _part("jobs", lambda: _jobs(processes, sessions), [])
    _count_busy(sessions, jobs)
    desk = _part("the desk", lambda: orchestrator(told), None)
    computers = {THIS: _part("this computer", _here, dict(UNKNOWN)), **_part("the others", _afar_now, {name: dict(UNKNOWN) for name in AFAR})}
    return {
        "at_iso": _iso(time.time()),
        "agents": _part("agents", lambda: _agents(board, sessions, jobs, desk or orchestrator([])), None),
        "machines": [{"name": name, "does": DOES[name], **said, "jobs": [{k: v for k, v in j.items() if k != "machine"} for j in jobs if j["machine"] == name]}
                     for name, said in computers.items()],
        "pipeline": _part("the pipeline", lambda: _pipeline(board, jobs), None),
        "days": _part("days", lambda: _when_changed(DAYS, _days), None),
        "activity": _part("activity", lambda: _activity(told), None),
        "orchestrator": desk,
    }


def _run(board, told) -> None:
    _remember()
    kept = time.monotonic()
    while True:
        watched = time.monotonic() - _state["asked"] < WATCHED
        try:
            if watched:
                _state["data"] = gather(board(), told())
            else:  # nobody looks: only the minutes at work are counted, and no other computer is asked
                processes = _processes()
                sessions = _sessions(processes)
                _count_busy(sessions, _jobs(processes, sessions))
                _state["data"] = None
        except Exception as exc:  # noqa: BLE001
            _say(3, f"{type(exc).__name__}: {exc}")
        if time.monotonic() - kept > 120:
            kept = time.monotonic()
            _keep()
        _wake.wait(THIS_EVERY if watched else UNSEEN_EVERY)
        _wake.clear()


def now(board, told) -> dict | None:
    """What was gathered last; None in the first moment. `board` and `told` are functions the thread calls."""
    with _lock:
        asleep = time.monotonic() - _state["asked"] > WATCHED or not _state["asked"]
        _state["asked"] = time.monotonic()
        if not _state["running"]:
            _state["running"] = True
            threading.Thread(target=_run, args=(board, told), daemon=True, name="pulse").start()
        elif asleep:
            _wake.set()
    return _state["data"]
