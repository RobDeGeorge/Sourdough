#!/usr/bin/env python3
"""The kitchen's server: the dashboard, the board, notes and talk from inside the game, build mode, and the game's own versions.

Nothing but Python's own library. Everything that differs between projects comes from `settings.py`. Out of the box it
listens to this computer alone. Pages and data are read at every request; restart it after a change of a .py file or the settings.
"""
import base64
import datetime
import fcntl
import ipaddress
import json
import math
import mimetypes
import os
import posixpath
import re
import socket
import sys
import tempfile
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlsplit

import settings
import build
import dashboard

BOARD_FILE = os.path.join(settings.DATA, "BOARD.md")
# Notes the owner leaves while walking about: one JSON file each, and a picture. `scripts/notes` reads and answers them.
NOTES_DIR = os.path.join(settings.DATA, "notes")
# Talking from inside the game: `talk.jsonl`, `live.json` (settings that change while it runs). `scripts/talk` holds the other end.
TALK_DIR = os.path.join(settings.DATA, "talk")
BOOKMARKS_FILE = os.path.join(settings.DATA, "bookmarks.json")
BOARD_HTML = os.path.join(settings.HERE, "board.html")

mimetypes.add_type("model/gltf-binary", ".glb")
mimetypes.add_type("text/markdown; charset=utf-8", ".md")

SLUG_RE = re.compile(r"^[a-zA-Z0-9_-]{1,64}$")
MAX_BODY_BYTES = 262144  # 256 KiB
MAX_NOTE_BYTES = 3 * 1024 * 1024  # it carries a picture
NOTE_RE = re.compile(r"^/api/notes/(\d{1,6})(\.jpg)?$")
LIVE_WAIT_SEC = 25.0  # how long a question about news is held open
MAX_WAITING = 24

_bookmarks_lock = threading.Lock()
_notes_lock = threading.Lock()
_waiting = threading.BoundedSemaphore(MAX_WAITING)


def log(level: int, msg: str) -> None:
    print(f"<{level}>{msg}", flush=True)


def utc_iso(ts: float | None = None) -> str:
    dt = (
        datetime.datetime.fromtimestamp(ts, tz=datetime.timezone.utc)
        if ts is not None
        else datetime.datetime.now(tz=datetime.timezone.utc)
    )
    return dt.strftime("%Y-%m-%dT%H:%M:%SZ")


def _with_settings(page: str) -> str:
    """The page's own names and links, put where it waits for them. Nothing in them can end the script they stand in."""
    said = json.dumps(settings.for_page(), ensure_ascii=False).replace("<", "\\u003c").replace("\u2028", " ").replace("\u2029", " ")
    return page.replace("/*KITCHEN*/null", said).replace("{{NAME}}", settings.NAME.replace("&", "&amp;").replace("<", "&lt;"))


def _safe_resolve(root_dir: str, rel_path: str) -> str | None:
    """Resolve rel_path under root_dir, blocking traversal, dotfiles, and .bak-*."""
    decoded = unquote(rel_path).lstrip("/")
    norm = posixpath.normpath("/" + decoded).lstrip("/")
    if not norm or norm == "." or norm.startswith(".."):
        return None
    parts = norm.split("/")
    for seg in parts:
        if not seg or seg in (".", "..") or seg.startswith(".") or ".bak-" in seg:
            return None
    root_real = os.path.realpath(root_dir)
    target = os.path.realpath(os.path.join(root_real, *parts))
    if not target.startswith(root_real + os.sep):
        return None
    return target


