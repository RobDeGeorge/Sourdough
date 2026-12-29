"""What is different from one project to the next, all of it in one file: `settings.json`, made by `kitchen/new`.

It lies beside this one and outside git, so nothing of a house, a network or a crew gets into the repository. What every
key means: `settings.example.json` and the README. Without the file the dashboard shows the name of the folder and lets
in nobody but this computer, and the tools in `scripts/` do what they did before there was a kitchen.
"""
import ipaddress
import json
import os
import re

HERE = os.path.dirname(os.path.realpath(__file__))


def _root() -> str:
    """The project's main folder, also when this copy is a worktree of it: the settings lie only there."""
    top = os.path.dirname(HERE)
    try:
        with open(os.path.join(top, ".git"), encoding="utf-8") as fh:
            m = re.match(r"gitdir: (.+)/\.git/worktrees/[^/\n]+\s*$", fh.read())
        return m[1] if m and os.path.isdir(m[1]) else top
    except OSError:
        return top


ROOT = _root()
FILE = os.environ.get("KITCHEN_SETTINGS") or next((f for f in (os.path.join(HERE, "settings.json"), os.path.join(ROOT, "kitchen", "settings.json")) if os.path.isfile(f)),
                                                  os.path.join(ROOT, "kitchen", "settings.json"))


def _load() -> dict | None:
    try:
        with open(FILE, encoding="utf-8") as fh:
            told = json.load(fh)
    except FileNotFoundError:
        return None
    except ValueError as exc:
        raise SystemExit(f"{FILE} is not good JSON: {exc}")
    if not isinstance(told, dict):
        raise SystemExit(f"{FILE} should be one object: {{...}}")
    return told


_said = _load()
FOUND = _said is not None
TOLD = _said or {}
NAME = str(TOLD.get("name") or os.path.basename(ROOT)).strip()[:60]
SLUG = re.sub(r"[^a-z0-9]+", "-", NAME.lower()).strip("-") or "project"


def _folder(key: str, otherwise: str) -> str:
    """A folder out of the settings; one that is not absolute is counted from the project."""
    return os.path.normpath(os.path.join(ROOT, os.path.expanduser(str(TOLD.get(key) or otherwise))))


DATA = _folder("data", ROOT + "-kitchen")
WORK = _folder("work", ROOT + "-work")
PREVIEW = os.path.join(DATA, "preview")
PRIVATE = os.path.join(DATA, "private")  # the seal, and what is only counted or kept for speed
LOGS = _folder("sessions", os.path.join("~", ".claude", "projects", re.sub(r"[^A-Za-z0-9]", "-", ROOT)))

ADDRESS = str(TOLD.get("address") or "127.0.0.1")
PORT = int(TOLD.get("port") or 8810)


def _nets() -> list:
    nets = [ipaddress.ip_network(n) for n in ("127.0.0.0/8", "::1/128")]
    for one in TOLD.get("home") or []:
        try:
            nets.append(ipaddress.ip_network(str(one)))
        except ValueError as exc:
            raise SystemExit(f'{FILE}: "home" takes networks like 10.0.0.0/24: {exc}')
    return nets


HOME = _nets()
# What the page may be called. A website can point a name of its own at this computer, and would pass for our page.
NAMES = {"127.0.0.1", "localhost", "::1", *(str(n).lower() for n in TOLD.get("names") or [])}
LINKS = [{"name": str(l.get("name") or "")[:30], "url": str(l.get("url") or "")} for l in TOLD.get("links") or []
         if isinstance(l, dict) and re.match(r"https?://", str(l.get("url") or ""))]


def _machines() -> list[dict]:
    """This computer first. Another one is asked how it is only if it has an "ssh"."""
    out = []
    for m in TOLD.get("machines") or [{"name": "this computer", "does": "everything"}]:
        name = str(m.get("name") or "").strip()
        if not name or any(o["name"] == name for o in out):
            raise SystemExit(f'{FILE}: every one of the "machines" needs a name of its own')
        if out and m.get("agents_only") is True and not m.get("cards"):
            raise SystemExit(f'{FILE}: {name} is "agents_only" and needs "cards", its network card (ip link): an address alone may change, and what is pressed there would count')
        out.append({"name": name[:30], "does": str(m.get("does") or "")[:80], "ssh": str(m.get("ssh") or ""), "user": str(m.get("user") or ""),
                    "cards": [str(c).lower() for c in m.get("cards") or []], "addresses": [str(a) for a in m.get("addresses") or []],
                    "agents_only": m.get("agents_only") is True, "toggle": m.get("toggle") is True,
                    "commands": [str(c) for c in m.get("commands") or ([] if out else ["mt"])]})
    return out


MACHINES = _machines()
THIS = MACHINES[0]["name"]


def _agents() -> list[dict]:
    out = []
    for a in TOLD.get("agents") or []:
        name = str(a.get("name") or "")
        if not re.fullmatch(r"[a-z][a-z0-9-]{1,23}", name):
            raise SystemExit(f'{FILE}: an agent\'s "name" is small letters, digits and "-", as in scripts/board --as NAME: {name!r}')
        out.append({"name": name, "called": str(a.get("called") or name)[:40], "role": str(a.get("role") or "")[:60], "sessions": [str(s) for s in a.get("sessions") or []],
                    "command": str(a.get("command") or ""), "color": a.get("color") if re.fullmatch(r"#[0-9a-fA-F]{6}", str(a.get("color") or "")) else None,
                    "orchestrator": a.get("orchestrator") is True and not any(o["orchestrator"] for o in out)})
    return out


AGENTS = _agents()
ORCHESTRATOR = next((a["name"] for a in AGENTS if a["orchestrator"]), "")


def place(what: str, otherwise: str) -> str:
    """For the tools in scripts/: a place in this project's data, or `otherwise` where there is no settings file."""
    return os.path.join(DATA, what).rstrip("/") if FOUND else otherwise


def server(otherwise: str) -> str:
    return f"http://127.0.0.1:{PORT}" if FOUND else otherwise


def for_page() -> dict:
    """What the page may know: names and links, no folder and no address."""
    return {"name": NAME, "links": LINKS, "this": THIS, "machines": [{k: m[k] for k in ("name", "does", "toggle", "agents_only")} for m in MACHINES],
            "agents": [{k: a[k] for k in ("name", "called", "role", "color", "orchestrator")} for a in AGENTS]}
