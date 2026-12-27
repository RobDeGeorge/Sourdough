#!/usr/bin/env python3
"""Working folders that can go. Called by scripts/mt tidy.

tidy.py <work folder>                  lists those that are wholly live, unused, and quiet for three hours
tidy.py <work folder> <name> [--lose]  removes one, with its target/ and its branch; --lose: results in target/ too
Everything that is in doubt stays, with the reason. Not looked at: links that lie in a scratchpad or in the folder of
zion's jobs, and a waiting script that goes to the work folder first and then says a name with no / before it.
"""
import hashlib, os, re, subprocess, sys, time
from pathlib import Path

WORK = Path(sys.argv[1]).resolve()
STORE = Path(os.environ.get("MINDTIDE_MADE", WORK / ".made"))
BUILT = re.compile(r"debug|release|web-release|dist.*|wasm32-.*|x86_64-.*|tmp|doc|\.rustc_info\.json|CACHEDIR\.TAG|\.rustdoc.*|\.future.*")
DEEP = {"deps", "incremental", ".fingerprint", "build"}   # thousands of files, all the compiler's: below target/debug and the like
ENDS = (".sh", ".py", ".mjs", ".js")
MOST = 400   # scripts to one program
SCRIPT = re.compile(r"[~\w./${}+-]+\.(?:sh|py|mjs|js)\b|[~\w./${}+-]*/scripts/\w+")


