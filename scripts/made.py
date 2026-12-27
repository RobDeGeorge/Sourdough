#!/usr/bin/env python3
"""Folders of the world that are made by a recipe and are too big for git, such as the large island.

assets/made.txt says which one belongs to a commit, a line to each: `<name> <number>`. The folder itself lies in STORE
under its number and is put at assets/areas/<name> for a check, a measurement, and going live. In it are
  files.txt      `<sha256>  <path>` of every file, sorted; the number is the first 16 digits of its own sha256
  made-from.txt  the same of everything it was made from, after a line MADE WITH: see scripts/island

made.py keep <folder>            take a finished one into the store; the last line is its number. The folder stays as it is
made.py fits <commit>            is all that this commit names in the store, whole, and made from this commit's own files?
made.py put <checkout> <commit>  that, and then into the checkout: made ready first, put in place by one rename each
made.py ready|swap <checkout> <commit>   the two halves of `put`, for live and for the checks: what lay there before stops nothing
made.py list <checkout>          the paths of all files that came this way, for the desktop's list
"""
import gzip, hashlib, os, re, shutil, subprocess, sys, time
from pathlib import Path

STORE = Path(os.environ.get("MINDTIDE_MADE", "/home/kora/mindtide-work/.made"))
AREAS, NAMES, LISTS = "assets/areas", "assets/made.txt", ("files.txt", "made-from.txt")


def stop(why):
    sys.exit(f"FAIL  {why}")


