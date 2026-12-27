#!/usr/bin/env python3
"""Puts a test version on offer for the installed game: TEST on the card in Bigfoot's Cave, `mindtide test`.

    scripts/desktop/test_version.py offer <folder> [--on switch,switch] --as NAME
        <folder> holds the program `mindtide`, `assets/`, and `what.txt` with a line "commit <hash>". All that is in assets/ goes.
        It takes the place of the one before, and whoever is on test versions gets it at the next start.
    scripts/desktop/test_version.py off      nothing on offer: they are back on the live game at the next start
    scripts/desktop/test_version.py          what is on offer

It is signed like the live version, and the launcher takes nothing else: web/desktop/mindtide.py. The server hands
it out from /home/kora/mindtide-preview under /preview/, and never offers it to anybody who plays the live game."""
import gzip, hashlib, json, os, re, shutil, subprocess, sys, time

PLACE = os.environ.get("MINDTIDE_PREVIEW", "/home/kora/mindtide-preview")
KEY = os.environ.get("MINDTIDE_SIGNING_KEY", os.path.expanduser("~/.local/share/mindtide-signing/desktop"))
# As in web/desktop/mindtide.py: what the launcher would refuse is refused here.
PATH = re.compile(r"(?:mindtide|assets(?:/[A-Za-z0-9_][A-Za-z0-9_.-]*)+)")
SWITCH = re.compile(r"[a-z][a-z0-9_]{0,40}")
SIGN = '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><circle cx="4" cy="4" r="4" fill="#ffcd75"/></svg>\n'


def no(words):
    sys.exit(f"FAIL  {words}")


def sum_of(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def told():
    try:
        with open(os.path.join(PLACE, "dist/desktop/version.json")) as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def aside(place):
    """What was on offer is moved away in one step, then removed."""
    if os.path.lexists(place):
        old = f"{place}.old-{os.getpid()}"
        os.rename(place, old)
        return old
    return None


def offer(folder, on, who):
    folder = os.path.realpath(folder)
    try:
        with open(os.path.join(folder, "what.txt")) as f:
            commit = re.search(r"^commit ([0-9a-f]{7,40})$", f.read(), re.M)[1]
    except (OSError, TypeError):
        no(f"{folder} has no what.txt that names its commit")
    if not all(SWITCH.fullmatch(w) for w in on):
        no(f"these are no switches: {on}")
    names = ["mindtide"]
    for at, folders, files in os.walk(os.path.join(folder, "assets")):
        folders.sort()
        names += sorted(os.path.relpath(os.path.join(at, f), folder) for f in files if not f.endswith(".gz"))
    for n in names:
        if not PATH.fullmatch(n) or os.path.islink(os.path.join(folder, n)) or not os.path.isfile(os.path.join(folder, n)):
            no(f"the launcher would not take {n}")
    new = f"{PLACE}.new-{os.getpid()}"
    try:
        desk = os.path.join(new, "dist/desktop")
        os.makedirs(desk)
        files = []
        for n in names:
            to = os.path.join(desk if n == "mindtide" else new, n)
            os.makedirs(os.path.dirname(to), exist_ok=True)
            shutil.copy2(os.path.join(folder, n), to)
            files.append({"path": n, "url": ("/preview/desktop/" if n == "mindtide" else "/preview/") + n, "size": os.path.getsize(to), "sha256": sum_of(to)})
            if n == "mindtide" or (n.endswith((".glb", ".json", ".bin", ".land")) and os.path.getsize(to) > 2048):
                with open(to, "rb") as a, open(to + ".gz", "wb") as b, gzip.GzipFile(filename="", fileobj=b, mode="wb", compresslevel=6, mtime=0) as z:
                    shutil.copyfileobj(a, z, 1 << 20)
        # The commit first, for people; then what is in it, so that the same commit with another world is another version.
        version = commit[:7] + hashlib.sha256(json.dumps([files, on]).encode()).hexdigest()[:9]
        for name, words in (("files.json", {"version": version, "launcher": "0" * 64, "when": int(time.time()), "on": on, "files": files}),
                            ("version.json", {"version": version, "what": "", "who": who, "when": time.strftime("%F %T")})):
            with open(os.path.join(desk, name), "w") as out:
                json.dump(words, out)
        subprocess.run(["ssh-keygen", "-q", "-Y", "sign", "-f", KEY, "-n", "mindtide-desktop", os.path.join(desk, "files.json")], check=True, stderr=subprocess.DEVNULL)
        with open(os.path.join(desk, "offer.svg"), "w") as out:
            out.write(SIGN)
        old = aside(PLACE)
        os.rename(new, PLACE)
    except BaseException:
        shutil.rmtree(new, ignore_errors=True)
        raise
    if old:
        shutil.rmtree(old, ignore_errors=True)
    print(f"on offer: test version {version[:7]} ({version}), {len(files)} files, {sum(f['size'] for f in files) / 1e6:.0f} MB, switched on: {', '.join(on) or 'nothing'}")


def main():
    words = sys.argv[1:]
    def after(flag):
        if flag not in words:
            return ""
        i = words.index(flag)
        if i + 1 == len(words):
            sys.exit(__doc__)
        words.pop(i)
        return words.pop(i)
    who, on = after("--as"), [w for w in after("--on").split(",") if w]
    if not words:
        print(told() or "nothing is on offer")
    elif words == ["off"]:
        old = aside(os.path.join(PLACE, "dist"))
        if old:
            shutil.rmtree(old)
        print("nothing on offer now")
    elif words[0] == "offer" and len(words) == 2 and who:
        offer(words[1], on, who)
    else:
        sys.exit(__doc__)


main()
