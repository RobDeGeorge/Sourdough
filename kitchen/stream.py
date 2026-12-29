"""What the agents say and do, and all the pictures they made, for the owner's dashboard.

Two halves in one file:

- `python3 stream.py watch`, a helper of its own with the lowest priority. It alone opens the sessions' logs and
  looks for pictures, and writes what may be shown into a small database in the private folder of the data. The server starts it
  when somebody has the page open; it ends by itself a while after the last look.
- `stream()`, `gallery()` and `picture()`, which the server calls. They read that database, and never a log.

Shown: what an agent says, the description of a step with how it went and how long it took, messages between
agents, pictures an agent looked at or sent, the reports of agents that are only called. Never kept, not even in the database: thinking,
commands, what a file holds, what a tool answered, system lines, what the owner typed. Every word goes through `clean`.
"""
import datetime
import fcntl
import glob
import hashlib
import io
import json
import os
import re
import sqlite3
import subprocess
import sys
import threading
import time
from urllib.parse import parse_qs

sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))  # the helper is started without a path of its own
import settings  # noqa: E402

HOME = os.path.expanduser("~")
WORK, DEV, BOARD, LOGS = settings.WORK, settings.ROOT, settings.DATA, settings.LOGS
SESSIONS = os.path.join(HOME, ".claude", "sessions")
KEPT = os.path.join(settings.PRIVATE, "stream")
REPORTS = os.path.join(WORK, ".tmp", "reports")

# Only these sessions are ever opened: the names they were given, as the settings say them.
CREW = {called: a["name"] for a in settings.AGENTS for called in a["sessions"]}
AGENTS = tuple(a["name"] for a in settings.AGENTS)
CALLED = next((a["name"] for a in settings.AGENTS if a["command"]), "")
KINDS = ("game", "model", "plan")

HOURS = 24  # no word older than this is kept
WATCHED = 180  # seconds after the last look the helper goes on
PAGE = 60  # items in one answer
SHELF = 30  # pictures in one answer
THUMB = 480
MOST_THUMBS = 1_000_000_000
MOST_FULL = 40_000_000
LONGEST = 6000

UUID = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
PICTURE = re.compile(r"^/api/dashboard/gallery/(\d{1,12})/(thumb|full)\.jpg$")


def _say(level: int, words: str) -> None:
    print(f"<{level}>stream: {words}", flush=True)


def _iso(ms: int) -> str:
    return datetime.datetime.fromtimestamp(ms / 1000).astimezone().isoformat(timespec="seconds")


def _ms(text) -> int | None:
    try:
        return int(datetime.datetime.fromisoformat(str(text)).timestamp() * 1000)
    except ValueError:
        return None


# ---- the filter ----

