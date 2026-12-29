#!/usr/bin/env python3
"""Mindtide on this computer: brings the game up to date and starts it.

Install, once per computer, as yourself and not as root:
    curl -fsS http://192.168.0.165:8800/desktop/mindtide.py | python3 - install

Afterwards the button in Bigfoot's Cave starts it, or the menu, or `mindtide` in a terminal:
    mindtide              bring it up to date, then play: the live game, or test versions after `mindtide test`
    mindtide test         from now on play the test versions, if there is one
    mindtide live         back to the live game
    mindtide update       only bring it up to date
    mindtide previous     play the version before this one, without fetching anything
    mindtide remove       take the game off this computer; settings and passcode stay

Everything lies in ~/.local/share/mindtide. What the game remembers, in ~/.config/mindtide, is the
game's own: nothing here writes or removes it. It is only copied, once, before the first test version, to
~/.local/share/mindtide/settings-before-test. Python's own library only.
"""
import fcntl
import hashlib
import http.client
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import zlib

# The one place the game comes from. Only somebody who starts this by hand can name another, for trying
# it out: a link cannot, see `main`.
SERVER = os.environ.get("MINDTIDE_SERVER_TRY", "http://192.168.0.165:8800")

# The list of files is signed on kora, and this is the half of the key that proves it. So nobody in the house who
# pretends to be kora can hand us a program. It does not cover the very first install, which brings this line along.
KEY = os.environ.get("MINDTIDE_KEY_TRY", "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDXqGihuFAp1MJCSvi2iN/P2p416DHLCegbdHaxV+rjF")

HOME = os.path.expanduser("~")
DATA = os.path.join(os.environ.get("XDG_DATA_HOME") or os.path.join(HOME, ".local/share"), "mindtide")
MENU = os.path.join(os.environ.get("XDG_DATA_HOME") or os.path.join(HOME, ".local/share"), "applications")
BIN = os.path.join(HOME, ".local/bin/mindtide")
VERSIONS = os.path.join(DATA, "versions")
CURRENT = os.path.join(DATA, "current")  # a link to one of the versions
PREVIOUS = os.path.join(DATA, "previous")
TEST = os.path.join(DATA, "test")  # the same for the test version; the live one stays where it is meanwhile
NEWEST_TEST = os.path.join(DATA, "newest-test")  # when the newest test version seen here was put on offer
ON_TEST = os.path.join(DATA, "on-test")  # a file that is there while test versions are played
SETTINGS = os.path.join(os.environ.get("XDG_CONFIG_HOME") or os.path.join(HOME, ".config"), "mindtide")
SETTINGS_BEFORE = os.path.join(DATA, "settings-before-test")
LAUNCHER = os.path.join(DATA, "launcher.py")
LOG = os.path.join(DATA, "last.log")  # what the game said, this time
LOG_BEFORE = os.path.join(DATA, "before.log")  # and the time before
STORY = os.path.join(DATA, "launcher.log")  # what the launcher did
SHADERS = os.path.join(DATA, "shaders")  # what the graphics card's driver has made of the game's drawing programs
ICON = os.path.join(os.path.dirname(MENU), "icons/hicolor/scalable/apps/mindtide.svg")

PROGRAM = "mindtide"
STARTS = os.path.join(os.environ.get("XDG_STATE_HOME") or os.path.join(HOME, ".local/state"), "mindtide/starts.log")  # the game's own journal
AGAIN = 75  # how the game says: fetch the new version and start me again
MOST_FILES, MOST_BYTES = 2000, 4 << 30
# What may be in a version: the program, and plain names under assets/.
PATH = re.compile(r"(?:mindtide|assets(?:/[A-Za-z0-9_][A-Za-z0-9_.-]*)+)")
SUM = re.compile(r"[0-9a-f]{64}")
VERSION = re.compile(r"[0-9a-f]{7,64}")
SWITCH = re.compile(r"[a-z][a-z0-9_]{0,40}")


class Trouble(Exception):
    """Something to tell the player, in words."""


class NoTest(Trouble):
    """There is no test version on offer."""


class NoUse(Trouble):
    """The same, and trying again a moment later changes nothing."""


