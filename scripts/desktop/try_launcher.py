#!/usr/bin/env python3
"""Tries web/desktop/mindtide.py against a pretend kora, in a home folder of its own: no game, no graphics.
    python3 scripts/desktop/try_launcher.py"""
import gzip, hashlib, http.server, json, os, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LAUNCHER = open(os.path.join(HERE, "web/desktop/mindtide.py"), "rb").read()
top = tempfile.mkdtemp(prefix="mt-launcher-", dir=os.environ.get("TMPDIR"))
home = os.path.join(top, "home"); os.makedirs(home)
served, asked, hurt, sent = {}, [], {}, []
for name in ("kora", "other"):
    subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", os.path.join(top, name)], check=True)


def seal(raw, name="kora"):
    return subprocess.run(["ssh-keygen", "-q", "-Y", "sign", "-f", os.path.join(top, name), "-n", "mindtide-desktop"], input=raw, capture_output=True, check=True).stdout


def offer(d, by="kora"):
    raw = d if isinstance(d, bytes) else json.dumps(d).encode()
    served["/desktop/files.json"], served["/desktop/files.json.sig"] = raw, seal(raw, by)


packs, twins = True, {}


class Kora(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        how = hurt.get(self.path)
        if how == "elsewhere":
            self.send_response(302); self.send_header("Location", "/desktop/evil"); self.end_headers(); return
        data = served.get(self.path)
        if how == "deploy meanwhile":  # the answer is of the new one, and so is all that follows
            live("newer"); data = served[self.path]
        if data is None:
            self.send_error(404); return
        self.send_response(200)
        # As kora does: packed for whoever says it can unpack, and only what has a packed twin.
        if packs and "gzip" in self.headers.get("Accept-Encoding", "") and self.path.startswith(("/desktop/mindtide", "/assets/")):
            data = twins.get(self.path) or gzip.compress(data); self.send_header("Content-Encoding", "gzip")
        sent.append((self.path, self.headers.get("Accept-Encoding", ""), len(data)))
        self.send_header("Content-Length", str(len(data))); self.end_headers()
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
env = {"HOME": home, "PATH": stand + ":/usr/bin:/bin", "MINDTIDE_SERVER_TRY": f"http://127.0.0.1:{kora.server_port}",
       "MINDTIDE_KEY_TRY": open(os.path.join(top, "kora.pub")).read().strip()}
data = os.path.join(home, ".local/share/mindtide")
faults = 0


def check(what, good, more=""):
    global faults
    faults += not good
    print("ok   " if good else "FAIL ", what, "" if good else more)


def live(name, says="", launcher=None, **files):
    launcher = launcher or LAUNCHER
    program = f"#!/bin/sh\necho {name} $MINDTIDE_VERSION $MINDTIDE_SERVER $(cat assets/a/x.txt) >>$HOME/played\n{says}\n".encode()
    all_files = {"mindtide": program, "assets/a/x.txt": b"x", "assets/big.bin": b"b" * 300000, **{k.replace("__", "/"): v for k, v in files.items()}}
    listed = [{"path": p, "url": ("/desktop/" if p == "mindtide" else "/") + p, "size": len(d), "sha256": hashlib.sha256(d).hexdigest()} for p, d in all_files.items()]
    served.clear(); hurt.clear(); asked.clear()
    served.update({f["url"]: all_files[f["path"]] for f in listed})
    number = hashlib.sha256(json.dumps(listed).encode()).hexdigest()[:16]
    served["/desktop/mindtide.py"] = launcher
    offer({"version": number, "launcher": hashlib.sha256(launcher).hexdigest(), "files": listed})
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
live("older"); hurt["/desktop/mindtide"] = "deploy meanwhile"
code, said = go("install", stdin=LAUNCHER); check("a deploy during the very first download: fetched anew, not a word", code == 0 and "whole" not in said, said)
go(); check("and the new one plays", (played() or [""])[0].startswith("newer")); go("remove")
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

def of(path): return [s for s in sent if s[0] == path]
sent.clear(); live("packed", **{"assets/packed.bin": b"p" * 5_000_000}); go(); p = played(); s = of("/assets/packed.bin")
check("fetched packed, five megabytes in one small answer", p and p[0].startswith("packed") and len(s) == 1 and s[0][2] < 50_000, (p, s))
check("and unpacked right", open(os.path.join(data, "current/assets/packed.bin"), "rb").read() == b"p" * 5_000_000)
for what, twin in {"an old twin, of another file": gzip.compress(b"q" * 4000), "a twin cut short": gzip.compress(os.urandom(4000))[:900], "a twin that is no twin": b"nonsense" * 50, "a twin that unpacks to gigabytes": gzip.compress(b"\0" * 300_000_000)}.items():
    sent.clear(); live("twin", **{"assets/t.bin": what.encode() * 40}); twins["/assets/t.bin"] = twin
    code, said = go(); p = played(); s = of("/assets/t.bin")
    check(f"{what}: asked for again as it is", p and p[0].startswith("twin") and [a for _, a, _ in s] == ["gzip", "identity"], (p, s, said))
    check("  and whole", open(os.path.join(data, "current/assets/t.bin"), "rb").read() == what.encode() * 40); twins.clear()
store = os.path.join(data, "shaders"); tell_store = 'echo "store $__GL_SHADER_DISK_CACHE_PATH $__GL_SHADER_DISK_CACHE_SIZE" >>$HOME/played; [ -d "$__GL_SHADER_DISK_CACHE_PATH" ] && echo made >"$__GL_SHADER_DISK_CACHE_PATH/x"'
live("store", says=tell_store); go(); p = played(); check("a shader store of the game's own, there before the start", p[1:] == [f"store {store} {100 << 20}"] and os.path.isfile(os.path.join(store, "x")), p)
live("store2"); go(); played(); check("it outlives a new version", os.path.isfile(os.path.join(store, "x")))
env["__GL_SHADER_DISK_CACHE_PATH"] = "/elsewhere"; live("store3", says=tell_store); go(); p = played(); check("the owner's own place for it stays", p[1:] == ["store /elsewhere "], p); del env["__GL_SHADER_DISK_CACHE_PATH"]
packs = False; sent.clear(); live("plain", **{"assets/plain.bin": b"n" * 9000}); go(); p = played()
check("a kora that packs nothing", p and p[0].startswith("plain") and len(of("/assets/plain.bin")) == 1, p); packs = True
live("three"); go(); played()

good = json.loads(served["/desktop/files.json"])
def listing(change):
    d = json.loads(json.dumps(good)); d["version"] = "f" * 16; change(d); offer(d)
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
offer(b"<html>"); code, said = go(); check("list refused: not JSON", bool(played()) and "makes no sense" in said, said)

number = live("false"); d = json.loads(served["/desktop/files.json"]); offer(d, by="other"); code, said = go(); p = played()
check("signed by somebody else: refused", p and p[0].startswith("three") and "signature" in said, (p, said))
offer(d); d["files"][0]["sha256"] = "0" * 64; served["/desktop/files.json"] = json.dumps(d).encode(); code, said = go(); p = played()
check("changed after signing: refused", p and p[0].startswith("three") and "signature" in said, (p, said))
served.pop("/desktop/files.json.sig"); code, said = go(); p = played(); check("not signed at all: refused", p and p[0].startswith("three"), (p, said))

live("false"); slow = os.path.join(stand, "ssh-keygen"); open(slow, "w").write("#!/bin/sh\nexec sleep 60\n"); os.chmod(slow, 0o755)
code, said = go(wait=60); p = played(); check("ssh-keygen hangs: the one that is here plays", p and p[0].startswith("three"), (p, said)); os.unlink(slow)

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
starts = os.path.join(home, ".local/state/mindtide/starts.log"); os.makedirs(os.path.dirname(starts), exist_ok=True)
live("six", says=f"echo '1 running for 10 s' >>{starts}; sleep 2; echo $(date +%s) left as it should be >>{starts}; sleep 3")
a = subprocess.Popen([sys.executable, os.path.join(data, "launcher.py")], env=env, stderr=subprocess.DEVNULL); time.sleep(1.5); began = time.time()
code, said = go("link", "mindtide://start"); check("a game that runs, with a journal: told at once", code == 0 and "already" in said and time.time() - began < 1, (said, time.time() - began))
time.sleep(1.5); code, said = go("link", "mindtide://start"); a.wait(); check("clicked again while it is closing: it waits, then plays", code == 0 and "already" not in said and len(played()) == 2, said)
open(starts, "w").write(f"{int(time.time()) - 600} left as it should be\n"); live("six", says="sleep 3")
a = subprocess.Popen([sys.executable, os.path.join(data, "launcher.py")], env=env, stderr=subprocess.DEVNULL); time.sleep(1.5); began = time.time()
code, said = go("link", "mindtide://start"); check("last closed long ago, and now busy: told at once", "already" in said and time.time() - began < 1, said); a.wait(); played()
os.unlink(starts)
live("six", launcher=b"def broken(:\n"); go(); played(); check("a broken launcher is not taken", open(os.path.join(data, "launcher.py"), "rb").read() == LAUNCHER)
for how, bad in (("on its first line", LAUNCHER.replace(b"import zlib\n", b"import zlib\nimport nothing_of_that_name\n")),
                 ("only when it would play", LAUNCHER.replace(b'    if "__GL_SHADER_DISK_CACHE_PATH" in os.environ:', b"    if NOWHERE:")),
                 ("by never ending", LAUNCHER.replace(b"def rehearse() -> int:\n", b"def rehearse() -> int:\n    time.sleep(99)\n")),
                 ("by believing another key", LAUNCHER.replace(b'KEY = os.environ.get("MINDTIDE_KEY_TRY", ', b'KEY = ("ssh-ed25519 AAAA" or '))):
    assert bad != LAUNCHER and compile(bad, "bad", "exec"); live("six", launcher=bad); go(wait=60); ok = len(played()) == 1
    check(f"a launcher that breaks {how} is not taken, and the game played", ok and open(os.path.join(data, "launcher.py"), "rb").read() == LAUNCHER)
live("six", launcher=LAUNCHER); served["/desktop/files.json.sig"] = seal(b"another list"); screen()
r = subprocess.run([sys.executable, os.path.join(data, "launcher.py"), "rehearse"], env=env, capture_output=True); check("a rehearsal that fails shows the player nothing", r.returncode == 1 and not screen(), r.stderr)
check("and the log says why", "nothing_of_that_name" in open(os.path.join(data, "launcher.log")).read())
open(os.path.join(data, "launcher.py"), "w").write("broken("); live("six"); code, said = go(); check("were it broken all the same", code != 0 and not played())
code, said = go("install", stdin=LAUNCHER); go(); check("the line of the install page mends it", len(played()) == 1, said)
newer = LAUNCHER.replace(b"# the end\n", b"# newer\n# the end\n"); live("six"); served["/desktop/mindtide.py"] = newer; go(); played()
check("a newer launcher that was not signed is not taken", open(os.path.join(data, "launcher.py"), "rb").read() == LAUNCHER)
live("six", launcher=newer); go(); played(); check("a newer launcher is", b"# newer" in open(os.path.join(data, "launcher.py"), "rb").read())

# Test versions: the same install, a list of their own under /preview.
moment = [1000]
def test(name, says="", on=("island",), by="kora", version=None, when=None):
    moment[0] += 1
    program = f"#!/bin/sh\necho {name} [$MINDTIDE_VERSION] $MINDTIDE_TEST $MINDTIDE_ON $(cat assets/a/x.txt) >>$HOME/played\n{says}\n".encode()
    files = {"mindtide": program, "assets/a/x.txt": b"x", "assets/big.bin": b"b" * 300000}
    listed = [{"path": p, "url": ("/preview/desktop/" if p == "mindtide" else "/preview/") + p, "size": len(d), "sha256": hashlib.sha256(d).hexdigest()} for p, d in files.items()]
    served.update({f["url"]: files[f["path"]] for f in listed}); asked.clear()
    number = version or hashlib.sha256(program).hexdigest()[:16]
    raw = json.dumps({"version": number, "launcher": "0" * 64, "when": when or moment[0], "on": list(on), "files": listed}).encode()
    served["/preview/desktop/files.json"], served["/preview/desktop/files.json.sig"] = raw, seal(raw, by)
    return number
def off(): [served.pop(k) for k in list(served) if k.startswith("/preview")]
kept, before = os.path.join(home, ".config/mindtide"), os.path.join(data, "settings-before-test")
os.makedirs(kept); open(os.path.join(kept, "settings.json"), "w").write("mine"); open(os.path.join(kept, "passcode"), "w").write("1")
code, said = go("link", "mindtide://test"); p = played(); check("TEST and nothing to test: live, in plain words", p and p[0].startswith("six") and "no test version" in said, (p, said))
number = test("t1"); code, said = go("link", "mindtide://test"); p = played()
check("TEST: fetched, with its switch and number, and it asks for no live version", code == 0 and p == [f"t1 [] {number} island x"], (p, said))
check("what is the same as in live is not fetched", "/preview/assets/big.bin" not in asked, asked)
check("the screen says which it is", any(f"Test version {number[:7]}" in l for l in screen()))
check("the settings were copied first, not the passcode", os.listdir(before) == ["settings.json"], os.listdir(before) if os.path.isdir(before) else "")
open(os.path.join(kept, "settings.json"), "w").write("changed by a test")
go("link"); p = played(); check("the menu entry stays on test versions", p and p[0].startswith("t1"), p)
test("t2"); go("link"); p = played(); check("and fetches a newer one by itself", p and p[0].startswith("t2"), p)
check("one test version is kept", sum(n.startswith("test-") for n in os.listdir(os.path.join(data, "versions"))) == 1)
now = live("seven"); test("t2"); go("link", "mindtide://start"); p = played(); check("PLAY: back to live, and the newest", p and p[0].startswith(f"seven {now}"), p)
go("link"); check("and the menu entry too", (played() or [""])[0].startswith("seven"))
go("previous"); check("the live version before is still there", (played() or [""])[0].startswith("six"))
go("link", "mindtide://test"); played(); check("the first copy of the settings stays", open(os.path.join(before, "settings.json")).read() == "mine")
test("t3", says="exit 3"); code, said = go("link"); played(); check("a test version that does not start says how to get back", code == 3 and "PLAY" in said, said)
hurt["/desktop/files.json"] = hurt["/preview/desktop/files.json"] = "altered"
code, said = go("link", "mindtide://start"); p = played(); check("and back it goes, even if kora hands out nonsense", p and p[0].startswith("seven"), (p, said)); hurt.clear()
go("link", "mindtide://test"); played(); test("t4", by="other"); code, said = go("link"); p = played(); check("a test version signed by somebody else: refused", p and p[0].startswith("t3") and "signature" in said, (p, said))
swap = {k: served[k] for k in served if k.startswith("/desktop/files")}
for k, v in swap.items(): served["/preview" + k] = v
code, said = go("link"); p = played(); check("the live list handed out as a test: refused", p and p[0].startswith("t3") and "makes no sense" in said, (p, said))
test("t3"); go("link", "mindtide://start"); played()
for k in swap: served[k] = served["/preview" + k]
code, said = go("link"); p = played(); check("a test list handed out as live: refused", p and p[0].startswith("seven") and "makes no sense" in said, (p, said)); served.update(swap)
test("t5", on=["island; rm -rf"]); code, said = go("link", "mindtide://test"); p = played(); check("a switch that is no name: refused", "makes no sense" in said and p and p[0].startswith("t3"), (p, said))
test("t6", says="[ -e $HOME/twice ] || { : >$HOME/twice; exit 75; }"); go("link"); p = played(); check("75 in a test version: a test version again", len(p) == 2 and all(l.startswith("t6") for l in p), p)
old = {k: v for k, v in served.items() if k.startswith("/preview")}; test("t7"); go("link"); played(); served.update(old)
code, said = go("link"); p = played(); check("an old test list, signed and all, handed out again: refused", p and p[0].startswith("t7") and "older" in said, (p, said))
off(); go("link"); played(); served.update(old); code, said = go("link", "mindtide://test"); p = played(); check("and also after a time without any", p and p[0].startswith("seven") and "older" in said, (p, said))
test("t6", when="soon"); code, said = go("link", "mindtide://test"); p = played(); check("a test list without a time: refused", p and p[0].startswith("seven") and "makes no sense" in said, (p, said))
test("t7"); go("link", "mindtide://test"); played(); off(); code, said = go("link"); p = played(); check("the offer is over: live again by itself", p and p[0].startswith("seven") and "Back to the live game" in said, (p, said))
test("t6"); go("link"); check("and it stays so when there is another", (played() or [""])[0].startswith("seven"))
live("seven"); test("t8", says="sleep 3"); a = subprocess.Popen([sys.executable, os.path.join(data, "launcher.py"), "test"], env=env, stderr=subprocess.DEVNULL); time.sleep(1.5)
code, said = go("link", "mindtide://start"); check("PLAY while a test version runs: close it first", "Close it first, then press PLAY" in said, said)
code, said = go("link", "mindtide://test"); check("TEST while it runs: already running, no more", "already" in said and "Close" not in said, said); a.wait(); played()
test("t6"); go("test"); check("`mindtide test` in a terminal", (played() or [""])[0].startswith("t6"))
live("eight"); test("t6"); code, said = go("previous"); check("previous is always the live game's", (played() or [""])[0].startswith("six"), said)
go("live"); check("`mindtide live` too", (played() or [""])[0].startswith("eight")); go("test"); played()
kora.shutdown(); kora.server_close()
code, said = go("link"); check("kora away, on test: the test version that is here", (played() or [""])[0].startswith("t6"), said)
code, said = go("link", "mindtide://start"); check("kora away: back to live all the same", (played() or [""])[0].startswith("eight"), said)
code, said = go(); check("kora away: plays what is here", bool(played()) and "does not answer" in said, said)
os.makedirs(os.path.join(home, ".config/mindtide"), exist_ok=True); open(os.path.join(home, ".config/mindtide/passcode"), "w").write("1")
code, said = go("remove"); check("removed, settings stay", code == 0 and not os.path.exists(data) and os.path.isfile(os.path.join(home, ".config/mindtide/passcode")), said)
print("LAUNCHER OK" if not faults else f"{faults} FAILED", "in", top)
sys.exit(bool(faults))