OUT = "(left out)"
_WORDS = r"(?:pass(?:word|wd|code|phrase)s?|pwd|secrets?|tokens?|api[ _-]?keys?|access[ _-]?keys?|private[ _-]?keys?|signing[ _-]?keys?|credentials?|authorization|cookies?)"
_FILTERS = [
    # Whole blocks of a key, also when the end is missing.
    (re.compile(r"-----BEGIN [^-\n]*-----.*?(?:-----END [^-\n]*-----|\Z)", re.S), OUT),
    # Keys known by how they begin.
    (re.compile(r"\b(?:sk|pk|rk)[-_][\w-]{8,}|\bgh[pousr]_\w{8,}|\bgithub_pat_\w{8,}|\bglpat-[\w-]{8,}|\bhf_\w{8,}|\bxox\w-[\w-]{8,}|\bA[KS]IA\w{12,}|\bAIza[\w-]{10,}|\bya29\.[\w.-]+|\btskey-[\w-]+|\beyJ[\w-]{8,}(?:\.[\w-]+)*"), OUT),
    (re.compile(r"\b(?:bearer|basic)\s+[\w.+/=~-]{8,}", re.I), OUT),
    # A name and a password inside an address; whatever follows a question mark in one.
    (re.compile(r"(\w+://)[^\s/@]+@"), r"\1"),
    (re.compile(r"(\w+://[^\s?#)>\]]+)[?#][^\s)>\]]*"), r"\1"),
    # "password: x", "TOKEN=x", "the passcode is x", with or without quotes and stars.
    (re.compile(rf"(\b[\w-]*{_WORDS}\w*[\"'`*]*\s*(?:=|:|\bis\b|\bwas\b)\s*)(?:\"[^\"\n]*\"|'[^'\n]*'|`[^`\n]*`|[^\s,;]+)", re.I), rf"\1{OUT}"),
    (re.compile(rf"(\b(?:password|passcode|passphrase|pin)\s+)([\"'`]?)(?=\S*\d)\S+", re.I), rf"\1{OUT}"),
    # "the password for the wifi is x", "my pin is 1234", "login: anna / x".
    (re.compile(rf"(\b(?:{_WORDS}|pin|pin code)\b[^.:;\n]{{0,60}}?\s(?:is|was|are)(?:\s+(?:now|still|just))?\s*:?\s+)(?!\(left out\))[^\s,;]+", re.I), rf"\1{OUT}"),
    (re.compile(r"(\bpin(?: code)?\s*[:=]\s*)\S+", re.I), rf"\1{OUT}"),
    (re.compile(r"(\b(?:log-?in|user(?:name)?|account)\s*[:=]\s*)[^\s,;/]+(?:\s*/\s*[^\s,;]+)?", re.I), rf"\1{OUT}"),
    (re.compile(r"(\bpw\s*[=:]\s*)\S+", re.I), rf"\1{OUT}"),
    (re.compile(r"(\b(?:pass|key|topic|seal|salt)[\"'`*]*\s*(?:=|:|\bis\b|\bwas\b)\s*[\"'`]?)(?=[\w+/=.-]*\d)(?=[\w+/=.-]*[A-Za-z])[\w+/=.-]{6,}", re.I), rf"\1{OUT}"),
    (re.compile(r"(\b[A-Z0-9_]*(?:TOPIC|SEAL|AUTH|KEY|PASS|PW|SALT|CRED)[A-Z0-9_]*\s*[=:]\s*)[\"'`]?[^\s\"'`]+"), rf"\1{OUT}"),
    (re.compile(r"((?:^|\s)(?:-u|--user|--proxy-user)[\s=]+)[\"']?[^\s\"':]+:[^\s\"']+"), rf"\1{OUT}"),
    (re.compile(r"(\bntfy(?:\.\w+)+(?::\d+)?/)[^\s)\"'`]+", re.I), rf"\1{OUT}"),
    (re.compile(r"\b(?:ssh|ecdsa|sk)-(?:ed25519|rsa|dss|sha2)[\w@.-]*\s+[\w+/=]{16,}|\bAAAA[A-Z][23][A-Za-z0-9+/=]{6,}"), OUT),
    # Addresses: of people, of machines, of network cards. This very computer may be named.
    (re.compile(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)*"), "(address)"),
    (re.compile(r"https?://(?!(?:127\.0\.0\.1|localhost)(?![\w.-]))(?:[\w-]+|[\w.-]+\.(?:local|lan|internal|intranet|home\.arpa)|\[[^\]\s]*\])(?::\d+)?(?:/[^\s)>\]]*|(?![\w.-]))", re.I), "(address)"),
    (re.compile(r"\b(?:[\w-]+\.)+(?:local|lan|internal|intranet|home\.arpa)\b(?!\.\w)(?::\d+)?", re.I), "(address)"),
    (re.compile(r"(?<![\w:])(?=[0-9a-f:]*\d)(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6})?::(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6})?(?![\w:])", re.I), "(address)"),
    # Telephone numbers written with their country, places on the globe.
    (re.compile(r"(?<![\w+])\+\d[\d ()./-]{7,}\d"), "(address)"),
    (re.compile(r"(?<![\w.])-?\d{1,3}\.\d{4,}\s*,\s*-?\d{1,3}\.\d{4,}(?![\w.])"), "(address)"),
    (re.compile(r"\b(?!127\.0\.0\.1\b)(?:\d{1,3}\.){3}\d{1,3}\b"), "(address)"),
    (re.compile(r"\b(?:[0-9a-f]{2}:){5}[0-9a-f]{2}\b", re.I), "(address)"),
    (re.compile(r"(?<![\w:])(?=[0-9a-f:]*[0-9a-f]{3})(?:[0-9a-f]{1,4}:){3,7}:?[0-9a-f]{0,4}(?![\w:])", re.I), "(address)"),
    (re.compile(r"https?://(?:www\.)?claude\.(?:ai|com)\S*"), "(address)"),
    (re.compile(r"\b(?:session|cse|req|msg|toolu)_\w{8,}"), OUT),
    (UUID, OUT),
    # Long strings without a meaning.
    (re.compile(r"\b[0-9a-fA-F]{32,}\b"), OUT),
    (re.compile(r"\b(?=(?:[A-Za-z]*\d){2})(?=\w*[A-Z])(?=\w*[a-z])[A-Za-z0-9]{16,}\b"), OUT),
    (re.compile(r"(?<![\w/+=.-])(?=[\w+/=-]*\d)(?=[\w+/=-]*[A-Z])(?=[\w+/=-]*[a-z])[\w+/=-]{32,}(?![\w/])"), OUT),
]
_HIDDEN = re.compile(r"\.ssh|\.gnupg|\.aws|\.config/|\.claude|\.env\b|\.netrc|\.key\b|\.pem\b|id_rsa|id_ed25519|keyring|secret|credential|token|signing|seal\b|passw", re.I)
_PATH = re.compile(r"(?<![\w/:.])(?:~|\$HOME|/home|/tmp|/run|/srv|/etc|/var|/root|/mnt|/proc|/sys|/dev|/usr|/opt|\.{1,2}(?=/)|\.tmp)/[^\s,;)\]\"'`*<>|]*[^\s,;)\]\"'`*<>|.:!?]")


def _path(found: re.Match) -> str:
    """Of a file only its own name; of a place where keys lie nothing at all."""
    whole = found[0]
    return OUT if _HIDDEN.search(whole) else whole.rstrip("/").rsplit("/", 1)[-1] or "(folder)"


def clean(text, most: int = LONGEST) -> str:
    """What may be shown of it. Lines stay lines."""
    text = str(text or "").replace("\r\n", "\n")
    text = re.sub(r"[\x00-\x08\x0b-\x1f\x7f\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]", "", text)
    text = re.sub(r"<system-reminder>.*?(?:</system-reminder>|\Z)", "", text, flags=re.S)
    # A link shows its words only, unless it leads to this server.
    text = re.sub(r"!?\[([^\]\n]*)\]\((?!http://127\.0\.0\.1[:/)])[^)\s]*\)", r"\1", text)
    text = re.sub(r"\bfile:/{2,}", "/", text)
    for pattern, instead in _FILTERS:
        text = pattern.sub(instead, text)
    text = re.sub(r"(?<!\w)(?:[A-Za-z]:|\\\\)\\?[^\s,;)\]\"'`*<>|]*\\[^\s,;)\]\"'`*<>|]*", lambda m: OUT if _HIDDEN.search(m[0]) else m[0].rstrip("\\").rsplit("\\", 1)[-1], text)
    text = _PATH.sub(_path, text)
    text = re.sub(r"\b(?!\.)[\w-]*(?:signing[-_]key|dashboard-seal|id_rsa|id_ed25519)[\w.-]*|\b[\w-]+\.(?:key|pem|p12|kdbx)\b", OUT, text).strip()
    return text if len(text) <= most else text[:most].rsplit(None, 1)[0] + " …"


def line(text, most: int = 200) -> str:
    return " ".join(clean(text, 4000).split())[:most]


# ---- which pictures count ----

# Another's photographs and notes, copies of the board for trials, films, and what only a model wears.
_NOT_IN = re.compile(r"^(?:reference|references|refs?|mine|notes|board|items|trial|talk|dist|assets|node_modules|assets_src|docs|cinematics|EXAMPLE|film|frames|thumbs|start|again|with(?:out)?-\d+|_images|textures?|tiles|shapes|data|\.git|.*-?refs?)$", re.I)
_NOT_NAMED = re.compile(r"(?:^|[-_. ])(?:refs?\d*|references?|photos?|skin|mask|height|normal|rough|orm|basecolou?r|changed|colou?r|metal|ao|bump|texture|atlas|albedo|uv)(?:[-_. ]|$)", re.I)


def _collected(folder: str) -> bool:
    """Photographs by others, fetched to model from: beside them lies the list of where they came from."""
    try:
        return any(re.fullmatch(r"(?:sources?\d*|r|index)\.txt|SOURCES\.md|list\.json|get\d*\.py", name) for name in os.listdir(folder))
    except OSError:
        return True


def ours(path: str) -> str | None:
    """The path itself, all links followed, if it is a picture made by an agent; else None."""
    real = os.path.realpath(path)
    if real.startswith(os.path.realpath(KEPT) + "/") or not re.search(r"\.(?:jpe?g|png)$", real, re.I) or re.search(r"[\x00-\x1f]", real):
        return None
    for root in (WORK, DEV):
        root = os.path.realpath(root)
        if not real.startswith(root + "/"):
            continue
        parts = real[len(root) + 1:].split("/")
        folders, name = parts[:-1], parts[-1]
        if root == os.path.realpath(DEV):
            folders = ["main", *folders]
        if any(_NOT_IN.match(f) for f in folders) or _NOT_NAMED.search(name.rsplit(".", 1)[0]):
            return None
        if folders[:1] == [".tmp"]:
            return None if _collected(os.path.dirname(real)) else real
        if folders[:1] == ["models"]:
            return real if "done" in folders or re.match(r"sheet|all-", name) else None
        if len(folders) > 2 and folders[1] == "target" and re.match(r"shots|pics|tour|photo", folders[2]) and not folders[0].startswith("."):
            return real
        return None
    return None


def _maker(path: str) -> str | None:
    """Whose folder it lies in."""
    parts = path[len(os.path.realpath(WORK)) + 1:].split("/") if path.startswith(os.path.realpath(WORK) + "/") else []
    if parts[:1] == [".tmp"]:
        parts = parts[1:]
    if len(parts) < 2:
        return None
    return max((a for a in AGENTS if (parts[0] + "-").startswith(a + "-")), key=len, default=None)


def _sort(path: str) -> str:
    low = path.lower()
    if re.search(r"/models/|/(?:pictures|full|try|clay|look|models?)/|blender", low):
        return "model"
    return "plan" if re.search(r"plan(?!t)|/map", low) and "/target/" not in low else "game"


_EMPTY = re.compile(r"^(?:sheet|few|out|new|old|a|b|c|d|e|f|now|before|after|pictures?|full|try|shots?|target|pics|view|done|tmp|all|large|round|look|first|looks?|scratch|claude( \d+)?|(?:with|without|new|live|try) ?\d*|\d+)$", re.I)


def _title(path: str) -> str:
    """Something to call it, from its name and the folder it lies in."""
    def words(part: str) -> str:
        part = re.sub(r"\b[0-9a-f]{7,}\b", "", re.sub(r"[-_.]+", " ", part))
        return " ".join(re.sub(r"^\d+\s+|\bphoto\b", "", part).split())
    parts = path.split("/")
    name = words(parts[-1].rsplit(".", 1)[0])
    topic = next((w for p in reversed(parts[-5:-1]) if not p.startswith(".") and (w := words(p)) and not _EMPTY.match(w)
                  and not re.match(r"home|models|claude$", w)), "")
    if _EMPTY.match(name) or len(name) < 3:
        name = {"sheet": "all together"}.get(name.lower(), name)
        text = f"{topic}, {name}" if topic else f"Picture {name}"
    else:
        text = f"{topic}: {name}" if topic and topic.lower() not in name.lower() else name
    text = line(text, 90)
    return text[:1].upper() + text[1:]


# ---- the database ----

SHAPE = """
create table if not exists items (id integer primary key, rev integer, at integer, who text, kind text, text text,
  state text, seconds integer, addressee text, picture integer, step text);
create index if not exists items_rev on items (rev);
create index if not exists items_who on items (who, id);
create index if not exists items_step on items (step);
create table if not exists pictures (id integer primary key, path text unique, at integer, who text, title text,
  kind text, size integer, look text, state text);
create index if not exists pictures_at on pictures (state, at);
create table if not exists logs (name text primary key, place integer, who text);
"""


def _open(write: bool = False) -> sqlite3.Connection:
    path = os.path.join(KEPT, "stream.db")
    if write:
        os.makedirs(os.path.join(KEPT, "thumbs"), mode=0o700, exist_ok=True)
        os.chmod(KEPT, 0o700)
        db = sqlite3.connect(path, timeout=20)
        os.chmod(path, 0o600)
        db.execute("pragma journal_mode=wal")
        db.execute("pragma secure_delete=on")
        db.executescript(SHAPE)
    else:
        db = sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=5)
    db.row_factory = sqlite3.Row
    return db