def note(words: str) -> None:
    """Into the launcher's own log, and onto the disk at once: a computer that freezes swallows the rest."""
    try:
        if not os.path.isdir(DATA):
            return
        if os.path.exists(STORY) and os.path.getsize(STORY) > 500_000:
            os.replace(STORY, STORY + ".old")
        with open(STORY, "a") as out:
            out.write(time.strftime("%Y-%m-%d %H:%M:%S ") + words + "\n")
            out.flush()
            os.fsync(out.fileno())
    except OSError:
        pass


bubble = ""  # the number of our message on the screen, so that the next one takes its place


def show(words: str, serious: bool = False, share: int | None = None) -> None:
    """On the screen, for whoever started this from a button or a menu and has no terminal."""
    global bubble
    ways = []
    if shutil.which("notify-send"):
        ways.append(["notify-send", "-p", "-a", "Sourdough", "-i", "mindtide", "-u", "critical" if serious else "normal"]
                    + (["-r", bubble] if bubble else []) + (["-h", f"int:value:{share}"] if share is not None else []) + ["Sourdough", words])
    if share is None:
        if shutil.which("hyprctl"):
            ways.append(["hyprctl", "notify", "3" if serious else "1", "15000" if serious else "6000", "0", "Sourdough: " + words])
        if serious:
            ways += [[w, *how] for w, how in (("zenity", ["--error", "--title=Sourdough", "--text=" + words]), ("kdialog", ["--title", "Sourdough", "--error", words])) if shutil.which(w)]
    for way in ways:
        try:
            # A window waits to be closed; the others answer at once, or nobody is there to show it.
            r = subprocess.run(way, capture_output=True, text=True, timeout=600 if way[0] in ("zenity", "kdialog") else 4, check=False)
        except (OSError, subprocess.SubprocessError):
            continue
        if r.returncode == 0:
            if way[0] == "notify-send" and r.stdout.strip().isdigit():
                bubble = r.stdout.strip()
            return


def tell(words: str, serious: bool = False) -> None:
    note(words)
    print(words, file=sys.stderr, flush=True)
    if not sys.stderr.isatty():
        show(words, serious)


# What a kora that is off, away or halfway through an answer looks like from here.
AWAY = (urllib.error.URLError, TimeoutError, ConnectionError, http.client.HTTPException)


class Stay(urllib.request.HTTPRedirectHandler):
    """Nobody sends us elsewhere for a program we are going to run."""

    def redirect_request(self, *_):
        return None


# No proxy either: kora is in the house.
WEB = urllib.request.build_opener(urllib.request.ProxyHandler({}), Stay)


def fetch(path: str, wait: float = 5, packed: bool = False):
    headers = {"Cache-Control": "no-cache"} | ({"Accept-Encoding": "gzip"} if packed else {})
    return WEB.open(urllib.request.Request(SERVER + path, headers=headers), timeout=wait)


def blocks(answer):
    """What was sent, piece by piece, and unpacked if it was packed: never more than a megabyte at a time,
    for a small file can be packed so that it fills any memory."""
    if answer.headers.get("Content-Encoding", "") != "gzip":
        while block := answer.read(1 << 20):
            yield block
        return
    unpack = zlib.decompressobj(31)
    while not unpack.eof and (block := answer.read(1 << 18)):
        while block and not unpack.eof:
            yield unpack.decompress(block, 1 << 20)
            block = unpack.unconsumed_tail
    yield unpack.flush()


def sum_of(path: str) -> str:
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest() if hasattr(hashlib, "file_digest") else hashlib.sha256(f.read()).hexdigest()


def signed(raw: bytes, seal: bytes) -> bool:
    if not shutil.which("ssh-keygen"):
        raise NoUse("ssh-keygen is missing, which proves that the game comes from kora. On Arch: sudo pacman -S --needed openssh")
    with tempfile.TemporaryDirectory() as t:
        with open(os.path.join(t, "who"), "w") as out:
            out.write(f"mindtide {KEY}\n")
        with open(os.path.join(t, "seal"), "wb") as out:
            out.write(seal)
        # Should it hang or not start at all, that is no signature: the version that is here is played.
        try:
            return subprocess.run(["ssh-keygen", "-Y", "verify", "-f", os.path.join(t, "who"), "-I", "mindtide", "-n", "mindtide-desktop",
                                   "-s", os.path.join(t, "seal")], input=raw, capture_output=True, timeout=5, check=False).returncode == 0
        except (OSError, subprocess.SubprocessError):
            return False


