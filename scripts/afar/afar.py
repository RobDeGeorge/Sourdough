"""Work on zion and rhea over ssh: `scripts/zion` and `scripts/rhea-blender`.

Both are the owner's own machines. We are `mindtide` there, without admin rights, and everything runs inside
`guard.sh`, which stands still while a game runs, while the owner's toggle says BUSY, or while the card is too hot.
Never send anything to the owner's dashboard from zion: what comes from there counts as the owner's own answer.
"""
import contextlib, fcntl, os, re, shlex, stat, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.realpath(__file__))
SCRIPTS = os.path.dirname(HERE)
WORK = "/home/kora/mindtide-work"
SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"]
# Card or processor: there we stand still, and go on below ten less; 0 is no limit of ours. The owner's numbers. rhea slows itself down when
# it is hot: "Can we just let it run hot and have it thermal throttle", 29 December. If it ever switches itself off: back to 92 at once.
HOT = {"zion": 85, "rhea": 0}
# Which threads are ours, six for each kind of work. rhea's fast cores are 0 to 11, two threads each. A game has two of them since
# 29 December: a picture takes 37 ms there instead of 80 on the slow ones. A build or a game alone brings the processor to 94 to 100 C,
# so nothing goes beside it: `place`.
CORES = {"zion": {"build": "0-2,8-10", "game": "3-5,11-13", "bake": "0-2,8-10", "blender": "3-5,11-13"},
         "rhea": {"build": "0,2,4,6,8,10", "game": "0,2", "blender": "0,2,4,6,8,10", "pictures": "0,2,4,6,8,10"}}
LEAST_GB = {"zion": 15, "rhea": 20}
SIDE_BY_SIDE = 2  # so many games of ours at once on zion, and one build beside them
TOLD = re.compile(r"@@(waiting|working|temp|busy|refused|picture)\b")
BUSY = 75  # what we end with when it is not our turn: build on kora instead, or wait


class Stopped(SystemExit):
    def __init__(self, why, code):
        super().__init__(code)
        self.why = why


def stop(why, code=1):
    print(why, file=sys.stderr)
    raise Stopped(why, code)


# Tailscale lets nobody in until the owner has confirmed it. Only they may: no link is opened, and none is shown.
CHECK = "requires an additional check"


def not_let_in(host):
    stop(f"{host} is on, but Tailscale wants the owner to confirm our login first (\"{CHECK}\"). Only the owner can do that: "
         "no agent opens the link or tries another way in. What runs on kora goes on there, the rest waits", BUSY)


ASKED_FOR = ("zion",)  # the owner's own machine: ours only while it is written down that they gave it to us


def away(host):
    """Why this machine is not ours at the moment, or nothing. Two files on kora for all of us, written by scripts/zion away and
    back: as long as .zion-away lies there nobody logs in, not even to see whether the machine is free. And zion is shut as well
    when .zion-back is missing: the first file got lost once, and a build went there against the owner's word (29 December)."""
    try:
        with open(os.path.join(WORK, f".{host}-away")) as f:
            return f.read().strip() or "nobody wrote down why"
    except FileNotFoundError:
        pass
    if host in ASKED_FOR and not os.path.exists(os.path.join(WORK, f".{host}-back")):
        return f'nobody wrote down that the owner gave it back: scripts/zion back {host} "their words, and when"'
    return ""


def not_away(host):
    why = away(host)
    if why:
        stop(f"{host} is not ours at the moment, nobody logs in there: {why}", BUSY)