def git(where, *words):
    r = subprocess.run(["git", "--no-optional-locks", "-C", str(where), *words], capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(f"git {words[0]} fails there: {r.stderr.strip()[:160]}")
    return r.stdout.strip()


def inside(path, folder):
    path = path.removesuffix(" (deleted)")
    return path == str(folder) or path.startswith(f"{folder}/")


def walk(top):
    for at, folders, files in os.walk(top):
        yield Path(at), folders, files
        parts = at.split("/")
        made = any(a == "target" and BUILT.fullmatch(b) for a, b in zip(parts, parts[1:]))
        folders[:] = [f for f in folders if f != ".git" and not (made and f in DEEP) and not os.path.islink(f"{at}/{f}")]


def read(path, most=2_000_000):
    try:
        with open(path, "rb") as f:
            return f.read(most).decode(errors="replace")
    except OSError:
        return ""


def bare(text):
    return text.replace('"', "").replace("'", "")


def called(text, known):
    """The scripts that a text names, with what its own simple lines X=... and the environment say put in."""
    known = known | {m[1]: m[2] for m in re.finditer(r"(?:^|[\s;(])(\w+)=([^\s;()`]+)", bare(text))}
    text = bare(text)
    for _ in range(3):
        text = re.sub(r"\$\{?(\w+)\}?", lambda m: known.get(m[1], m[0]) if len(known.get(m[1], "")) < 300 else m[0], text)
    return list(dict.fromkeys(SCRIPT.findall(text)))


class Programs:
    """What every running program stands in, has open, was called with, and the scripts it will still run."""
    def __init__(self):
        mine, p = set(), os.getpid()
        while p > 1:
            mine.add(p)
            m = re.search(r"^PPid:\s+(\d+)", read(f"/proc/{p}/status"), re.M)
            p = int(m[1]) if m else 0
        self.all, texts = [], {}
        for p in (int(n) for n in os.listdir("/proc") if n.isdigit()):
            at, links = f"/proc/{p}", []
            for n in ["cwd"] + ([] if p in mine else ["exe"]):
                try: links.append(os.readlink(f"{at}/{n}"))
                except OSError: pass
            if p in mine:      # what called this names the folder of course; but nobody saws off the branch they sit on
                self.all.append((p, links, []))
                continue
            try: links += [os.readlink(f"{at}/fd/{n}") for n in os.listdir(f"{at}/fd")]
            except OSError: pass
            line = read(f"{at}/cmdline")
            env = [e for e in read(f"{at}/environ").split("\0") if not e.startswith(("PWD=", "OLDPWD="))]
            here = links[0] if links else "/"
            known = dict(e.split("=", 1) for e in env if "=" in e)
            said, seen = [("its command", bare(line.replace("\0", " "))), ("its environment", "\n".join(env))], set()
            todo = [(w, here, None) for w in line.split("\0") if w and len(w) < 4000] + \
                   [(w, here, None) for w in called(line.replace("\0", " "), known)]
            while todo:
                w, base, caller = todo.pop(0)
                f = os.path.realpath(os.path.join(base, os.path.expanduser(w)))
                if f in seen: continue
                if caller and not os.path.isfile(f) and not os.path.isfile(os.path.join(os.path.dirname(caller), w)):
                    # It calls one that cannot be told from here: then all that lie beside it count.
                    todo += [(str(x), base, None) for x in Path(caller).parent.iterdir() if x.name.endswith(ENDS)]
                if not f.startswith((str(Path.home()), "/tmp/")): continue
                if f not in texts:
                    t = read(f) if os.path.isfile(f) else ""
                    texts[f] = bare(t) if t.startswith("#!") or f.endswith(ENDS) else ""
                if texts[f]:
                    seen.add(f)
                    if len(seen) > MOST:
                        said.append((None, ""))
                        break
                    said.append((f, texts[f]))
                    todo += [(x, d, f) for x in called(texts[f], known) for d in (base, os.path.dirname(f))]
            self.all.append((p, links, said))

    def using(self, folder):
        # Any /name as a whole word, whatever stands before it. So a branch work/name in a waiting job holds the folder too.
        name = re.compile(rf"/{re.escape(folder.name)}(?![\w.-])")
        for p, links, said in self.all:
            who = f"program {p} ({read(f'/proc/{p}/comm').strip()})"
            if any(inside(x, folder) for x in links):
                return f"{who} stands in it or has a file there open"
            for where, text in said:
                if where is None:
                    return f"{who} runs more than {MOST} scripts, too many to read"
                if name.search(text):
                    return f"{who} names it in {where}"


def links():
    """Every link in the working folders, live, and what else is called mindtide beside them: (where, goal)."""
    out = []
    beside = {p for p in WORK.parent.glob("mindtide*") if p.is_dir() and not p.is_symlink()}
    for top in {WORK} | beside | {Path(w) for w in worktrees() if not inside(w, WORK)}:
        for at, folders, files in walk(top):
            for n in folders + files:
                if os.path.islink(at / n):
                    out.append((str(at / n), os.path.realpath(at / n)))
    return out


def worktrees():
    return [l[9:] for l in git(".", "worktree", "list", "--porcelain").splitlines() if l.startswith("worktree ")]


def keeps(folder, programs, linked):
    """(why it stays or None, the commit looked at, its results that git does not know, when it last changed)"""
    head = None
    try:
        head = git(folder, "rev-parse", "HEAD")
        if Path(git(folder, "rev-parse", "--show-toplevel")) != folder: return "it is no working folder", head, [], 0
        if git(folder, "status", "--porcelain"): return "it has work that is not committed", head, [], 0
        n = git(folder, "rev-list", "--count", f"main..{head}")
        if n != "0": return f"{n} commits of {git(folder, 'branch', '--show-current') or 'no branch, detached,'} are not live", head, [], 0
        for w in worktrees():
            if w != str(folder) and inside(w, folder): return f"another working folder lies in it: {w}", head, [], 0
        ignored = git(folder, "status", "--porcelain", "--ignored=matching", "-z").split("\0")
        newest = os.stat(Path(git(folder, "rev-parse", "--absolute-git-dir")) / "logs/HEAD").st_mtime
    except (RuntimeError, OSError) as e:
        return str(e), head, [], 0
    results = {}
    unknown = [folder / i[3:].rstrip("/") for i in ignored if i.startswith("!! ")]
    for at, folders, files in walk(folder):
        if at != folder and ".git" in folders + files: return f"another repository lies in it: {at}", head, [], 0
        if {"files.txt", "made-from.txt"} <= set(files):
            number = hashlib.sha256((at / "files.txt").read_bytes()).hexdigest()[:16]
            if not (STORE / number / "files.txt").is_file():
                return f"{at} is made by a recipe and is not in the store: scripts/made.py keep", head, [], 0
        for n in files:
            f = at / n
            try: s = f.lstat()
            except OSError: continue
            newest = max(newest, s.st_mtime)
            parts = f.relative_to(folder).parts
            if any(f == u or u in f.parents for u in unknown) and "__pycache__" not in parts and \
               not (n.endswith(".gz") and n[:-3] in files) and not (parts[0] == "target" and len(parts) > 1 and BUILT.fullmatch(parts[1])):
                k = "/".join(parts[:2])
                size, last, which = results.get(k, (0, 0, ""))
                results[k] = (size + s.st_size, *max((last, which), (s.st_mtime, "/".join(parts))))
    results = [f"{k}: {b / 1e6:.0f} MB, newest {w} of {time.strftime('%d %b %H:%M', time.localtime(t))}"
               for k, (b, t, w) in sorted(results.items(), key=lambda r: -r[1][1])]
    for at, goal in linked:
        if inside(goal, folder) and not inside(at, folder): return f"a link leads into it: {at}", head, results, newest
    return programs.using(folder), head, results, newest


def main():
    words = [w for w in sys.argv[2:] if w != "--lose"]
    if not words:
        print("wholly live, quiet for three hours, and nobody uses them. scripts/mt tidy <name> removes one. Ask whose it is")
        programs, linked = Programs(), links()
        for f in sorted(WORK.iterdir()):
            if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]*", f.name) or not (f / ".git").is_file(): continue
            why, _, results, newest = keeps(f, programs, linked)
            if why or time.time() - newest < 3 * 3600: continue
            size = subprocess.run(["du", "-sh", str(f)], capture_output=True, text=True).stdout.split("\t")[0]
            print(f"  {size:>5}  {f.name}  {git(f, 'branch', '--show-current') or 'no branch'}" + (f"  results: {len(results)} kinds" if results else ""))
        return
    if len(words) != 1 or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]*", words[0]):
        sys.exit("scripts/mt tidy <name of a folder in mindtide-work> [--lose]")
    folder = WORK / words[0]
    if not (folder / ".git").is_file(): sys.exit(f"no working folder {folder}")
    why, head, results, _ = keeps(folder, Programs(), links())
    if why: sys.exit(f"{folder} stays: {why}")
    if results and "--lose" not in sys.argv:
        print(f"{folder} stays for now. Git does not know these results; copy what you need, then the same with --lose:")
        sys.exit("\n".join("  " + r for r in results[:12]) + (f"\n  and {len(results) - 12} more" if len(results) > 12 else ""))
    branch = git(folder, "branch", "--show-current")
    if git(folder, "rev-parse", "HEAD") != head: sys.exit(f"{folder} stays: somebody has just committed there")
    git(".", "worktree", "remove", str(folder))   # refuses by itself what is not committed
    print(f"removed {folder}; all of it is live")
    if branch and branch != "main":
        try: git(".", "update-ref", "-d", f"refs/heads/{branch}", head)   # only if it still is what was looked at
        except RuntimeError as e: print(f"the branch {branch} stays: {e}")
    own = f"work/{words[0]}"
    if own != branch and subprocess.run(["git", "rev-parse", "-q", "--verify", f"refs/heads/{own}"], capture_output=True).returncode == 0:
        print(f"the branch {own} is still there, {git('.', 'rev-list', '--count', f'main..{own}')} commits of it not live")


main()
