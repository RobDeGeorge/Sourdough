#!/usr/bin/env python3
"""Tries web/desktop/mindtide.py against a pretend kora, in a home folder of its own: no game, no graphics.
    python3 scripts/desktop/try_launcher.py"""
import hashlib, http.server, json, os, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LAUNCHER = open(os.path.join(HERE, "web/desktop/mindtide.py"), "rb").read()
top = tempfile.mkdtemp(prefix="mt-launcher-", dir=os.environ.get("TMPDIR"))
home = os.path.join(top, "home"); os.makedirs(home)
served, asked, hurt = {}, [], {}


class Kora(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        how = hurt.get(self.path)
        if how == "elsewhere":
            self.send_response(302); self.send_header("Location", "/desktop/evil"); self.end_headers(); return
        data = served.get(self.path)
        if data is None:
            self.send_error(404); return
        self.send_response(200); self.send_header("Content-Length", str(len(data))); self.end_headers()
        if how == "breaks once":
            del hurt[self.path]; self.wfile.write(data[:len(data) // 2]); self.connection.close(); return
        if how == "slow":
            for i in range(0, len(data), 400_000): self.wfile.write(data[i:i + 400_000]); time.sleep(0.5)
            return
        self.wfile.write(data if how != "altered" else b"x" * len(data))

    def log_message(self, *_): pass


kora = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Kora)
threading.Thread(target=kora.serve_forever, daemon=True).start()
# Stand-ins that write down what would have been on the screen.
stand = os.path.join(top, "bin"); os.makedirs(stand)
for name, end in (("notify-send", "[ -e $HOME/no-messages ] && exit 1; echo 41"), ("hyprctl", ""), ("zenity", ""), ("kdialog", "")):
    with open(os.path.join(stand, name), "w") as f: f.write(f'#!/bin/sh\necho "{name} $*" >>$HOME/screen\n{end}\n')
    os.chmod(os.path.join(stand, name), 0o755)
env = {"HOME": home, "PATH": stand + ":/usr/bin:/bin", "MINDTIDE_SERVER_TRY": f"http://127.0.0.1:{kora.server_port}"}
data = os.path.join(home, ".local/share/mindtide")
faults = 0


def check(what, good, more=""):
    global faults
    faults += not good
    print("ok   " if good else "FAIL ", what, "" if good else more)


def live(name, says="", **files):
    program = f"#!/bin/sh\necho {name} $MINDTIDE_VERSION $MINDTIDE_SERVER $(cat assets/a/x.txt) >>$HOME/played\n{says}\n".encode()
    all_files = {"mindtide": program, "assets/a/x.txt": b"x", "assets/big.bin": b"b" * 300000, **{k.replace("__", "/"): v for k, v in files.items()}}
    listed = [{"path": p, "url": ("/desktop/" if p == "mindtide" else "/") + p, "size": len(d), "sha256": hashlib.sha256(d).hexdigest()} for p, d in all_files.items()]
    served.clear(); hurt.clear(); asked.clear()
    served.update({f["url"]: all_files[f["path"]] for f in listed})
    number = hashlib.sha256(json.dumps(listed).encode()).hexdigest()[:16]
    served["/desktop/files.json"] = json.dumps({"version": number, "files": listed}).encode()
    served["/desktop/mindtide.py"] = LAUNCHER
    served["/desktop/mindtide.svg"] = b"<svg/>"
    return number


def go(*words, stdin=None, wait=30):
    command = [sys.executable, "-", *words] if stdin else [sys.executable, os.path.join(data, "launcher.py"), *words]
    r = subprocess.run(command, input=stdin, env=env, capture_output=True, timeout=wait)
    return r.returncode, r.stderr.decode()


def screen():
    try:
        lines = open(os.path.join(home, "screen")).read().splitlines(); os.unlink(os.path.join(home, "screen")); return lines
    except OSError: return []


def played():
    try:
        lines = open(os.path.join(home, "played")).read().splitlines(); os.unlink(os.path.join(home, "played")); return lines
    except OSError: return []


code, said = go("install", stdin=LAUNCHER)
check("kora without anything: a plain word, nothing installed", code == 1 and "does not answer" in said and not os.path.exists(data), said)
one = live("one")
code, said = go("install", stdin=LAUNCHER)
check("install", code == 0 and os.path.isfile(os.path.join(data, "current/mindtide")), said)
desktop = open(os.path.join(home, ".local/share/applications/mindtide.desktop")).read()
check("the link is registered", "x-scheme-handler/mindtide" in desktop and "link %u" in desktop)
code, said = go("link", "mindtide://start"); p = played()
check("the button starts it, with version, server and files", code == 0 and p == [f"one {one} {env['MINDTIDE_SERVER_TRY']} x"], (said, p))
check("nothing fetched twice", "/assets/big.bin" not in asked[len(asked) - 2:], asked)
for bad in ("mindtide://remove", "mindtide://start?server=http://elsewhere", "mindtide://start/../../x", "file:///etc/passwd", "--help"):
    code, said = go("link", bad)
    check(f"refused: {bad}", code == 1 and not played() and os.path.isdir(data), said)
r = subprocess.run([os.path.join(home, ".local/bin/mindtide")], env=env, capture_output=True); check("`mindtide` in a terminal", r.returncode == 0 and len(played()) == 1, r.stderr)

two = live("two", assets__a__x="new".encode())
go(); p = played()
check("a new version is fetched and played", p and p[0].startswith(f"two {two}"), p)
check("only what changed", "/assets/big.bin" not in asked and "/desktop/mindtide" in asked, asked)
go("previous"); check("the version before still plays", (played() or [""])[0].startswith("one"))
three = live("three"); hurt["/desktop/mindtide"] = "altered"
code, said = go(); p = played()
check("an altered file is not taken, the old one plays", p and p[0].startswith("two") and "did not arrive whole" in said, (p, said))
check("nothing left lying about", not [n for n in os.listdir(os.path.join(data, "versions")) if n.startswith("new-")])
live("three"); hurt["/desktop/mindtide"] = "elsewhere"
go(); check("not sent elsewhere for the program", (played() or [""])[0].startswith("two") and "/desktop/evil" not in asked)
live("three"); hurt["/desktop/mindtide"] = "breaks once"
go(); check("a connection that breaks is tried again", (played() or [""])[0].startswith("three"))
check("two versions are kept, no more", len(os.listdir(os.path.join(data, "versions"))) == 2)

good = json.loads(served["/desktop/files.json"])
def listing(change):
    d = json.loads(json.dumps(good)); d["version"] = "f" * 16; change(d); served["/desktop/files.json"] = json.dumps(d).encode()
for what, change in {
    "a path out of the folder": lambda d: d["files"][1].update(path="assets/../../../../.bashrc", url="/assets/../../../../.bashrc"),
    "an absolute path": lambda d: d["files"][1].update(path="/etc/x"),
    "a hidden file": lambda d: d["files"][1].update(path="assets/.x", url="/assets/.x"),
    "another place on the web": lambda d: d["files"][1].update(url="http://elsewhere/x"),
    "a version that is a path": lambda d: d.update(version="../../x"),
    "a huge size": lambda d: d["files"][1].update(size=1 << 50),
    "no program": lambda d: d["files"].pop(0),
    "not a list": lambda d: d.update(files=7)}.items():
    listing(change); code, said = go(); p = played()
    check(f"list refused: {what}", p and p[0].startswith("three") and "makes no sense" in said, (p, said))
served["/desktop/files.json"] = b"<html>"; code, said = go(); check("list refused: not JSON", bool(played()) and "makes no sense" in said, said)

# The game asks for the new version: 75. First time only, or it would go on for ever.
live("four", says="[ -e $HOME/again ] || { : >$HOME/again; exit 75; }")
go(); p = played(); check("75: fetched and started again", len(p) == 2, p)
os.unlink(os.path.join(home, "again")); live("four", says="[ -e $HOME/again ] || { : >$HOME/again; exit 75; }"); served.pop("/desktop/files.json")
go(); p = played(); check("75 and nothing to fetch: the one that is here starts again", len(p) == 2, p)
live("five", says="echo it broke >&2; exit 3"); code, said = go(); played()
check("a crash is told, with the way back", code == 3 and "mindtide previous" in said and "it broke" in open(os.path.join(data, "last.log")).read(), said)
said = screen(); check("the crash is on the screen, without a terminal", any("notify-send" in l and "critical" in l and "(3)" in l for l in said), said)
open(os.path.join(home, "no-messages"), "w").close(); go(); played(); said = screen()
check("nobody shows messages: Hyprland is asked", any(l.startswith("hyprctl notify 3") for l in said), said); os.unlink(os.path.join(home, "no-messages"))
check("the launcher keeps a log of its own", "it ended with 3" in open(os.path.join(data, "launcher.log")).read() and os.path.isfile(os.path.join(data, "before.log")))
icon = os.path.join(home, ".local/share/icons/hicolor/scalable/apps/mindtide.svg"); check("icon", open(icon).read() == "<svg/>" and "Icon=mindtide" in desktop)
open(icon, "w").write("mine"); go("install", stdin=LAUNCHER); check("an icon that was there stays", open(icon).read() == "mine")
hurt["/assets/slow.bin"] = "slow"; live("slow", **{"assets/slow.bin": b"s" * 4_000_000}); hurt["/assets/slow.bin"] = "slow"; screen(); go(); played(); said = screen()
check("a long download is seen going on, in one message", sum("int:value" in l and "-r 41" in l for l in said) >= 1, said)
live("six", says="sleep 3"); a = subprocess.Popen([sys.executable, os.path.join(data, "launcher.py")], env=env, stderr=subprocess.DEVNULL); time.sleep(1.5)
code, said = go("link", "mindtide://start"); check("a second click starts nothing", code == 0 and "already" in said, said); a.wait(); check("one game only", len(played()) == 1)
served["/desktop/mindtide.py"] = b"def broken(:\n"; go(); played(); check("a broken launcher is not taken", open(os.path.join(data, "launcher.py"), "rb").read() == LAUNCHER)
served["/desktop/mindtide.py"] = LAUNCHER.replace(b"# the end\n", b"# newer\n# the end\n"); go(); played(); check("a newer launcher is", b"# newer" in open(os.path.join(data, "launcher.py"), "rb").read())
kora.shutdown(); kora.server_close()
code, said = go(); check("kora away: plays what is here", bool(played()) and "does not answer" in said, said)
os.makedirs(os.path.join(home, ".config/mindtide")); open(os.path.join(home, ".config/mindtide/passcode"), "w").write("1")
code, said = go("remove"); check("removed, settings stay", code == 0 and not os.path.exists(data) and os.path.isfile(os.path.join(home, ".config/mindtide/passcode")), said)
print("LAUNCHER OK" if not faults else f"{faults} FAILED", "in", top)
sys.exit(bool(faults))