def spoken(host, command, timeout=None):
    """As subprocess.run, but it ends at once when the login waits for the owner, for that would hang for ever."""
    not_away(host)
    job = subprocess.Popen(command, text=True, errors="replace", stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    out, err, held = [], [], threading.Event()

    def listen(stream, into):
        with contextlib.suppress(ValueError, OSError):
            for text in stream:
                into.append(text)
                if into is err and CHECK in text:
                    held.set()
                    job.kill()

    ears = [threading.Thread(target=listen, args=a, daemon=True) for a in ((job.stdout, out), (job.stderr, err))]
    for ear in ears:
        ear.start()
    try:
        job.wait(timeout)
    except BaseException:
        job.kill()
        job.wait()
        raise
    for ear in ears:
        ear.join(5)
    if held.is_set():
        not_let_in(host)
    return subprocess.CompletedProcess(command, job.returncode, "".join(out), "".join(err))


def ssh(host, command, timeout=None):
    return spoken(host, [*SSH, host, command], timeout)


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
    if away(host):
        return False
    said = subprocess.run([os.path.join(SCRIPTS, "dash"), "free", host], text=True, capture_output=True)
    return said.returncode == 0


def ready(host, beside=False, tell=False, kind="game"):
    """Before anything is sent there: is it us, is it free, is there room? If not it ends, or with `tell` says why.
    That we are somebody else there always ends it."""
    try:
        ready_or_stop(host, beside, kind)
    except Stopped as no:
        if not tell or no.code == 77:
            raise
        return no.why


def ready_or_stop(host, beside, kind):
    ours(host)
    sync(host, [os.path.join(HERE, "guard.sh")], ".guard/")
    if not toggle(host):
        stop(f"{host} is BUSY: the owner has set it so, or the dashboard does not answer", BUSY)
    ssh(host, "rm -f ~/.hold; touch ~/.free", timeout=25)
    seen = look(host, beside, kind)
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
    made = spoken(host, ["rsync", "-a", "-e", " ".join(SSH), *more, *ends])
    if made.returncode:
        stop(f"rsync with {host}: {made.stderr.strip()}", BUSY)  # not the work's fault: somewhere else, or later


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


def grab(name, how=fcntl.LOCK_EX):
    """The open lock, or None if somebody has it."""
    lock = open(os.path.join(WORK, name), "a")
    try:
        fcntl.flock(lock, how | fcntl.LOCK_NB)
        return lock
    except OSError:
        lock.close()


def together(host):
    """The other side of `alone`: many of us at once, but never beside a scripts/zion of before, which takes it alone."""
    lock = open(os.path.join(WORK, f".{host}.lock"), "a")
    if not grab(f".{host}.lock", fcntl.LOCK_SH):
        print(f"waiting: an older scripts/{host} is at work", flush=True)
    fcntl.flock(lock, fcntl.LOCK_SH)
    return lock


def free_to_share(path):
    """Does nobody hold it alone?"""
    lock = grab(path, fcntl.LOCK_SH)
    if lock:
        lock.close()
    return bool(lock)


def taken(name):
    lock = grab(name)
    if lock:
        lock.close()
    return not lock


# Until then pictures and walks for the bus go before Blender on rhea: it begins nothing new there while one waits or runs.
# After that Blender comes first there again. (claude-9, for the night to 28 December)
PICTURES_FIRST = time.mktime((2026, 12, 28, 9, 0, 0, 0, 0, -1))


def blender_on_rhea():
    """Not `.rhea.lock`: our own builds hold that one too."""
    return taken(".rhea-blender.lock") or taken(".rhea-pictures.lock")


def besides(host, what):
    """What else is taken together with a place. On rhea the whole machine: a build beside a game brought its processor to 97 C, both were
    held by turns, and a walk had 4 pictures a second (29 December). On zion the one compiling: a build looks at the memory as it
    begins and needs most of it minutes later, so two of them each saw enough, and there was not (30 December)."""
    return "job" if host == "rhea" else "compile" if host == "zion" and what in ("build", "release") else None


def full(host, what, many=1):
    return all(taken(f".{host}-{what}-{n}.lock") for n in range(many)) or besides(host, what) == "compile" and taken(f".{host}-compile-0.lock")


@contextlib.contextmanager
def place(host, what, many=1):
    """A place for `what`, with what goes besides."""
    more = besides(host, what)
    with one_of(host, what, many) as n, one_of(host, more) if more else contextlib.nullcontext():
        yield n


@contextlib.contextmanager
def one_of(host, what, many=1):
    """One of so many places for `what` on that machine; gives its number, and waits while all are taken.
    A full check (MT_FIRST) gets the next one that falls free: everybody's going live waits for it. What runs, runs on."""
    told, name = False, f".{host}-{what}-first.lock"
    first = open(os.path.join(WORK, name), "a") if os.environ.get("MT_FIRST") else None
    if first:
        fcntl.flock(first, fcntl.LOCK_SH)
    while not (got := (first or not taken(name)) and next(((n, lock) for n in range(many) if (lock := grab(f".{host}-{what}-{n}.lock"))), None)):
        if not told:
            print(f"waiting: {'another ' + what + ' goes' if many == 1 else f'{many} {what}s go'} on {host} already", flush=True)
            told = time.monotonic()
        elif told is not True and time.monotonic() - told > 30 and not first and not stat.S_ISREG(os.fstat(1).st_mode):
            # Into a file nobody stands by and waits. Half of four hours went by that way.
            print("still in line: start me with run_in_background and go on with something else", flush=True)
            told = True
        time.sleep(1)
    if first:
        first.close()
    try:
        yield got[0]
    finally:
        got[1].close()


def look(host, beside=False, kind="game"):
    """What the machine says of itself: free, temp, room."""
    said = ssh(host, f"{'BESIDE=1 ' if beside else ''}KIND={kind} bash .guard/guard.sh 0 0 - --look", timeout=40).stdout
    return dict(line[2:].split(" ", 1) for line in said.splitlines() if line.startswith("@@") and " " in line)


def run(host, command, pictures="-", hear=lambda what, words: None, say=print, beside=False, limit=0, low=3, cores="game", patience=600, nice=10, need=6):
    """Inside the guard, which begins only with `need` GB of memory free. `hear` gets what it tells; the rest goes to `say`. Gives the command's own end."""
    not_away(host)
    heard = f".free-{os.getpid()}"  # our own: what another job of ours says of kora says nothing about this one
    line = f"touch ~/.free ~/{heard}; {'BESIDE=1 ' if beside else ''}HEARD={heard} LIMIT={int(limit)} LOW={int(low)} NEED={int(need)} PATIENCE={int(patience)} KIND={cores} NICE={int(nice)} CORES={CORES[host][cores]} exec bash .guard/guard.sh {HOT[host]} {LEAST_GB[host]} {shlex.quote(pictures)} bash -c {shlex.quote(command)}"
    job = subprocess.Popen([*SSH, host, line], text=True, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, errors="replace")
    ended = threading.Event()

    def watch():
        """Every ten seconds the owner's toggle, and a sign that kora is still here. If it does not get through, the
        guard hears nothing and stands still by itself, so there is nothing to remember here."""
        while True:
            try:
                word = "rm -f ~/.hold" if toggle(host) else "echo 'the owner has set BUSY' > ~/.hold"
                ssh(host, f"{word}; touch ~/.free ~/{heard}", timeout=20)
            except (Exception, Stopped) as wrong:  # whatever it was: again in ten seconds
                print(f"{host}: {type(wrong).__name__} while telling it that kora is here", file=sys.stderr, flush=True)
            if ended.wait(10):
                return

    began, heats = time.monotonic(), []
    warm, hot = 0, False  # how often it has stood still for the heat: told once, and how often at the end
    watcher = threading.Thread(target=watch)
    watcher.start()
    try:
        for text in job.stdout:
            text = text.rstrip("\n")
            if CHECK in text and text.startswith("#"):  # as Tailscale says it, not a file that speaks of it
                job.kill()
                not_let_in(host)
            inside = TOLD.search(text)
            if inside and inside.start():  # the guard spoke in the middle of a line, as among the dots of the unit tests
                say(text[:inside.start()])
                text = text[inside.start():]
            if text.startswith("@@"):
                what, _, words = text[2:].partition(" ")
                if what in ("waiting", "busy", "refused"):  # "working" ends the pause, not what is said about it
                    hot = what == "waiting" and words.startswith("too hot")
                warm += hot and what == "waiting"
                if what in ("busy", "refused", "waiting", "working") and (not hot or (warm == 1 and what == "waiting")):
                    print(f"{host}: {what} {words}".rstrip(), flush=True)
                if what == "temp" and words.isdigit():
                    heats.append(int(words))
                hear(what, words)
            else:
                say(text)
        if warm > 1:
            print(f"{host}: stood still {warm} times because it was too hot", flush=True)
        return job.wait()
    finally:
        if heats:  # for the owner: how hot it got, and whether it was gone in the middle of something (ended with 255)
            with contextlib.suppress(OSError), open(os.path.join(WORK, f".{host}-heat.log"), "a") as f:
                f.write(f"{time.strftime('%F %T')}  {cores}  {(time.monotonic() - began) / 60:.1f} min  mean {sum(heats) / len(heats):.0f} C  hottest {max(heats)} C  ended with {job.poll()}\n")
        ended.set()
        if job.poll() is None:
            job.terminate()
        watcher.join()
        with contextlib.suppress(subprocess.TimeoutExpired, Stopped):
            ssh(host, f"rm -f ~/{heard}", timeout=20)