# ---- the helper: reading the logs ----

class Watch:
    def __init__(self) -> None:
        self.db = _open(write=True)
        self.rev = self.db.execute("select coalesce(max(rev), 0) from items").fetchone()[0]
        self.crew: dict[str, str] = {}  # session -> agent
        self.names: dict[str, str] = {}  # all an agent can be written to by
        self.strangers: list[int] = []  # what the owner's photographs look like
        self.looks: dict[int, tuple[int, int]] = {}
        self.tried: dict[str, tuple] = {}
        self.busy = 0.0
        for row in self.db.execute("select id, at, look from pictures where state = 'shown'"):
            if row["look"]:
                self.looks[row["id"]] = (int(row["look"], 16), row["at"])

    def who_is_who(self) -> None:
        for path in glob.glob(os.path.join(SESSIONS, "*.json")):
            if not re.fullmatch(r"\d+\.json", os.path.basename(path)):
                continue
            try:
                with open(path, encoding="utf-8") as fh:
                    told = json.load(fh)
            except (OSError, ValueError):
                continue
            who, session = CREW.get(told.get("name")), str(told.get("sessionId") or "")
            if who and UUID.fullmatch(session):
                self.crew[session] = who
                self.names[os.path.basename(path)[:-5]] = who
        for name, who in CREW.items():
            self.names[name] = who

    def addressee(self, to: str) -> str | None:
        m = re.search(r"/(\d+)\.sock$", to)
        if m:
            return self.names.get(m[1])
        return self.names.get(re.sub(r"^bridge:", "", re.sub(r" \[\w+\]$", "", to)))

    def next_rev(self, at: int, live: bool) -> int:
        """Grows with every change, also over a new start of the helper: it is a time, and never runs back."""
        self.rev = max(self.rev + 1, int(time.time() * 1000) if live else at)
        return self.rev

    def add(self, key: str, at: int, who: str, kind: str, live: bool, **more) -> None:
        # The same line of the same log always gets the same number, and later ones greater numbers.
        number = at * 1000 + int(hashlib.sha256(key.encode()).hexdigest(), 16) % 1000
        self.db.execute("insert or ignore into items (id, rev, at, who, kind, text, state, seconds, addressee, picture, step) values (?,?,?,?,?,?,?,?,?,?,?)",
                        (number, self.next_rev(at, live), at, who, kind, more.get("text", ""), more.get("state"), more.get("seconds"),
                         more.get("to"), more.get("picture"), more.get("step")))

    def step(self, key: str, at: int, who: str, block: dict, live: bool) -> None:
        name, given, call = str(block.get("name") or ""), block.get("input"), str(block.get("id") or "")
        given = given if isinstance(given, dict) else {}
        if name == "SendMessage":
            to = self.addressee(str(given.get("to") or ""))
            words = given.get("message") if isinstance(given.get("message"), str) else given.get("content")
            if to and isinstance(words, str):
                self.add(key, at, who, "message", live, text=clean(words), to=to)
            return
        files = given.get("files") if name == "SendUserFile" and isinstance(given.get("files"), list) else []
        if name == "Read":
            files = [given.get("file_path")]
        shown = 0
        for n, path in enumerate(files):
            number = self.picture(path, who) if isinstance(path, str) else None
            if number:
                caption = line(given.get("caption")) if name == "SendUserFile" else ""
                row = self.db.execute("select title from pictures where id = ?", (number,)).fetchone()
                self.add(f"{key}/{n}", at, who, "image", live, text=caption or row["title"], picture=number)
                shown += 1
        if shown:
            return
        path = given.get("file_path") if isinstance(given.get("file_path"), str) else ""
        file = line(path) if path.startswith("/") else ""
        file = file if re.fullmatch(r"[\w. -]{1,80}", file) else "a file"
        if isinstance(given.get("description"), str) and given["description"].strip():
            text = line(given["description"])
        elif name == "Read":
            text = "Look at a picture" if re.search(r"\.(?:jpe?g|png|gif|webp)$", path, re.I) else f"Read {file}"
        else:
            text = {"Edit": f"Change {file}", "Write": f"Write {file}", "NotebookEdit": f"Change {file}", "SendUserFile": "Send the owner a file",
                    "WebSearch": "Search the web", "WebFetch": "Read a web page", "ListAgents": "See which agents are there",
                    "TaskStop": "Stop a job of its own", "Bash": "Run a command"}.get(name)
        if text:
            self.add(key, at, who, "does", live, text=text, state="working", step=call)

    def record(self, raw: bytes, who: str, live: bool) -> None:
        # The log holds much more than this, above all what was sent to the model. It is not even taken apart.
        if b'"type":"assistant"' not in raw and b'"tool_use_id"' not in raw:
            return
        try:
            told = json.loads(raw)
        except ValueError:
            return
        kind, at = told.get("type"), _ms(told.get("timestamp"))
        message = told.get("message")
        if kind not in ("assistant", "user") or not at or not isinstance(message, dict) or told.get("isSidechain") or told.get("isMeta"):
            return
        blocks = message.get("content")
        if not isinstance(blocks, list) or at < (time.time() - HOURS * 3600) * 1000:
            return
        if kind == "user":
            # Of an answer only that it came, when, and whether it failed.
            for block in blocks:
                if isinstance(block, dict) and block.get("type") == "tool_result":
                    row = self.db.execute("select id, at from items where step = ? and state = 'working'", (str(block.get("tool_use_id")),)).fetchone()
                    if row:
                        self.db.execute("update items set state = ?, seconds = ?, rev = ? where id = ?",
                                        ("failed" if block.get("is_error") else "done", max(0, round((at - row["at"]) / 1000)), self.next_rev(at, live), row["id"]))
            return
        if told.get("isApiErrorMessage") or message.get("model") == "<synthetic>":
            return
        for n, block in enumerate(blocks):
            if not isinstance(block, dict):
                continue
            key = f"{told.get('uuid')}/{n}"
            if block.get("type") == "text":
                text = clean(block.get("text"))
                if text:
                    self.add(key, at, who, "says", live, text=text)
            elif block.get("type") == "tool_use":
                self.step(key, at, who, block, live)

    def begin(self, fh, size: int) -> int:
        """Where the last 24 hours begin. A log only grows, so one can look in the middle, and the middle of that."""
        since, low, high = (time.time() - HOURS * 3600) * 1000, 0, size
        while high - low > 8_000_000:
            middle = (low + high) // 2
            fh.seek(middle)
            fh.readline()
            at = None
            while at is None and fh.tell() < high:
                m = re.search(rb'"timestamp":"([\dT:.Z-]+)"', fh.readline())
                at = _ms(m[1].decode()) if m else None
            if at is None or at >= since:
                high = middle
            else:
                low = middle
        return low

    def logs(self) -> bool:
        """Reads on in each log. True if there is more at once."""
        more = False
        for session, who in list(self.crew.items()):
            path = os.path.join(LOGS, session + ".jsonl")
            try:
                fh = open(path, "rb")
            except OSError:
                continue
            with fh:
                size = os.fstat(fh.fileno()).st_size
                row = self.db.execute("select place from logs where name = ?", (session,)).fetchone()
                place = row["place"] if row and row["place"] <= size else self.begin(fh, size)
                live = size - place < 5_000_000
                fh.seek(place)
                if place and not row:
                    fh.readline()
                until = fh.tell() + 30_000_000
                while fh.tell() < until:
                    here = fh.tell()
                    raw = fh.readline()
                    if not raw.endswith(b"\n"):
                        fh.seek(here)  # still being written
                        break
                    self.record(raw, who, live)
                place = fh.tell()
                more = more or size - place > 1_000_000
            self.db.execute("insert into logs values (?,?,?) on conflict (name) do update set place = excluded.place, who = excluded.who", (session, place, who))
            self.db.commit()
        return more

    def bridges(self) -> None:
        """A session is also written to by a name that stands only at the end of its log."""
        for session, who in self.crew.items():
            try:
                with open(os.path.join(LOGS, session + ".jsonl"), "rb") as fh:
                    fh.seek(max(0, os.fstat(fh.fileno()).st_size - 3_000_000))
                    for m in re.finditer(rb'"bridgeSessionId":"((?:session|cse)_\w+)"', fh.read()):
                        self.names[m[1].decode()] = self.names[re.sub("^cse_", "session_", m[1].decode())] = who
            except OSError:
                pass

    def reports(self) -> None:
        """One that is only called has no log here: what it says is the report it leaves at the end."""
        if not CALLED:
            return
        for path in glob.glob(os.path.join(REPORTS, "*.md")):
            try:
                s = os.stat(path)
                if not s.st_size or s.st_size > 60_000 or not time.time() - HOURS * 3600 < s.st_mtime < time.time() - 5 or self.tried.get(path) == (s.st_size, s.st_mtime_ns):
                    continue
                self.tried[path] = (s.st_size, s.st_mtime_ns)
                with open(path, encoding="utf-8", errors="replace") as fh:
                    text = clean(fh.read())
            except OSError:
                continue
            if text:
                self.add(path + str(s.st_mtime_ns), int(s.st_mtime * 1000), CALLED, "says", time.time() - s.st_mtime < 600, text=text)
        self.db.commit()

    # ---- the helper: the pictures ----

    def picture(self, path: str, seen_by: str | None = None) -> int | None:
        """Its number in the gallery, a new one if need be; None if it is not one of ours."""
        real = ours(path)
        if not real:
            return None
        try:
            s = os.stat(real)
        except OSError:
            return None
        row = self.db.execute("select id, size, at, who from pictures where path = ?", (real,)).fetchone()
        at = int(s.st_mtime * 1000)
        if row and row["size"] == s.st_size and row["at"] == at:
            if seen_by and not row["who"]:
                self.db.execute("update pictures set who = ? where id = ?", (seen_by, row["id"]))
            return row["id"]
        if s.st_size < 15_000 or s.st_size > MOST_FULL:
            return None
        if row:  # another picture under the same name: the old one is gone
            self.db.execute("update pictures set path = 'gone ' || id, state = case state when 'shown' then 'gone' else state end where id = ?", (row["id"],))
        return self.db.execute("insert into pictures (path, at, who, title, kind, size, look, state) values (?,?,?,?,?,?,'','new')",
                               (real, at, _maker(real) or seen_by, _title(real), _sort(real), s.st_size)).lastrowid

    def find(self) -> None:
        def go(folder: str, deep: int) -> None:
            try:
                inside = list(os.scandir(folder))
            except OSError:
                return
            for one in inside:
                try:
                    if one.is_symlink():
                        continue
                    if one.is_dir():
                        if deep and not _NOT_IN.match(one.name):
                            go(one.path, deep - 1)
                    elif re.search(r"\.(?:jpe?g|png)$", one.name, re.I) and one.stat().st_mtime < time.time() - 3:
                        self.picture(one.path)
                except OSError:
                    continue
        go(os.path.join(WORK, ".tmp"), 8)
        go(os.path.join(WORK, "models"), 3)
        for target in [os.path.join(DEV, "target"), *glob.glob(os.path.join(WORK, "*", "target"))]:
            for part in ("shots", "pics", "tour", "photo"):
                go(os.path.join(target, part), 4)
        self.db.commit()

    def owners(self) -> None:
        """The owner's photographs and the pictures of their notes: a copy of one under another name is not shown either."""
        from PIL import Image
        for root in (os.path.join(DEV, "reference"), os.path.join(BOARD, "notes"), os.path.join(BOARD, "talk")):
            for folder, _, names in os.walk(root):
                for name in names:
                    if re.search(r"\.(?:jpe?g|png)$", name, re.I):
                        try:
                            with Image.open(os.path.join(folder, name)) as im:
                                im.thumbnail((THUMB, THUMB * 3))
                                self.strangers.append(_look(im))
                        except Exception:  # noqa: BLE001  # one that cannot be read cannot be a copy's original either
                            continue

    def thumbs(self, seconds: float) -> bool:
        """Small copies, the newest first. True if some are left."""
        from PIL import Image
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            row = self.db.execute("select id, path, at from pictures where state = 'new' order by at desc limit 1").fetchone()
            if not row:
                return False
            began, state, look = time.monotonic(), "shown", 0
            try:
                raw = _fetch(row["path"])
                if raw is None:
                    raise OSError("gone")
                with Image.open(io.BytesIO(raw), formats=("JPEG", "PNG")) as im:
                    if min(im.size) < 200 or max(im.size) < 400:
                        state = "small"
                    elif im.getexif().get(271):
                        state = "photograph"  # a camera wrote its name into it
                    else:
                        im.thumbnail((THUMB, THUMB * 3))
                        im = im.convert("RGB")
                        look = _look(im)
                        place = os.path.join(KEPT, "thumbs", f"{row['id']}.jpg")
                        im.save(place + ".part", "JPEG", quality=80)
                        os.replace(place + ".part", place)
                if state == "shown" and any((look ^ s).bit_count() <= 8 for s in self.strangers):
                    state = "owner's"
            except Exception as exc:  # noqa: BLE001  # a broken picture must not stop the others
                state = "broken"
                _say(7, f"picture {row['id']} left out: {type(exc).__name__}")
            if state == "shown":
                # Taken twice, or all but the same: only the later one stands in the gallery.
                for number, (other, at) in list(self.looks.items()):
                    if (look ^ other).bit_count() <= 5:
                        if at > row["at"]:
                            state = "double"
                            break
                        self.db.execute("update pictures set state = 'double' where id = ?", (number,))
                        del self.looks[number]
            if state == "shown":
                self.looks[row["id"]] = (look, row["at"])
            elif state != "double":
                self.db.execute("delete from items where picture = ?", (row["id"],))
                _forget(row["id"])
            self.db.execute("update pictures set state = ?, look = ? where id = ?", (state, f"{look:x}", row["id"]))
            if state in ("shown", "double"):  # only now it can be seen in the stream, so it counts as news there
                self.db.execute("update items set rev = ? where picture = ?", (self.next_rev(0, True), row["id"]))
            self.db.commit()
            time.sleep(min(1.0, time.monotonic() - began))  # never more than half of one core
        return True

    def tidy(self) -> None:
        self.db.execute("delete from items where at < ?", (int((time.time() - HOURS * 3600) * 1000),))
        # An agent that was stopped in the middle never says how its step ended.
        self.db.execute("update items set state = 'stopped', rev = ? where state = 'working' and at < ?", (self.next_rev(0, True), int((time.time() - 7200) * 1000)))
        self.db.commit()
        sizes = []
        with os.scandir(os.path.join(KEPT, "thumbs")) as inside:
            for one in inside:
                if one.name.endswith(".jpg"):
                    sizes.append((int(one.name[:-4]), one.stat().st_size))
        over = sum(size for _, size in sizes) - MOST_THUMBS
        for number, size in sorted(sizes):
            if over <= 0:
                break
            self.db.execute("update pictures set state = 'old' where id = ?", (number,))
            _forget(number)
            over -= size
        self.db.commit()


