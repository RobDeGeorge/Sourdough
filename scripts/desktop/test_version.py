#!/usr/bin/env python3
"""Puts a test version on offer for the installed game: TEST on the card in Bigfoot's Cave, `mindtide test`.

    scripts/desktop/test_version.py offer <folder> [--on switch,switch] [--what "what is in it"] --as NAME
        <folder> holds the program `mindtide`, `assets/`, and `what.txt` with a line "commit <hash>". All that is in assets/ goes.
        It takes the place of the one before, and whoever is on test versions gets it at the next start.
    scripts/desktop/test_version.py off      nothing on offer: they are back on the live game at the next start
    scripts/desktop/test_version.py          what is on offer

It is signed like the live version, and the launcher takes nothing else: web/desktop/mindtide.py. The server hands
it out from /home/kora/mindtide-preview under /preview/, and never offers it to anybody who plays the live game."""
import ctypes, gzip, hashlib, json, os, re, shutil, subprocess, sys, tempfile, time

PLACE = os.environ.get("MINDTIDE_PREVIEW", "/home/kora/mindtide-preview")
KEY = os.environ.get("MINDTIDE_SIGNING_KEY", os.path.expanduser("~/.local/share/mindtide-signing/desktop"))
# For trying this tool out, with a place and a key of its own: any folder will do then.
ANY = "MINDTIDE_PREVIEW" in os.environ and "MINDTIDE_SIGNING_KEY" in os.environ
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


def put(new, place):
    """In one step, so that nobody who asks meanwhile is told that there is no test version. Gives back where the old one is."""
    if not os.path.lexists(place):
        os.rename(new, place)
        return None
    # renameat2 with RENAME_EXCHANGE: each takes the other's place.
    if ctypes.CDLL(None, use_errno=True).renameat2(-100, os.fsencode(new), -100, os.fsencode(place), 2):
        raise OSError(ctypes.get_errno(), "the new test version could not take the place of the old one")
    return new


def whole(folder, commit, here, names):
    """Is all of it there, the world too, and as it was made? The number in what.txt speaks only of the program's sources."""
    ours = {}
    for line in subprocess.run(["git", "-C", here, "ls-tree", "-r", "-z", commit, "assets"], capture_output=True, text=True, check=True).stdout.split("\0"):
        if line:
            about, name = line.split("\t", 1)
            ours[name] = about.split()[2]
    if not ours:
        no(f"git knows no assets of {commit}")
    for n, blob in ours.items():
        if n not in names:
            no(f"{n} is missing: a game without its world")
        with open(os.path.join(folder, n), "rb") as f:
            data = f.read()
        if hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest() != blob:
            no(f"{n} is not that of {commit}")
    # What whoever made it wrote down of every file: a program copied by half is found here.
    lists = [n for n in ("files.txt", "sums.txt") if os.path.isfile(os.path.join(folder, n))]
    if not lists:
        no("there is neither files.txt nor sums.txt, so nobody can say whether it was copied whole")
    listed = {}
    for n in lists:
        with open(os.path.join(folder, n)) as f:
            for line in f:
                number, _, name = line.rstrip("\n").partition("  ")
                listed[name.removeprefix("./")] = number
    for n in listed:  # what is listed and not there: a world of its own is not in git, so nothing else would miss it
        if (n == "mindtide" or n.startswith("assets/")) and not n.endswith(".gz") and n not in names:
            no(f"{n} is in the list and not in the folder")
    more = [n for n in names if n not in ours and n != "mindtide"]
    for n in ["mindtide", *more]:
        if n not in listed:
            no(f"{n} is in no list of checksums, and git does not know it either" if n != "mindtide" else "the lists do not name the program")
    for n in names:
        if n in listed and sum_of(os.path.join(folder, n)) != listed[n]:
            no(f"{n} is not what the list says: copied by half?")
    if more:
        places = sorted({os.path.dirname(n) if n.count("/") < 3 else "/".join(n.split("/")[:3]) for n in more})
        print(f"not in git, {len(more)} files, built apart: {', '.join(places)}")


def offer(folder, on, who, what):
    folder = os.path.realpath(folder)
    try:
        with open(os.path.join(folder, "what.txt")) as f:
            made = f.read()
        commit = re.search(r"^commit ([0-9a-f]{7,40})$", made, re.M)[1]
    except (OSError, TypeError):
        no(f"{folder} has no what.txt that names its commit")
    # Built by elsewhere.sh --release, from the very sources of that commit. It is a check against mistakes; what.txt can be written by anybody.
    here = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    if not ANY and subprocess.run(["git", "-C", here, "cat-file", "-e", commit + "^{commit}"], capture_output=True).returncode:
        no(f"git does not know the commit {commit}")
    if not ANY:
        with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as t:
            packed = subprocess.run(["git", "-C", here, "archive", commit, "src", "vendor", "assets/areas/index.json", "Cargo.toml", "Cargo.lock"], capture_output=True, check=True).stdout
            subprocess.run(["tar", "-x", "-C", t], input=packed, check=True)
            number = subprocess.run([os.path.join(here, "scripts/elsewhere.sh"), "--number", t, "program"], capture_output=True, text=True, check=True).stdout.strip()
        if f"program {number}" not in made.splitlines() or "features none, release" not in made.splitlines():
            no(f"what.txt does not say that this is the players' program of {commit}, made by scripts/elsewhere.sh --release")
    if not all(SWITCH.fullmatch(w) for w in on):
        no(f"these are no switches: {on}")
    names = ["mindtide"]
    for at, folders, files in os.walk(os.path.join(folder, "assets")):
        folders.sort()
        names += sorted(os.path.relpath(os.path.join(at, f), folder) for f in files if not f.endswith(".gz"))
    for n in names:
        if not PATH.fullmatch(n) or os.path.islink(os.path.join(folder, n)) or not os.path.isfile(os.path.join(folder, n)):
            no(f"the launcher would not take {n}")
    if not ANY:
        whole(folder, commit, here, names)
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
                            ("version.json", {"version": version, "what": what, "who": who, "when": time.strftime("%F %T")})):
            with open(os.path.join(desk, name), "w") as out:
                json.dump(words, out)
        subprocess.run(["ssh-keygen", "-q", "-Y", "sign", "-f", KEY, "-n", "mindtide-desktop", os.path.join(desk, "files.json")], check=True, stderr=subprocess.DEVNULL)
        with open(os.path.join(desk, "offer.svg"), "w") as out:
            out.write(SIGN)
        old = put(new, PLACE)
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
    what = after("--what")
    who, on = after("--as"), [w for w in after("--on").split(",") if w]
    if not words:
        print(told() or "nothing is on offer")
    elif words == ["off"]:
        if os.path.lexists(os.path.join(PLACE, "dist")):
            old = os.path.join(PLACE, f"dist.old-{os.getpid()}")
            os.rename(os.path.join(PLACE, "dist"), old)
            shutil.rmtree(old)
        print("nothing on offer now")
    elif words[0] == "offer" and len(words) == 2 and who:
        offer(words[1], on, who, what)
    else:
        sys.exit(__doc__)


main()