def wanted(test: bool = False) -> dict:
    """What is live on kora: {"version", "launcher", "files": [{"path", "url", "size", "sha256"}]}, or what is there to
    test, which may also say {"on": [switches]}. Believed only if it bears kora's signature, and makes sense. The
    addresses in it say which of the two it is, so neither can be handed out as the other."""
    at = "/preview" if test else ""
    try:
        with fetch(at + "/desktop/files.json") as answer:
            raw = answer.read(4 << 20)
    except urllib.error.HTTPError as e:
        if test and e.code == 404:
            raise NoTest("There is no test version at the moment.") from e
        raise
    with fetch(at + "/desktop/files.json.sig") as answer:
        seal = answer.read(1 << 16)
    if not signed(raw, seal):
        raise Trouble("What kora offers does not bear kora's signature, so nothing was fetched.")
    try:
        found = json.loads(raw)
        version, files = found["version"], found["files"]
        good = isinstance(found["launcher"], str) and SUM.fullmatch(found["launcher"]) and isinstance(version, str) and VERSION.fullmatch(version) and 0 < len(files) <= MOST_FILES
        for f in files:
            good = good and PATH.fullmatch(f["path"]) and SUM.fullmatch(f["sha256"]) and type(f["size"]) is int and f["size"] >= 0
            good = good and f["url"] in (f"{at}/desktop/{f['path']}", f"{at}/{f['path']}")
        on = found.get("on", [])
        good = good and isinstance(on, list) and len(on) < 20 and all(isinstance(w, str) and SWITCH.fullmatch(w) for w in on)
        good = good and (not test or type(found["when"]) is int and found["when"] > 0)
        names = [f["path"] for f in files]
        good = good and len(set(names)) == len(names) and PROGRAM in names and sum(f["size"] for f in files) <= MOST_BYTES
    except (ValueError, KeyError, TypeError):
        good = False
    if not good:
        raise Trouble("kora's list of files makes no sense, so nothing was fetched.")
    # An old list is signed as well as a new one. Whoever kept one shall not bring an old test version back with it.
    if test and found["when"] < newest_test():
        raise Trouble("That test version is older than one that was here already, so it was not fetched.")
    return found


def newest_test() -> int:
    try:
        with open(NEWEST_TEST) as f:
            return int(f.read())
    except (OSError, ValueError):
        return 0


def is_whole(folder: str, files: list) -> bool:
    try:
        return all(os.path.getsize(os.path.join(folder, f["path"])) == f["size"] for f in files)
    except OSError:
        return False


def download(f: dict, to: str, told) -> None:
    """One file, checked while it comes: its size and sum are those of the file itself, however it was sent.
    A connection that breaks is tried again. What came packed and was no good is asked for as it is."""
    for attempt in range(3):
        digest, got = hashlib.sha256(), 0
        try:
            with fetch(f["url"], 20, packed=attempt == 0) as answer, open(to, "wb") as out:
                for block in blocks(answer):
                    got += len(block)
                    if got > f["size"]:
                        break
                    digest.update(block)
                    out.write(block)
                    told(len(block))
        except AWAY as e:
            if isinstance(e, urllib.error.HTTPError) and e.code == 404:
                break
        except zlib.error:
            pass  # its sum cannot be right either
        if got == f["size"] and digest.hexdigest() == f["sha256"]:
            return
        told(-got)
        time.sleep(1 + attempt)
    raise Trouble(f"{f['path']} did not arrive whole.")


def point(link: str, folder: str) -> None:
    """A link is swapped in one step: there is never a moment without one."""
    beside = link + ".new"
    if os.path.lexists(beside):
        os.unlink(beside)
    os.symlink(os.path.join("versions", os.path.basename(folder)), beside)
    os.replace(beside, link)


def on_test() -> bool:
    return os.path.exists(ON_TEST)


def choose(test: bool) -> None:
    """Which of the two is played from now on. The live version stays on the disk, whatever a test version does."""
    if test and not on_test():
        if os.path.isdir(SETTINGS) and not os.path.exists(SETTINGS_BEFORE):
            beside = SETTINGS_BEFORE + ".new"
            shutil.rmtree(beside, ignore_errors=True)
            os.makedirs(beside, 0o700)
            # Its own files only; the passcode stays where it is.
            for name in os.listdir(SETTINGS):
                if name.endswith(".json") and os.path.isfile(os.path.join(SETTINGS, name)):
                    shutil.copy2(os.path.join(SETTINGS, name), beside)
            os.rename(beside, SETTINGS_BEFORE)
        with open(ON_TEST, "w"):
            pass
        note("from now on: test versions")
    elif not test and on_test():
        os.unlink(ON_TEST)
        note("from now on: the live game")


