"""One line for all Blender jobs. The first in it takes the first machine that is free: zion, which is about
four times as quick, else rhea, else kora.

Two kinds of work, each with a line of its own: `build` makes the model, `pictures` draws it. rhea has a place for each, side by
side, since the one keeps its processor busy and the other its card. zion has one place for both, beside our builds and
games there. kora only builds, with 3 GB at most, and never what needs a card: its own is for measuring speeds.
"""
import contextlib, fcntl, os, time
import afar

HOSTS = {"build": ("zion", "rhea", "kora"), "pictures": ("zion", "rhea")}
PLACE = {("rhea", "build"): ".rhea-blender.lock", ("rhea", "pictures"): ".rhea-pictures.lock", ("zion", "build"): ".zion-blender.lock",
         ("zion", "pictures"): ".zion-blender.lock", ("kora", "build"): ".kora-blender.lock"}
MEASURING = "/home/kora/mindtide-board/.measuring"
AGAIN = 30  # seconds until a machine that was not ours to use is asked again


class Line:
    """Our place in the line, kept while we go from one machine to the next."""

    def __init__(self, kind, hosts):
        self.kind, self.hosts, self.no = kind, [h for h in hosts if h in HOSTS[kind]], {}
        self.folder = os.path.join(afar.WORK, ".blender-line", kind)
        os.makedirs(self.folder, exist_ok=True)
        self.when, self.name, self.lock = f"{time.time():017.6f}-{os.getpid()}", "", None
        self.stand()

    def stand(self):
        """Our name says where we may go, so that nobody waits behind us for a machine that we cannot use."""
        name = f"{self.when}-{'+'.join(self.hosts)}"
        lock = open(os.path.join(self.folder, "." + name), "w")
        fcntl.flock(lock, fcntl.LOCK_EX)  # held before it can be seen, or somebody takes it for a dead one's
        os.rename(lock.name, os.path.join(self.folder, name))
        self.leave()
        self.name, self.lock = name, lock

    def leave(self):
        if self.lock:
            with contextlib.suppress(OSError):
                os.remove(os.path.join(self.folder, self.name))
            self.lock.close()
            self.lock = None

    def never(self, host):
        self.hosts = [h for h in self.hosts if h != host]
        self.stand()

    def first(self, host):
        for name in sorted(os.listdir(self.folder)):
            if name == self.name:
                return True
            if name.startswith(".") or host not in name.split("-", 2)[2].split("+"):
                continue
            path = os.path.join(self.folder, name)
            with contextlib.suppress(OSError), open(path) as other:
                try:
                    fcntl.flock(other, fcntl.LOCK_EX | fcntl.LOCK_NB)
                except OSError:
                    return False
                os.remove(path)  # whoever stood here is gone
        return True

    def take(self, host):
        """Its locks if there is a place and the machine is ours to use, else None. Why not, if it is the machine: `no`."""
        why, until = self.no.get(host, ("", 0))
        if time.monotonic() < until:
            return None
        self.no.pop(host, None)
        if host == "kora" and not afar.free_to_share(MEASURING):
            return None
        if host == "rhea" and afar.taken(".rhea-first.lock"):  # pictures for the bus, see PICTURES_FIRST
            return None
        # An older copy of these scripts takes a machine alone; then there is no place beside it.
        old = None if host == "kora" else afar.grab(f".{host}.lock", fcntl.LOCK_SH)
        if host != "kora" and not old:
            return None
        lock = afar.grab(PLACE[host, self.kind])
        if lock and host != "kora":
            why = afar.ready(host, tell=True, kind="blender")
            if why:
                self.no[host] = (why, time.monotonic() + AGAIN)
                lock.close()
                lock = None
        if lock:
            return [k for k in (lock, old) if k]
        if old:
            old.close()

    @contextlib.contextmanager
    def turn(self):
        """Waits until we are first and a machine is free, and gives its name. Ends with 75 if none is ours to use."""
        told = False
        try:
            while True:
                for host in self.hosts:
                    if self.first(host) and (locks := self.take(host)):
                        break
                else:
                    if all(h in self.no for h in self.hosts):
                        afar.stop("\n".join(why for why, _ in self.no.values()) or "no machine is left for this", afar.BUSY)
                    if not told:
                        print(f"waiting in line for {' or '.join(self.hosts)}, {len(os.listdir(self.folder))} in it", flush=True)
                        told = True
                    time.sleep(1)
                    continue
                break
        except BaseException:
            self.leave()
            raise
        self.leave()
        try:
            yield host
        finally:
            for lock in locks:
                lock.close()