def _read_bookmarks_unlocked() -> list[dict]:
    if not os.path.isfile(BOOKMARKS_FILE):
        return []
    try:
        with open(BOOKMARKS_FILE, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        if isinstance(data, list):
            return data
        if isinstance(data, dict) and isinstance(data.get("bookmarks"), list):
            return data["bookmarks"]
        return []
    except Exception as exc:
        log(4, f"bookmarks read error: {exc}")
        return []


def _write_bookmarks_unlocked(bookmarks: list[dict]) -> None:
    os.makedirs(settings.DATA, exist_ok=True)
    fd, tmp_path = tempfile.mkstemp(
        prefix=".bookmarks_", suffix=".tmp", dir=settings.DATA
    )
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            json.dump(bookmarks, fh, indent=2)
            fh.write("\n")
        os.replace(tmp_path, BOOKMARKS_FILE)
    except Exception:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass
        raise


def _read_notes() -> list[dict]:
    notes = []
    try:
        names = os.listdir(NOTES_DIR)
    except OSError:
        return []
    for name in names:
        if not re.fullmatch(r"\d+\.json", name):
            continue
        try:
            with open(os.path.join(NOTES_DIR, name), encoding="utf-8") as fh:
                note = json.load(fh)
            if os.path.isfile(os.path.join(NOTES_DIR, f"{note['id']}.jpg")):
                note["picture"] = f"/api/notes/{note['id']}.jpg"
            notes.append(note)
        except (OSError, ValueError, KeyError, TypeError) as exc:
            log(4, f"note {name} unreadable: {exc}")
    return sorted(notes, key=lambda n: n["id"])


def _write_note_file(name: str, data: bytes) -> None:
    _write_beside(NOTES_DIR, name, data)


def _write_beside(folder: str, name: str, data: bytes) -> None:
    fd, tmp_path = tempfile.mkstemp(prefix=".new_", dir=folder)
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(data)
        os.chmod(tmp_path, 0o644)
        os.replace(tmp_path, os.path.join(folder, name))
    except Exception:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass
        raise


def _place_of(body: dict) -> tuple[dict, bytes | None]:
    """Words, and where and when they were said. Raises ValueError if it makes no sense."""
    text = str(body.get("text") or "").strip()[:2000]
    if not text:
        raise ValueError("There are no words in it")
    area = str(body.get("area") or "")
    if not SLUG_RE.match(area):
        raise ValueError("Invalid area")

    def number(field: str) -> float | None:
        val = body.get(field)
        ok = isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(val)
        return round(float(val), 2) if ok else None

    place = {
        "text": text,
        "area": area,
        "near": str(body.get("near") or "")[:60],
        "pos": _parse_vec3(body.get("pos"), "pos"),
        "target": _parse_vec3(body.get("target"), "target"),
        "mode": str(body.get("mode") or "")[:20],
        "hour": number("hour") or 0,
        "fps": number("fps"),
        "sharp": number("sharp"),
        "ease": number("ease"),
    }
    picture = None
    raw = body.get("picture")
    if isinstance(raw, str) and raw.startswith("data:image/jpeg;base64,"):
        picture = base64.b64decode(raw.split(",", 1)[1], validate=True)
        if not picture.startswith(b"\xff\xd8"):
            raise ValueError("The picture is not a JPEG")
    return place, picture


def _new_note(body: dict, agents: str) -> dict:
    place, picture = _place_of(body)
    note = {**place, "signed": not agents, "from": agents, "left_iso": utc_iso(), "done": False, "replies": []}
    with _notes_lock:
        os.makedirs(NOTES_DIR, exist_ok=True)
        used = [int(m[1]) for m in (re.match(r"(\d+)\.", n) for n in os.listdir(NOTES_DIR)) if m]
        note = {"id": max(used, default=0) + 1, **note}
        if picture:
            _write_note_file(f"{note['id']}.jpg", picture)
        _write_note_file(f"{note['id']}.json", (json.dumps(note, indent=2, ensure_ascii=False) + "\n").encode())
    return note


def _read_json(path: str) -> dict:
    try:
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def _talk_after(after: int) -> list[dict]:
    said = []
    try:
        with open(os.path.join(TALK_DIR, "talk.jsonl"), encoding="utf-8") as fh:
            for line in fh:
                try:
                    one = json.loads(line)
                    if one["id"] > after:
                        said.append({k: one.get(k) for k in ("id", "who", "kind", "text", "at_iso")})
                except (ValueError, KeyError, TypeError):
                    continue  # half a line, still being written
    except OSError:
        pass
    return said[-50:]


def _say(body: dict, agents: str) -> dict:
    """What the owner says, with where they stand. Raises ValueError if it makes no sense."""
    entry, picture = _place_of(body)
    os.makedirs(TALK_DIR, exist_ok=True)
    with open(os.path.join(TALK_DIR, "talk.jsonl"), "a+", encoding="utf-8") as fh:
        fcntl.flock(fh, fcntl.LOCK_EX)  # scripts/talk writes here too
        fh.seek(0)
        last = 0
        for line in fh:
            try:
                last = max(last, json.loads(line)["id"])
            except (ValueError, KeyError, TypeError):
                continue
        entry = {"id": last + 1, "who": "owner", **entry, "signed": not agents, "from": agents, "at_iso": utc_iso()}
        if picture:
            _write_beside(TALK_DIR, f"{entry['id']}.jpg", picture)
        fh.write(json.dumps(entry, ensure_ascii=False) + "\n")
    return entry


def _stamp(path: str) -> str:
    try:
        info = os.stat(path)
        return f"{info.st_mtime_ns:x}-{info.st_size:x}"
    except OSError:
        return ""


def _news() -> tuple:
    """Changes whenever a page in the game would want to hear about it."""
    return (
        _stamp(os.path.join(TALK_DIR, "talk.jsonl")),
        _stamp(os.path.join(TALK_DIR, "live.json")),
        _stamp(os.path.join(settings.PREVIEW, "preview.json")),
        _stamp(os.path.join(settings.ROOT, "dist", "desktop", "version.json")),
        build.stamp(),
    )


def _live(after: int, ours: bool) -> dict:
    news = _news()
    told = _read_json(os.path.join(settings.PREVIEW, "preview.json"))
    preview = None
    if told and os.path.isfile(os.path.join(settings.PREVIEW, "dist", "desktop", "version.json")):
        preview = {"id": news[2], "words": str(told.get("words") or "")[:300], "who": str(told.get("who") or "")[:40]}
    try:
        listening = time.time() - os.stat(os.path.join(TALK_DIR, ".listening")).st_mtime < 20
    except OSError:
        listening = False
    return {
        "rev": "|".join(news),
        "settings": _read_json(os.path.join(TALK_DIR, "live.json")),
        "live": news[3],
        "preview": preview,
        "listening": listening,
        "key": "ok",  # there is no passcode; older games still ask whether theirs is right
        "said": _talk_after(after) if ours else [],
        "build": build.news(),
    }


def _parse_vec3(val, field: str, bound: float = 10000.0) -> list[float]:
    if not isinstance(val, list) or len(val) != 3:
        raise ValueError(f"{field} must be a 3-element numeric array")
    out: list[float] = []
    for item in val:
        if isinstance(item, bool) or not isinstance(item, (int, float)):
            raise ValueError(f"{field} elements must be numbers")
        f = float(item)
        if not math.isfinite(f) or abs(f) > bound:
            raise ValueError(f"{field} out of range (+/-{bound})")
        out.append(round(f, 4))
    return out


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt: str, *args) -> None:
        log(7, f"{self.client_address[0]} {fmt % args}")

    def _send_json(self, code: int, payload: dict) -> None:
        body = json.dumps(payload, indent=2).encode("utf-8")
        try:
            self.send_response(code)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            log(7, f"{self.client_address[0]} disconnected during JSON response")

    def _read_json_body(self, most: int = MAX_BODY_BYTES) -> dict | None:
        raw_len = self.headers.get("Content-Length", "0")
        try:
            length = int(raw_len)
        except ValueError:
            self.close_connection = True
            self._send_json(400, {"ok": False, "error": "Invalid Content-Length"})
            return None
        if length < 0 or length > most:
            self.close_connection = True  # what was not read would be taken for the next request
            self._send_json(413, {"ok": False, "error": "Request body too large"})
            return None
        raw = self.rfile.read(length) if length > 0 else b"{}"
        try:
            parsed = json.loads(raw.decode("utf-8"))
        except Exception:
            self._send_json(400, {"ok": False, "error": "Invalid JSON body"})
            return None
        if not isinstance(parsed, dict):
            self._send_json(400, {"ok": False, "error": "JSON body must be an object"})
            return None
        return parsed

    def _serve_file(self, root_dir: str, rel_path: str) -> None:
        target = _safe_resolve(root_dir, rel_path)
        if target is None:
            self.send_error(403, "Forbidden")
            return
        if not os.path.isfile(target):
            self.send_error(404, "Not found")
            return

        ctype, _ = mimetypes.guess_type(target)
        if not ctype:
            ctype = "application/octet-stream"
        range_hdr = self.headers.get("Range")

        # `scripts/mt` leaves a gzipped twin beside big files. An old twin is ignored.
        squeezed = False
        if not range_hdr and "gzip" in self.headers.get("Accept-Encoding", ""):
            twin = target + ".gz"
            try:
                if os.stat(twin).st_mtime_ns >= os.stat(target).st_mtime_ns:
                    target, squeezed = twin, True
            except OSError:
                pass
        try:
            info = os.stat(target)
        except OSError:
            self.send_error(404, "Not found")
            return
        size = info.st_size
        etag = f'"{info.st_mtime_ns:x}-{size:x}{"-gz" if squeezed else ""}"'
        if not range_hdr and etag in self.headers.get("If-None-Match", ""):
            self.send_response(304)
            self.send_header("ETag", etag)
            self.send_header("Cache-Control", "no-cache")
            self.send_header("Vary", "Accept-Encoding")
            self.end_headers()
            return

        start = 0
        end = size - 1
        status = 200
        if range_hdr and range_hdr.startswith("bytes=") and size > 0:
            spec = range_hdr[6:].split(",")[0].strip()
            if "-" in spec:
                s_part, e_part = spec.split("-", 1)
                try:
                    if s_part == "":
                        suffix = int(e_part)
                        start = max(0, size - suffix)
                    else:
                        start = int(s_part)
                        if e_part != "":
                            end = min(size - 1, int(e_part))
                    if start > end or start >= size:
                        self.send_response(416)
                        self.send_header("Content-Range", f"bytes */{size}")
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    status = 206
                except ValueError:
                    start, end, status = 0, size - 1, 200

        length = (end - start + 1) if size > 0 else 0
        try:
            self.send_response(status)
            self.send_header("Content-Type", ctype)
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(length))
            if status == 206:
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            if squeezed:
                self.send_header("Content-Encoding", "gzip")
            # Kept by the browser, but asked about every time: see 304 above.
            self.send_header("ETag", etag)
            self.send_header("Vary", "Accept-Encoding")
            self.send_header("Cache-Control", "no-cache")
            self.end_headers()
            if self.command != "HEAD" and length > 0:
                with open(target, "rb") as fh:
                    fh.seek(start)
                    remaining = length
                    while remaining > 0:
                        chunk = fh.read(min(65536, remaining))
                        if not chunk:
                            break
                        self.wfile.write(chunk)
                        remaining -= len(chunk)
        except (BrokenPipeError, ConnectionResetError):
            log(7, f"{self.client_address[0]} disconnected mid-transfer: {rel_path}")

    def _handle_get_or_head(self) -> None:
        raw_path = urlsplit(self.path).path
        if not self._from_home():
            self._send_json(403, {"ok": False, "error": "Only from home, and by a name of ours"})
            return

        if raw_path == "/api/status":
            self._send_json(200, {"ok": True, "name": settings.NAME})
            return

        if raw_path in ("/board", "/api/board"):
            page = raw_path == "/board"
            try:
                with open(BOARD_HTML if page else BOARD_FILE, encoding="utf-8") as f:
                    text = f.read()
                    changed = os.fstat(f.fileno()).st_mtime
            except (OSError, UnicodeDecodeError) as exc:
                log(4, f"board unreadable: {exc}")
                self._send_json(404, {"ok": False, "error": "board not found"})
                return
            if page:
                self._send_plain("text/html; charset=utf-8", _with_settings(text).encode())
            else:
                self._send_json(200, {"ok": True, "text": text, "updated_iso": utc_iso(changed)})
            return

        if raw_path == "/dashboard" or raw_path.startswith("/api/dashboard"):
            self._dashboard_get(raw_path)
            return

        if raw_path == "/api/live":
            self._wait_for_news()
            return

        if raw_path == "/api/build":
            if not self._from_home():
                self._send_json(403, {"ok": False, "error": "building works only at home"})
                return
            self._send_json(200, build.whole())
            return
        model = build.MODEL_PATH.match(raw_path)
        if model:
            if not self._from_home() or model[1] not in build.models():
                self._send_json(404, {"ok": False, "error": "No such model"})
                return
            self._serve_file(os.path.join(build.DIR, "models"), raw_path.rsplit("/", 1)[1])
            return

        if raw_path == "/api/notes":
            self._send_json(200, {"notes": _read_notes()})
            return
        note_at = NOTE_RE.match(raw_path)
        if note_at and note_at[2]:
            self._serve_file(NOTES_DIR, f"{int(note_at[1])}.jpg")
            return

        if raw_path == "/api/bookmarks":
            with _bookmarks_lock:
                bookmarks = _read_bookmarks_unlocked()
            self._send_json(200, {"bookmarks": bookmarks})
            return

        if raw_path in ("", "/"):
            self.send_response(302)
            self.send_header("Location", "/dashboard")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        # The game's launcher looks here for what is new, and for a version to try.
        for start, folder in (("/desktop/", os.path.join(settings.ROOT, "dist", "desktop")), ("/preview/", settings.PREVIEW)):
            if raw_path.startswith(start):
                self._serve_file(folder, raw_path[len(start):])
                return
        self._send_json(404, {"ok": False, "error": "Not found"})

    def _wait_for_news(self) -> None:
        """Answers at once if `rev` is not the latest, or else when something changes."""
        asked = parse_qs(urlsplit(self.path).query)
        rev = asked.get("rev", [""])[0]
        try:
            after = int(asked.get("after", ["0"])[0])
        except ValueError:
            after = 0
        if _waiting.acquire(blocking=False):
            try:
                until = time.monotonic() + LIVE_WAIT_SEC
                while rev == "|".join(_news()) and time.monotonic() < until:
                    time.sleep(0.3)
            finally:
                _waiting.release()
        self._send_json(200, _live(after, self._from_home()))

    def _dashboard_get(self, raw_path: str) -> None:
        if not dashboard.at_home(self.client_address[0]):
            self._send_json(403, {"ok": False, "error": "Only from the home network"})
            return
        if not dashboard.by_name(self.headers.get("Host")):
            self._send_json(403, {"ok": False, "error": f"Open it as http://127.0.0.1:{settings.PORT}/dashboard, or add this name to \"names\" in the settings"})
            return
        if raw_path == "/dashboard":
            try:
                with open(dashboard.PAGE, encoding="utf-8") as fh:
                    self._send_plain("text/html; charset=utf-8", _with_settings(fh.read()).encode())
            except OSError as exc:
                log(3, f"dashboard page unreadable: {exc}")
                self._send_json(500, {"ok": False, "error": "The page could not be read"})
            return
        if raw_path == "/api/dashboard":
            whole = dashboard.everything(settings.ROOT, _read_notes())
            known = parse_qs(urlsplit(self.path).query).get("rev", [""])[0]
            here = {"agents_here": self._agents()}
            self._send_json(200, {**({"rev": whole["rev"], "same": True} if known == whole["rev"] else whole), **here})
            return
        asked, lasting = urlsplit(self.path).query, False
        if dashboard.stream and raw_path in ("/api/dashboard/stream", "/api/dashboard/gallery"):
            try:
                self._send_json(200, (dashboard.stream.stream if raw_path.endswith("stream") else dashboard.stream.gallery)(asked))
            except ValueError as exc:
                self._send_json(400, {"ok": False, "error": str(exc)})
            except Exception as exc:  # noqa: BLE001  # the page then shows the activity of today
                log(3, f"{raw_path}: {type(exc).__name__}: {exc}")
                self._send_json(500, {"ok": False, "error": "It could not be read"})
            return
        if dashboard.stream and raw_path.startswith("/api/dashboard/gallery/"):
            picture, lasting = dashboard.stream.picture(raw_path), raw_path.endswith("/thumb.jpg")
        else:
            picture = dashboard.picture(raw_path, asked)
        if picture is None:
            self._send_json(404, {"ok": False, "error": "Not found"})
            return
        self._send_plain("image/png" if picture.startswith(b"\x89PNG") else "image/jpeg", picture, lasting)

    def _send_plain(self, kind: str, body: bytes, lasting: bool = False) -> None:
        try:
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "private, max-age=86400" if lasting else "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            # No other page may lay itself over the buttons, and nothing is fetched from anywhere else.
            self.send_header("X-Frame-Options", "DENY")
            self.send_header("Content-Security-Policy", "default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            log(7, f"{self.client_address[0]} disconnected")

    def _dashboard_post(self, what: str) -> None:
        """Toggles, answers and notes are the owner's: from home and from our own page. There is no passcode, so
        no agent ever presses anything here; what comes from a computer kept for agents does not count, see dashboard.py."""
        refusal = None
        if not dashboard.at_home(self.client_address[0]):
            refusal = (403, "Only from the home network")
        elif self._from_elsewhere() or self.headers.get("Origin") is None or not dashboard.by_name(self.headers.get("Host")):
            refusal = (403, "Only from the dashboard itself")
        if refusal:
            self.close_connection = True
            self._send_json(refusal[0], {"ok": False, "error": refusal[1]})
            return
        body = self._read_json_body()
        if body is None:
            self.close_connection = True
            return
        try:
            agents = self._agents()
            if what == "note":
                # No place in the world: an area of its own, so that no stake is put up in the game.
                nowhere = {"area": "dashboard", "pos": [0, 0, 0], "target": [0, 0, 1], "mode": "Dashboard"}
                if agents:
                    nowhere["near"] = f"written on {agents}"
                done = {"id": _new_note({**nowhere, "text": body.get("text")}, agents)["id"], "counts": not agents}
            elif what == "settle":
                if agents:
                    raise ValueError(f"Not from {agents}, where agents work. Settle it on a computer of your own")
                with _notes_lock:
                    note = next((n for n in _read_notes() if n["id"] == body.get("id")), None)
                    if note is None:
                        raise ValueError("No such note")
                    note.pop("picture", None)
                    note["done"] = body.get("done") is True
                    _write_note_file(f"{note['id']}.json", (json.dumps(note, indent=2, ensure_ascii=False) + "\n").encode())
                done = {"id": note["id"], "done": note["done"]}
            else:
                done = dashboard.act(what, body, self.client_address[0], agents)
            log(6, f"Dashboard: {what} {json.dumps(done)}")
            self._send_json(200, {"ok": True, **done})
        except ValueError as exc:
            self._send_json(400, {"ok": False, "error": str(exc)})
        except OSError as exc:
            log(3, f"dashboard {what} not saved: {exc}")
            self._send_json(500, {"ok": False, "error": "It could not be saved"})

    def do_GET(self) -> None:
        self._handle_get_or_head()

    def do_HEAD(self) -> None:
        self._handle_get_or_head()

    def _agents(self) -> str:
        """The computer this comes from if only agents work there, else ""."""
        return dashboard.agents_at(self.client_address[0], self.connection.getsockname()[0])

    def _from_elsewhere(self) -> bool:
        """Agents act on notes, so no other website may write them."""
        origin = self.headers.get("Origin")
        return origin is not None and urlsplit(origin).netloc != self.headers.get("Host")

    def _from_home(self) -> bool:
        """From the home network, and asked for by a name of ours. Agents act on what is said here."""
        return dashboard.at_home(self.client_address[0]) and self._by_our_name()

    def _by_our_name(self) -> bool:
        """Asked for by an address or a name of ours: a website can point a name of its own at this computer."""
        host = self.headers.get("Host")
        try:
            ipaddress.ip_address(urlsplit("//" + (host or "")).hostname or "")
            return True
        except ValueError:
            return dashboard.by_name(host)

    def do_POST(self) -> None:
        raw_path = urlsplit(self.path).path

        if raw_path.startswith("/api/dashboard/"):
            self._dashboard_post(raw_path[len("/api/dashboard/"):])
            return
        if self._from_elsewhere() or not self._from_home():
            self.close_connection = True
            self._send_json(403, {"ok": False, "error": "Only from the game itself"})
            return

        note_at = NOTE_RE.match(raw_path)
        if raw_path == "/api/notes" or (note_at and not note_at[2]):
            if not self._from_home():
                self.close_connection = True
                self._send_json(403, {"ok": False, "error": "talking and notes work only at home"})
                return
            body = self._read_json_body(MAX_NOTE_BYTES)
            if body is None:
                self.close_connection = True
                return
            try:
                if note_at:
                    if agents := self._agents():
                        raise ValueError(f"Not from {agents}, where agents work. Settle it on a computer of your own")
                    with _notes_lock:
                        note = next((n for n in _read_notes() if n["id"] == int(note_at[1])), None)
                        if note is None:
                            self._send_json(404, {"ok": False, "error": "No such note"})
                            return
                        note.pop("picture", None)
                        note["done"] = body.get("done") is True
                        _write_note_file(f"{note['id']}.json", (json.dumps(note, indent=2, ensure_ascii=False) + "\n").encode())
                    self._send_json(200, {"ok": True, "note": note})
                else:
                    note = _new_note(body, self._agents())
                    log(6, f"Note {note['id']} left in {note['area']}")
                    self._send_json(201, {"ok": True, "note": note})
            except ValueError as exc:
                self._send_json(400, {"ok": False, "error": str(exc)})
            except OSError as exc:
                log(3, f"note not saved: {exc}")
                self._send_json(500, {"ok": False, "error": "The note could not be saved"})
            return

        if raw_path in ("/api/build", "/api/build/ask", "/api/build/here"):
            if not self._from_home():
                self.close_connection = True
                self._send_json(403, {"ok": False, "error": "building works only at home"})
                return
            body = self._read_json_body()
            if body is None:
                self.close_connection = True
                return
            try:
                if raw_path == "/api/build/ask":
                    self._send_json(200, {"ok": True, "here": build.ask()})
                elif raw_path == "/api/build/here":
                    build.answer(body, self.client_address[0])
                    self._send_json(200, {"ok": True})
                else:
                    self._send_json(200, build.change(body))
            except ValueError as exc:
                self._send_json(400, {"ok": False, "error": str(exc)})
            except OSError as exc:
                log(3, f"build not kept: {exc}")
                self._send_json(500, {"ok": False, "error": "It could not be kept"})
            return

        if raw_path == "/api/talk":
            if not self._from_home():
                self.close_connection = True
                self._send_json(403, {"ok": False, "error": "talking and notes work only at home"})
                return
            body = self._read_json_body(MAX_NOTE_BYTES)
            if body is None:
                self.close_connection = True
                return
            try:
                said = _say(body, self._agents())
                log(6, f"Talk {said['id']} from the game")
                self._send_json(201, {"ok": True, "id": said["id"]})
            except ValueError as exc:
                self._send_json(400, {"ok": False, "error": str(exc)})
            except OSError as exc:
                log(3, f"talk not saved: {exc}")
                self._send_json(500, {"ok": False, "error": "It could not be saved"})
            return

        if raw_path == "/api/bookmarks":
            body = self._read_json_body()
            if body is None:
                return
            try:
                pos = _parse_vec3(body.get("pos"), "pos")
                target = _parse_vec3(body.get("target"), "target")
            except ValueError as exc:
                self._send_json(400, {"ok": False, "error": str(exc)})
                return

            name = str(body.get("name") or "Scouted Shot").strip()[:80]
            biome = str(body.get("biome") or "world").strip()[:64]
            if not SLUG_RE.match(biome):
                biome = "world"
            note = str(body.get("note") or "").strip()[:400]

            bm = {
                "id": f"bm_{uuid.uuid4().hex[:10]}",
                "name": name or "Scouted Shot",
                "pos": pos,
                "target": target,
                "biome": biome,
                "note": note,
                "created_iso": utc_iso(),
            }
            try:
                with _bookmarks_lock:
                    bookmarks = _read_bookmarks_unlocked()
                    bookmarks.append(bm)
                    _write_bookmarks_unlocked(bookmarks)
                log(6, f"Saved camera bookmark {bm['id']} ({bm['name']})")
                self._send_json(201, {"ok": True, "bookmark": bm})
            except Exception as exc:
                log(3, f"Bookmark write error: {exc}")
                self._send_json(500, {"ok": False, "error": "Failed to save bookmark"})
            return

        self.close_connection = True
        self._send_json(404, {"ok": False, "error": "Unknown endpoint"})

    def do_DELETE(self) -> None:
        raw_path = urlsplit(self.path).path
        if self._from_elsewhere() or not self._from_home():
            self._send_json(403, {"ok": False, "error": "Only from the game itself"})
            return
        if raw_path.startswith("/api/bookmarks/"):
            bm_id = unquote(raw_path[len("/api/bookmarks/"):]).strip("/")
            if not bm_id or not SLUG_RE.match(bm_id):
                self._send_json(400, {"ok": False, "error": "Invalid bookmark id"})
                return
            try:
                with _bookmarks_lock:
                    bookmarks = _read_bookmarks_unlocked()
                    kept = [b for b in bookmarks if b.get("id") != bm_id]
                    if len(kept) == len(bookmarks):
                        self._send_json(404, {"ok": False, "error": "Bookmark not found"})
                        return
                    _write_bookmarks_unlocked(kept)
                log(6, f"Deleted camera bookmark {bm_id}")
                self._send_json(200, {"ok": True, "deleted": bm_id})
            except Exception as exc:
                log(3, f"Bookmark delete error: {exc}")
                self._send_json(500, {"ok": False, "error": "Failed to delete bookmark"})
            return

        self._send_json(404, {"ok": False, "error": "Unknown endpoint"})


class Server(ThreadingHTTPServer):
    request_queue_size = 64
    daemon_threads = True
    address_family = socket.AF_INET6 if ":" in settings.ADDRESS else socket.AF_INET


def main() -> None:
    if not settings.FOUND:
        sys.exit("There is no kitchen for this project yet. Make one: kitchen/new")
    os.umask(0o077)
    for folder in (NOTES_DIR, TALK_DIR, settings.PRIVATE):
        os.makedirs(folder, exist_ok=True)
    try:
        srv = Server((settings.ADDRESS, settings.PORT), Handler)
    except OSError as exc:
        sys.exit(f"{settings.ADDRESS}:{settings.PORT} cannot be had ({exc.strerror}). Another port: \"port\" in {settings.FILE}")
    log(6, f"{settings.NAME}: http://{'127.0.0.1' if settings.ADDRESS in ('0.0.0.0', '::') else settings.ADDRESS}:{settings.PORT}/dashboard")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