def update() -> bool:
    """True if there is a new version now. Until all of it is here and checked, the old one stays as it is."""
    test = on_test()
    live, link = wanted(test), TEST if test else CURRENT
    if test and live["when"] > newest_test():
        write(NEWEST_TEST, f"{live['when']}\n")
    # A name of its own, should a version be tested and then go live as it is.
    files, folder = live["files"], os.path.join(VERSIONS, ("test-" if test else "") + live["version"])
    now = os.path.realpath(link)
    if now == os.path.realpath(folder) and is_whole(folder, files):
        return False
    os.makedirs(VERSIONS, exist_ok=True)
    for left in os.listdir(VERSIONS):  # by one that was stopped halfway
        if left.startswith("new-"):
            shutil.rmtree(os.path.join(VERSIONS, left), ignore_errors=True)
    if shutil.disk_usage(DATA).free < sum(f["size"] for f in files) + (200 << 20):
        raise NoUse("There is not enough room on the disk for the new version.")
    new = tempfile.mkdtemp(prefix="new-", dir=VERSIONS)
    here = [d for d in dict.fromkeys(map(os.path.realpath, (link, CURRENT, TEST))) if os.path.isdir(d)]
    try:
        missing = []
        for f in files:
            to = os.path.join(new, f["path"])
            os.makedirs(os.path.dirname(to), exist_ok=True)
            # The same file as before is not fetched, but its sum is checked all the same.
            for one in here:
                had = os.path.join(one, f["path"])
                if os.path.isfile(had) and os.path.getsize(had) == f["size"] and sum_of(had) == f["sha256"]:
                    os.link(had, to)
                    break
            else:
                missing.append((f, to))
        size, done, said = sum(f["size"] for f, _ in missing), 0, 0.0
        tell(f"Fetching the new version: {size / 1e6:.0f} MB.")

        def told(n: int) -> None:
            nonlocal done, said
            done += n
            if sys.stderr.isatty() and time.monotonic() - said > 0.1:
                said = time.monotonic()
                print(f"\r  {done / 1e6:.0f} of {size / 1e6:.0f} MB ", end="", file=sys.stderr, flush=True)
            elif not sys.stderr.isatty() and time.monotonic() - said > 2:
                said = time.monotonic()
                show(f"Fetching the new version: {done / 1e6:.0f} of {size / 1e6:.0f} MB", share=min(99, int(100 * done / max(size, 1))))

        for f, to in missing:
            download(f, to, told)
            os.chmod(to, 0o755 if f["path"] == PROGRAM else 0o644)
        if sys.stderr.isatty():
            print(file=sys.stderr)
        with open(os.path.join(new, "files.json"), "w") as out:
            json.dump(live, out)
        with open(os.path.join(new, "VERSION"), "w") as out:  # the game notes it in its log of starts
            out.write(live["version"] + "\n")
        os.chmod(new, 0o755)
        if os.path.isdir(folder):  # an older one of the same number, not whole
            shutil.rmtree(folder)
        os.rename(new, folder)
    except BaseException:
        shutil.rmtree(new, ignore_errors=True)
        raise
    if not test and os.path.isdir(now) and now != os.path.realpath(folder):
        point(PREVIOUS, now)
    point(link, folder)
    keep = {os.path.realpath(CURRENT), os.path.realpath(PREVIOUS), os.path.realpath(TEST)}
    for name in os.listdir(VERSIONS):
        old = os.path.join(VERSIONS, name)
        if os.path.realpath(old) not in keep:
            shutil.rmtree(old, ignore_errors=True)
    return True


