"""Work on zion and rhea over ssh: `scripts/zion` and `scripts/rhea-blender`.

Both are the owner's own machines. We are `mindtide` there, without admin rights, and everything runs inside
`guard.sh`, which stands still while a game runs, while the owner's toggle says BUSY, or while the card is too hot.
Never send anything to the owner's dashboard from zion: what comes from there counts as the owner's own answer.
"""
import fcntl, os, shlex, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.realpath(__file__))
SCRIPTS = os.path.dirname(HERE)
WORK = "/home/kora/mindtide-work"
SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"]
HOT = {"zion": 0, "rhea": 85}
LEAST_GB = {"zion": 8, "rhea": 8}
BUSY = 75  # what we end with when it is not our turn: build on kora instead, or wait


def stop(why, code=1):
    print(why, file=sys.stderr)
    sys.exit(code)


def ssh(host, command, **more):
    return subprocess.run([*SSH, host, command], text=True, capture_output=True, **more)


def ours(host):
    """Who are we there? Anybody but mindtide: hands off, and the owner is told."""
    try:
        said = ssh(host, "whoami", timeout=25)
    except subprocess.TimeoutExpired:
        stop(f"{host} does not answer: off, or asleep", BUSY)
    if said.returncode:
        stop(f"{host} does not answer: off, or asleep ({said.stderr.strip().splitlines()[-1:]})", BUSY)
    if said.stdout.strip() != "mindtide":
        stop(f"STOP: on {host} we are {said.stdout.strip()!r}, not mindtide. Do nothing there and tell the owner", 77)


def toggle(host):
    """True unless the owner has said BUSY, or nobody can say."""
    said = subprocess.run([os.path.join(SCRIPTS, "dash"), "free", host], text=True, capture_output=True)
    return said.returncode == 0


def ready(host, beside=False):
    """Before anything is sent there: is it us, is it free, is there room?"""
    ours(host)
    sync(host, [os.path.join(HERE, "guard.sh")], ".guard/")
    if not toggle(host):
        stop(f"{host} is BUSY: the owner has set it so, or the dashboard does not answer", BUSY)
    ssh(host, "rm -f ~/.hold; touch ~/.free", timeout=25)
    seen = look(host, beside)
    if seen.get("free") != "yes":
        stop(f"{host}: {seen.get('free', 'does not say whether it is free')}", BUSY)
    if int(seen.get("room") or 0) < LEAST_GB[host]:
        stop(f"{host} has only {seen.get('room')} GB of disk left, {LEAST_GB[host]} must stay", 78)


def sync(host, what, to, back=False, more=()):
    if back:
        os.makedirs(to if to.endswith("/") else os.path.dirname(to) or ".", exist_ok=True)
    else:
        ssh(host, f"mkdir -p {shlex.quote(to)}")
    ends = [f"{host}:{w}" for w in what] + [to] if back else [*what, f"{host}:{to}"]
    made = subprocess.run(["rsync", "-a", "-e", " ".join(SSH), *more, *ends], text=True, capture_output=True)
    if made.returncode:
        stop(f"rsync with {host}: {made.stderr.strip()}")


def alone(host):
    """One job at a time on each. The lock goes when we do."""
    lock = open(os.path.join(WORK, f".{host}.lock"), "a")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        print(f"waiting: another job runs on {host}", flush=True)
        fcntl.flock(lock, fcntl.LOCK_EX)
    os.set_inheritable(lock.fileno(), False)
    return lock


def look(host, beside=False):
    """What the machine says of itself: free, temp, room."""
    said = ssh(host, f"{'BESIDE=1 ' if beside else ''}bash .guard/guard.sh 0 0 - --look", timeout=40).stdout
    return dict(line[2:].split(" ", 1) for line in said.splitlines() if line.startswith("@@") and " " in line)


def run(host, command, pictures="-", hear=lambda what, words: None, say=print, beside=False, limit=0):
    """Inside the guard. `hear` gets what it tells; the rest goes to `say`. Gives the command's own end."""
    line = f"touch ~/.free; {'BESIDE=1 ' if beside else ''}LIMIT={int(limit)} exec bash .guard/guard.sh {HOT[host]} {LEAST_GB[host]} {shlex.quote(pictures)} bash -c {shlex.quote(command)}"
    job = subprocess.Popen([*SSH, host, line], text=True, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, errors="replace")
    ended = threading.Event()

    def watch():
        """Every ten seconds the owner's toggle, and a sign that kora is still here. If it does not get through, the
        guard hears nothing and stands still by itself, so there is nothing to remember here."""
        while True:
            try:
                word = "rm -f ~/.hold" if toggle(host) else "echo 'the owner has set BUSY' > ~/.hold"
                ssh(host, f"{word}; touch ~/.free", timeout=20)
            except Exception as wrong:  # whatever it was: again in ten seconds
                print(f"{host}: {type(wrong).__name__} while telling it that kora is here", file=sys.stderr, flush=True)
            if ended.wait(10):
                return

    watcher = threading.Thread(target=watch)
    watcher.start()
    try:
        for text in job.stdout:
            text = text.rstrip("\n")
            if text.startswith("@@"):
                what, _, words = text[2:].partition(" ")
                if what in ("busy", "refused", "waiting", "working"):
                    print(f"{host}: {what} {words}".rstrip(), flush=True)
                hear(what, words)
            else:
                say(text)
        return job.wait()
    finally:
        ended.set()
        if job.poll() is None:
            job.terminate()
        watcher.join()