def _forget(number: int) -> None:
    try:
        os.unlink(os.path.join(KEPT, "thumbs", f"{int(number)}.jpg"))
    except OSError:
        pass


def _look(im) -> int:
    """256 signs, lighter or darker than the neighbour: nearly the same for nearly the same picture."""
    small = im.convert("L").resize((17, 16), 1)
    at = small.tobytes()
    look = 0
    for y in range(16):
        for x in range(16):
            look = look << 1 | (at[y * 17 + x] > at[y * 17 + x + 1] + 1)
    return look


def _fetch(path: str) -> bytes | None:
    """A picture's bytes, if at this moment it is still one of ours."""
    if ours(path) != path:
        return None
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except OSError:
        return None
    with os.fdopen(fd, "rb") as fh:
        if os.fstat(fd).st_size > MOST_FULL:
            return None
        raw = fh.read(MOST_FULL)
    return raw if raw.startswith((b"\xff\xd8\xff", b"\x89PNG\r\n\x1a\n")) else None


def _asked() -> float:
    try:
        return os.stat(os.path.join(KEPT, "asked")).st_mtime
    except OSError:
        return 0.0


def watch() -> None:
    os.umask(0o077)
    os.makedirs(KEPT, mode=0o700, exist_ok=True)
    lock = open(os.path.join(KEPT, "lock"), "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        return  # another one is at it
    w = Watch()
    w.who_is_who()
    w.bridges()
    pictures = True
    try:
        w.owners()
    except ImportError:
        pictures = False
        _say(4, "python-pillow is missing: no pictures")
    found = tidied = named = 0.0
    while time.time() - _asked() < WATCHED:
        now = time.monotonic()
        if now - named > 60:
            w.who_is_who()
            named = now
        more = w.logs()
        w.reports()
        if pictures and now - found > 45:
            w.find()
            found = now
        left = w.thumbs(2.0) if pictures else False
        if now - tidied > 900:
            w.tidy()
            tidied = now
        if not more and not left:
            time.sleep(2)
    w.tidy()


# ---- what the server calls ----

_helper: dict = {"job": None, "at": 0.0}
_lock = threading.Lock()


def wanted() -> None:
    """Somebody looks at the page: the helper shall run."""
    with _lock:
        if time.monotonic() - _helper["at"] < 10 and _helper["at"]:
            return
        _helper["at"] = time.monotonic()
        os.makedirs(KEPT, mode=0o700, exist_ok=True)
        with open(os.path.join(KEPT, "asked"), "w"):
            pass
        if _helper["job"] is None or _helper["job"].poll() is not None:
            _helper["job"] = subprocess.Popen(["nice", "-n", "19", "ionice", "-c", "3", sys.executable, "-I", os.path.abspath(__file__), "watch"],
                                              stdin=subprocess.DEVNULL)


def _number(asked: dict, name: str) -> int | None:
    value = asked.get(name, [""])[0]
    return int(value) if re.fullmatch(r"\d{1,17}", value) else None


def _one_of(asked: dict, name: str, among) -> str | None:
    value = asked.get(name, [""])[0]
    if value and value not in among:
        raise ValueError(f"No such {name}")
    return value or None


def _addresses(number: int) -> dict:
    return {"thumb": f"/api/dashboard/gallery/{number}/thumb.jpg", "picture": f"/api/dashboard/gallery/{number}/full.jpg"}


def stream(query: str) -> dict:
    """The newest; or, with after=`last` of the answer before, what is new or has changed since; or, with before=an id,
    older ones. In the order they happened. An item can come again under its id when its step has ended."""
    asked = parse_qs(query)
    who, after, before = _one_of(asked, "who", AGENTS), _number(asked, "after"), _number(asked, "before")
    wanted()
    where, given = ["1"], []
    if who:
        where.append("(i.who = ? or i.addressee = ?)")
        given += [who, who]
    try:
        db = _open()
    except sqlite3.Error:
        return {"items": [], "last": 0, "more": False}
    try:
        last = db.execute("select coalesce(max(rev), 0) from items").fetchone()[0]
        if after:
            where.append("i.rev > ? and i.rev <= ?")
            given += [after, last]
            order = "i.rev"
        else:
            if before:
                where.append("i.id < ?")
                given.append(before)
            order = "i.id desc"
        rows = db.execute(f"select i.* from items i left join pictures p on p.id = i.picture where {' and '.join(where)} "
                          f"and (i.picture is null or p.state in ('shown', 'double', 'gone')) order by {order} limit ?", (*given, PAGE + 1)).fetchall()
    finally:
        db.close()
    more, rows = len(rows) > PAGE, rows[:PAGE]
    if after and more:
        last = rows[-1]["rev"]
    items = []
    for row in sorted(rows, key=lambda r: r["id"]):
        item = {"id": row["id"], "at_iso": _iso(row["at"]), "who": row["who"], "kind": row["kind"], "text": row["text"]}
        if row["kind"] == "does":
            item |= {"state": row["state"], "seconds": row["seconds"]}
        if row["addressee"]:
            item["to"] = row["addressee"]
        if row["picture"]:
            item |= _addresses(row["picture"])
        items.append(item)
    return {"items": items, "last": last, "more": more}


def gallery(query: str) -> dict:
    """The newest pictures, or those before the one with this id."""
    asked = parse_qs(query)
    who, kind, before = _one_of(asked, "who", AGENTS), _one_of(asked, "kind", KINDS), _number(asked, "before")
    wanted()
    where, given = ["state = 'shown'"], []
    for name, value in (("who", who), ("kind", kind)):
        if value:
            where.append(f"{name} = ?")
            given.append(value)
    if before:
        where.append("(at, id) < (select at, id from pictures where id = ?)")
        given.append(before)
    try:
        db = _open()
    except sqlite3.Error:
        return {"items": [], "more": False}
    try:
        rows = db.execute(f"select id, at, who, title, kind from pictures where {' and '.join(where)} order by at desc, id desc limit ?", (*given, SHELF + 1)).fetchall()
    finally:
        db.close()
    return {"items": [{"id": r["id"], "at_iso": _iso(r["at"]), "who": r["who"] or "", "title": r["title"], "kind": r["kind"], **_addresses(r["id"])}
                      for r in rows[:SHELF]], "more": len(rows) > SHELF}


def picture(path: str) -> bytes | None:
    """One picture by its number. Where it lies is known only from the database, and looked at once more."""
    m = PICTURE.match(path)
    if not m:
        return None
    try:
        db = _open()
    except sqlite3.Error:
        return None
    try:
        row = db.execute("select path, at, size, state from pictures where id = ?", (int(m[1]),)).fetchone()
    finally:
        db.close()
    if not row or row["state"] not in ("shown", "double", "gone"):
        return None
    if m[2] == "full" and row["state"] != "gone":
        try:
            s = os.stat(row["path"])
            raw = _fetch(row["path"]) if (s.st_size, int(s.st_mtime * 1000)) == (row["size"], row["at"]) else None
        except OSError:
            raw = None
        if raw:
            return raw
    # The large one is gone or is another by now: the small one is better than nothing.
    try:
        with open(os.path.join(KEPT, "thumbs", f"{int(m[1])}.jpg"), "rb") as fh:
            return fh.read()
    except OSError:
        return None


if __name__ == "__main__" and sys.argv[1:] == ["watch"]:
    watch()