def renew_launcher() -> None:
    """This file too, for the next time. It is what fetches every mend, its own as well: so a new one has to show first
    that it can start, `rehearse`, while the old one is still there."""
    try:
        with fetch("/desktop/mindtide.py") as answer:
            new = answer.read(1 << 20)
        with open(LAUNCHER, "rb") as f:
            if f.read() == new:
                return
        if hashlib.sha256(new).hexdigest() != wanted()["launcher"]:
            return
        compile(new, "mindtide.py", "exec")
        if b"def renew_launcher" not in new or not new.endswith(b"# the end\n"):
            return
        with open(LAUNCHER + ".new", "wb") as out:
            out.write(new)
        said = subprocess.run([sys.executable, LAUNCHER + ".new", "rehearse"], capture_output=True, timeout=30, stdin=subprocess.DEVNULL)
        # One from before 27 December, when kora goes back that far, does not know the word: it starts, and says how it is used.
        older = b"rehearse" not in new and said.returncode == 2 and b"mindtide previous" in said.stdout
        if not older and (said.returncode != 0 or said.stdout != b"ready\n"):
            note(f"a new launcher was not taken, it cannot start: {said.stderr.decode(errors='replace').strip()[-300:]}")
            return
        os.replace(LAUNCHER + ".new", LAUNCHER)
    except (*AWAY, OSError, SyntaxError, ValueError, Trouble, subprocess.SubprocessError):
        pass


def rehearse() -> int:
    """Goes through what a start needs, but fetches no files of the game and plays nothing. Nor does it tell the player
    anything: they are about to play, and the launcher they have is good."""
    try:
        is_whole(os.path.realpath(CURRENT), wanted()["files"])
    except (*AWAY, Trouble) as e:
        print(f"not now: {e}", file=sys.stderr)
        return 1
    program = os.path.join(os.path.realpath(CURRENT), PROGRAM)
    if os.path.isfile(program):
        lacking(program)
    shader_store()
    leaving()
    print("ready")
    return 0


def update_patiently() -> bool:
    """Another version may go live just while this one is being fetched: then its list is asked for anew."""
    for attempt in range(3):
        try:
            return update()
        except NoTest as e:
            choose(False)
            if os.path.lexists(TEST):
                os.unlink(TEST)  # its files go with the next update
            tell(f"{e} Back to the live game.")
        except Trouble as e:
            if attempt == 2 or isinstance(e, NoUse):
                raise
            note(f"{e} Trying again")
            time.sleep(2)
    return False


def bring_up_to_date() -> None:
    """Whatever goes wrong here, a game that is on this computer can still be played."""
    try:
        if update_patiently():
            tell("The new version is in place.")
        renew_launcher()
    except (*AWAY, OSError, Trouble) as e:
        if isinstance(e, Trouble):
            why = str(e)
        elif isinstance(e, AWAY):
            why = "kora does not answer, or has no desktop version yet."
        else:
            why = f"The new version could not be put in place: {e}."
        if on_test() and not os.path.isfile(os.path.join(TEST, PROGRAM)) and os.path.isfile(os.path.join(CURRENT, PROGRAM)):
            choose(False)
            tell(why + " The test version is not here, so the live game starts.")
            return
        if not os.path.isfile(os.path.join(TEST if on_test() else CURRENT, PROGRAM)):
            raise Trouble(why + " There is no version on this computer yet, so there is nothing to start.") from e
        tell(why + " Starting the version that is here.")


def lacking(program: str) -> tuple:
    """Libraries of the system the program cannot do without and does not find; and a word about sound."""
    try:
        said = subprocess.run(["ldd", program], capture_output=True, text=True, timeout=20, check=False).stdout
    except (OSError, subprocess.SubprocessError):
        return [], ""
    missing = re.findall(r"^\s*(\S+) => not found", said, re.M)
    sound = ""
    if "libasound" in said and not any("libasound" in m for m in missing):
        # The sound goes to ALSA; where PipeWire runs, it needs the piece that passes it on.
        bridge = any(os.path.exists(os.path.join(d, n)) for d in ("/etc/alsa/conf.d", "/usr/share/alsa/alsa.conf.d")
                     for n in ("50-pipewire.conf", "99-pipewire-default.conf"))
        if os.path.exists(os.path.join(os.environ.get("XDG_RUNTIME_DIR", "/nowhere"), "pipewire-0")) and not bridge:
            sound = "There may be no sound until this is installed: sudo pacman -S --needed pipewire-alsa"
    return missing, sound


PACKAGES = {"libasound.so.2": "alsa-lib", "libudev.so.1": "systemd-libs", "libwayland-client.so.0": "wayland", "libxkbcommon.so.0": "libxkbcommon"}


def fit_to_run(program: str) -> None:
    missing, _ = lacking(program)
    if missing:
        known = " ".join(sorted({PACKAGES[m] for m in missing if m in PACKAGES}))
        raise Trouble(f"This computer lacks what the game needs to start: {', '.join(missing)}." + (f" On Arch: sudo pacman -S --needed {known}" if known else ""))