def number_of(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def lines(text, where):
    out = []
    for line in text.splitlines():
        m = re.fullmatch(r"([0-9a-f]{64})  (\S.*)", line)
        # A name can only lead to a file inside: the desktop's launcher takes no others either.
        if not m or m[2].startswith("/") or any(p in ("", ".", "..") for p in m[2].split("/")):
            stop(f"{where} has a line that is none: {line[:100]}")
        out.append((m[1], m[2]))
    return out


def whole(folder):
    """The number of a folder in which every file is as files.txt says, and no other lies about."""
    for n in LISTS:
        if not (folder / n).is_file():
            stop(f"{folder} has no {n}")
    files = lines((folder / "files.txt").read_text(), folder / "files.txt")
    there = {f.relative_to(folder).as_posix() for f in folder.rglob("*") if not f.is_dir()}
    there -= {n for n in there if n.endswith(".gz") and n[:-3] in there} | set(LISTS)
    named = {n for _, n in files}
    if there != named or len(named) != len(files):
        stop(f"{folder} and its files.txt differ: {', '.join(sorted(there ^ named)[:5])}")
    for number, n in files:
        if (folder / n).is_symlink() or number_of(folder / n) != number:
            stop(f"{folder / n} is not as files.txt says")
    return number_of(folder / "files.txt")[:16]


def git(where, *words):
    return subprocess.run(["git", "-C", str(where), *words], capture_output=True)


def named(where, commit):
    """{name: number} as the commit says; nothing if it has no such list."""
    said = git(where, "cat-file", "blob", f"{commit}:{NAMES}")
    if said.returncode:
        if git(where, "cat-file", "-e", f"{commit}^{{commit}}").returncode:
            stop(f"there is no commit {commit}")
        return {}
    return names_in(said.stdout.decode())


def names_in(text):
    out = {}
    for line in text.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        m = re.fullmatch(r"([a-z][a-z0-9_]*) ([0-9a-f]{16})", line.strip())
        if not m or m[1] in out:
            stop(f"{NAMES} has a line that is none, or a name twice: {line[:100]}")
        out[m[1]] = m[2]
    return out


def keep(folder):
    number = whole(folder)
    to = STORE / number
    if to.exists():
        if whole(to) != number:
            stop(f"{to} is broken")
        return number
    STORE.mkdir(parents=True, exist_ok=True)
    new = STORE / f".{number}.{os.getpid()}"
    shutil.copytree(folder, new, ignore=shutil.ignore_patterns("*.gz"))
    # Packed here once, so that going live need not wait for it. Bigger files only, as `squeeze` in scripts/mt.
    for f in [f for f in new.rglob("*") if f.is_file()]:
        if f.stat().st_size > 2048 and f.suffix in (".json", ".glb", ".land"):
            with open(f, "rb") as raw, open(f"{f}.gz", "wb") as out, gzip.GzipFile("", "wb", 9, out, 0) as packed:
                shutil.copyfileobj(raw, packed)
    # Checkouts share these files with the store: nobody shall write in them.
    for f in new.rglob("*"):
        if f.is_file():
            f.chmod(0o444)
    if whole(new) != number:
        stop(f"{folder} changed while it was copied")
    new.rename(to)
    return number


def fits(where, commit):
    """All that is named is there, and made from the assets of this very commit; or it stops. A broken island is worse than none."""
    names = named(where, commit)
    for name, number in names.items():
        if in_git(where, commit, name):
            stop(f"{AREAS}/{name} is in git as well as in {NAMES}")
        if not (STORE / number).is_dir():
            stop(f"{name} {number} is not in {STORE}: scripts/made.py keep <its folder>")
        if whole(STORE / number) != number:
            stop(f"{STORE / number} has another number")
        first, _, rest = (STORE / number / "made-from.txt").read_text().partition("\n")
        if not first.startswith("MADE WITH "):
            stop(f"{name} {number}: made-from.txt does not begin with MADE WITH")
        other = []
        for number_, path in lines(rest, "made-from.txt"):
            blob = git(where, "cat-file", "blob", f"{commit}:{path}")
            if blob.returncode or hashlib.sha256(blob.stdout).hexdigest() != number_:
                other.append(path)
        wrong = [p for p in other if p.startswith("assets/")]
        if wrong:
            stop(f"{name} {number} was made from another {', '.join(wrong)} than {commit[:7]} has: make it again, scripts/island")
        if other:
            print(f"NOTE  {name} {number} was made with another {', '.join(other)}: the recipe has changed since")
    return names


def came_so(where):
    """The folders that were put here before: only such have both lists."""
    return {f.parent.name for f in (where / AREAS).glob("*/files.txt") if (f.parent / "made-from.txt").is_file()}


def in_store(folder):
    """Whether taking it away loses nothing."""
    try:
        return (STORE / whole(folder)).is_dir()
    except (SystemExit, OSError, UnicodeDecodeError):
        return False


def in_git(where, commit, name):
    return git(where, "cat-file", "-e", f"{commit}:{AREAS}/{name}").returncode == 0


def ready(where, commit, own=False):
    """`own`: somebody works in this checkout. Then what is not in the store stops it, or twenty minutes of work would be gone.
    Live and the folder of the checks go on whatever state the OLD folder is in, or nobody could go back when it is needed."""
    # Gone from the store, but the very one lies here whole: then it goes back into the store.
    for name, number in named(where, commit).items():
        if not (STORE / number).exists() and (where / AREAS / name / "files.txt").is_file():
            try:
                keep(where / AREAS / name)
            except SystemExit:
                pass
    names, room = fits(where, commit), where / "target" / "made-ready"
    if names or came_so(where):
        (where / "target" / "made-old").mkdir(parents=True, exist_ok=True) # what cannot be written shows before anything changes
    if own:
        for name in sorted(came_so(where) | {n for n in names if (where / AREAS / n).exists()}):
            if not in_store(where / AREAS / name):
                stop(f"{where / AREAS / name} is not in the store, or not whole, and would be lost: scripts/made.py keep it first")
    if room.exists():
        shutil.rmtree(room)
    for name, number in names.items():
        shutil.copytree(STORE / number, room / name, copy_function=os.link)


def swap(where, commit):
    names, room, old = named(where, commit), where / "target" / "made-ready", where / "target" / "made-old"
    here = came_so(where)
    if not here and not names:
        return
    # In git now, where it once came by its number: git has written its files already. Only what is left of the old ones goes.
    for name in sorted(n for n in here if in_git(where, commit, n)):
        at = where / AREAS / name
        kept = set(git(where, "ls-tree", "-r", "-z", "--name-only", commit, "--", f"{AREAS}/{name}").stdout.decode().split("\0"))
        for f in [f for f in at.rglob("*") if not f.is_dir()]:
            path = f.relative_to(where).as_posix()
            if path not in kept and path.removesuffix(".gz") not in kept:
                f.unlink()
        here.discard(name)
    for name in sorted(here | set(names)):
        at = where / AREAS / name
        if at.exists():
            away = old / name
            if in_store(at):
                shutil.rmtree(away, ignore_errors=True)
            else:
                away = where / "target" / "made-aside" / f"{name}-{time.time_ns()}"
                print(f"NOTE  the {name} that was here is not in the store, or not whole: kept as {away}")
            away.parent.mkdir(parents=True, exist_ok=True)
            at.rename(away)
        if name in names:
            (room / name).rename(at)
            print(f"{name} {names[name]} is in place")
    shutil.rmtree(old, ignore_errors=True)
    shutil.rmtree(room, ignore_errors=True)


def paths(where):
    at = where / NAMES
    for name, number in (names_in(at.read_text()) if at.is_file() else {}).items():
        folder = where / AREAS / name
        if whole(folder) != number:
            stop(f"{folder} is not {number}: scripts/made.py put . HEAD")
        for _, n in lines((folder / "files.txt").read_text(), "files.txt"):
            print(f"{AREAS}/{name}/{n}")


def main():
    how, rest = (sys.argv[1:2] or [""])[0], sys.argv[2:]
    if how == "keep" and len(rest) == 1:
        print(keep(Path(rest[0]).resolve()))
    elif how == "fits" and len(rest) == 1:
        fits(Path.cwd(), rest[0])
    elif how == "put" and len(rest) == 2:
        ready(Path(rest[0]).resolve(), rest[1], own=True)
        swap(Path(rest[0]).resolve(), rest[1])
    elif how == "ready" and len(rest) == 2:
        ready(Path(rest[0]).resolve(), rest[1])
    elif how == "swap" and len(rest) == 2:
        swap(Path(rest[0]).resolve(), rest[1])
    elif how == "list" and len(rest) == 1:
        paths(Path(rest[0]).resolve())
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