def shader_store() -> dict:
    """NVIDIA's driver keeps what it has made ready in one store for all programs; once that is full, every start takes
    12 seconds. In a store of the game's own it stays, from version to version: 5 seconds. Others ignore these names.
    Whoever has set a place for it already has a reason."""
    if "__GL_SHADER_DISK_CACHE_PATH" in os.environ:
        return {}
    try:
        os.makedirs(SHADERS, exist_ok=True)  # the driver does not make it
    except OSError:
        return {}
    return {"__GL_SHADER_DISK_CACHE_PATH": SHADERS, "__GL_SHADER_DISK_CACHE_SIZE": str(100 << 20)}


def run(link: str) -> int:
    folder = os.path.realpath(link)
    program = os.path.join(folder, PROGRAM)
    if not os.path.isfile(program):
        raise Trouble("That version is not on this computer.")
    fit_to_run(program)
    name = os.path.basename(folder)
    env = dict(os.environ, MINDTIDE_SERVER=SERVER, MINDTIDE_VERSION=name, BEVY_ASSET_ROOT=folder, **shader_store())
    if test := name.startswith("test-"):
        # A game that does not know the word yet would go by the other one, and offer the live version all the time.
        del env["MINDTIDE_VERSION"]
        env["MINDTIDE_TEST"] = name[5:]
        env.pop("MINDTIDE_OFF", None)
        try:
            with open(os.path.join(folder, "files.json")) as f:
                env["MINDTIDE_ON"] = ",".join(json.load(f).get("on", []))
        except (OSError, ValueError):
            pass
        tell(f"Test version {name[5:12]}. Back to the live game: PLAY in Bigfoot's Cave")
    began = time.monotonic()
    if os.path.exists(LOG):
        os.replace(LOG, LOG_BEFORE)
    note(f"starting version {os.path.basename(folder)}")
    with open(LOG, "wb") as log:
        game = subprocess.Popen([program], cwd=folder, env=env, stdout=log, stderr=log, stdin=subprocess.DEVNULL)
        while True:
            try:
                code = game.wait(timeout=2)
                break
            except subprocess.TimeoutExpired:
                os.fsync(log.fileno())  # what it said is on the disk two seconds later, whatever happens then
    note(f"it ended with {code} after {time.monotonic() - began:.0f} s")
    if code not in (0, AGAIN):
        early = " right after it began" if time.monotonic() - began < 20 else ""
        tell(f"The game stopped{early} ({code}). What it said is in {LOG}. " + ("PLAY in Bigfoot's Cave starts the live game." if test else "The version before: mindtide previous"), serious=True)
    return code


def leaving() -> bool:
    """Whether the game was closed just now: its window is gone, but for some seconds it may still wait for the graphics driver."""
    try:
        with open(STARTS, "rb") as f:
            f.seek(max(0, os.path.getsize(STARTS) - 200))
            when, _, what = f.read().rstrip().rpartition(b"\n")[2].partition(b" ")
        # Not one from yesterday: then it is a new version being fetched that holds the lock.
        return what == b"left as it should be" and abs(time.time() - int(when)) < 15
    except (OSError, ValueError):
        return False


def alone(lock, most: float = 12) -> bool:
    """Takes the lock, or says that somebody else has it. Behind a game that is just closing it waits a little."""
    until = time.monotonic() + most
    while True:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            return True
        except OSError:
            if not leaving() or time.monotonic() > until:
                return False
            time.sleep(0.2)


def play(link: str | None = None, fresh: bool = True, test: bool | None = None) -> int:
    """`test`: change over to the test versions, or back to the live game; if not said, it stays as it was."""
    os.makedirs(DATA, exist_ok=True)
    # One at a time: a second click, or a page that calls the link over and over, starts nothing.
    with open(os.path.join(DATA, "lock"), "w") as lock:
        if not alone(lock):
            other = test is not None and test != on_test()
            tell("Sourdough is already running, or being fetched." + (f" Close it first, then press {'TEST' if test else 'PLAY'} again." if other else ""))
            return 0
        if test is not None:
            try:
                choose(test)
            except OSError as e:
                raise Trouble(f"The settings could not be copied first, so no test version was started: {e}.") from e
        while True:
            if fresh:
                bring_up_to_date()
            code = run(link or (TEST if on_test() else CURRENT))
            if code != AGAIN:
                return code
            link, fresh = None, True


def write(path: str, words: str, mode: int = 0o644) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".new", "w") as out:
        out.write(words)
    os.chmod(path + ".new", mode)
    os.replace(path + ".new", path)


def quietly(*command: str) -> None:
    if shutil.which(command[0]):
        subprocess.run(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)


def install() -> int:
    if os.geteuid() == 0:
        raise Trouble("Not as root, please: it belongs in your own folder.")
    if not sys.platform.startswith("linux") or os.uname().machine != "x86_64":
        raise Trouble("The desktop version is for Linux on an ordinary PC (x86_64) only.")
    try:
        with fetch("/desktop/mindtide.py") as answer:
            me = answer.read(1 << 20).decode()
    except AWAY as e:
        raise Trouble(f"kora does not answer at {SERVER}.") from e
    compile(me, "mindtide.py", "exec")
    if os.path.lexists(BIN) and not os.path.isfile(LAUNCHER):
        raise Trouble(f"There is something else called {BIN} already. It was left alone, and nothing was installed.")
    write(LAUNCHER, me)
    write(BIN, f'#!/bin/sh\nexec python3 "{LAUNCHER}" "$@"\n', 0o755)
    if not os.path.exists(ICON):
        try:
            with fetch("/desktop/mindtide.svg") as answer:
                write(ICON, answer.read(1 << 20).decode())
            write(os.path.join(DATA, "icon-is-ours"), "")
        except (*AWAY, UnicodeDecodeError):
            pass  # it does without
    write(os.path.join(MENU, "mindtide.desktop"),
          "[Desktop Entry]\nType=Application\nName=Sourdough\nComment=Twinmoon Cove, brought up to date and started\n"
          f'Exec=python3 "{LAUNCHER}" link %u\nIcon=mindtide\nTerminal=false\nCategories=Game;\nMimeType=x-scheme-handler/mindtide;\n')
    quietly("update-desktop-database", MENU)
    quietly("xdg-mime", "default", "mindtide.desktop", "x-scheme-handler/mindtide")
    with open(os.path.join(DATA, "lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            update_patiently()
        except AWAY as e:
            raise Trouble("The launcher is installed, but kora has no desktop version of the game to fetch yet.") from e
    program = os.path.join(CURRENT, PROGRAM)
    fit_to_run(program)
    if sound := lacking(program)[1]:
        tell(sound)
    tell("Sourdough is installed. Start it with the button in Bigfoot's Cave, from the menu, or with: mindtide")
    return 0


def remove() -> int:
    with open(os.path.join(DATA, "lock"), "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as e:
            raise Trouble("Sourdough is running. Close it first.") from e
        ours = [ICON] if os.path.exists(os.path.join(DATA, "icon-is-ours")) else []
        for path in (BIN, os.path.join(MENU, "mindtide.desktop"), *ours):
            if os.path.isfile(path):
                os.unlink(path)
        quietly("update-desktop-database", MENU)
        shutil.rmtree(DATA)
    tell("Sourdough is off this computer. Your settings in ~/.config/mindtide are still there.")
    return 0


def main(words: list) -> int:
    what = words[0] if words else "start"
    try:
        if what == "link":
            # Any page in the browser can call such a link. So it can do two things only, and say nothing else.
            # From the menu it comes without a link, and stays with what was played last.
            asked = words[1].rstrip("/") if len(words) > 1 else None
            if asked not in (None, "mindtide://start", "mindtide://test"):
                raise Trouble("That link asks for something other than starting the game. Nothing was done.")
            return play(test=None if asked is None else asked == "mindtide://test")
        if what in ("test", "live"):
            return play(test=what == "test")
        if what == "start" and len(words) < 2:
            return play()
        if what == "previous":
            return play(PREVIOUS, fresh=False)
        if what == "update":
            os.makedirs(DATA, exist_ok=True)
            with open(os.path.join(DATA, "lock"), "w") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                bring_up_to_date()
            return 0
        if what == "install":
            return install()
        if what == "rehearse":
            return rehearse()
        if what == "remove" and os.path.isdir(DATA):
            return remove()
        print(__doc__)
        return 0 if what in ("help", "--help", "-h") else 2
    except Trouble as e:
        tell(str(e), serious=True)
        return 1
    except KeyboardInterrupt:
        return 130


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
# the end
