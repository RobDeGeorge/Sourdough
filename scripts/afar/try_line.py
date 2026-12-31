"""The line for Blender jobs with faked machines, on kora: python3 scripts/afar/try_line.py; about half a minute."""
import os, signal, subprocess, sys, tempfile, time
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)
JOB = """
import os, sys, time
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import afar, line
afar.WORK = sys.argv[2]; line.MEASURING = afar.WORK + "/measuring"; line.AGAIN = 1
afar.ready = lambda host, **_: "BUSY" if os.path.exists(afar.WORK + "/busy-" + host) else None
name, kind, hosts, lasts = sys.argv[3:7]
with line.Line(kind, hosts.split("+")).turn() as host:
    open(afar.WORK + "/said", "a").write(f"{name}:{host} ")
    time.sleep(float(lasts))
"""
right, wrong, jobs = 0, 0, []


def t(what, well):
    global right, wrong
    right, wrong = right + bool(well), wrong + (not well)
    if not well:
        print(f"WRONG: {what}; said: {said()}")


def said():
    return open(room + "/said").read().split() if os.path.exists(room + "/said") else []


def go(name, kind="build", hosts="rhea+zion+kora", lasts=30.0):
    job = subprocess.Popen([sys.executable, "-c", JOB, HERE, room, name, kind, hosts, str(lasts)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    jobs.append(job)
    time.sleep(0.5)
    return job


def fresh():
    global room
    for job in jobs:
        job.kill(); job.wait()
    jobs.clear()
    room = tempfile.mkdtemp(prefix="line-", dir="/home/kora/mindtide-work/.tmp")


def busy(host, yes=True):
    open(f"{room}/busy-{host}", "w").close() if yes else os.remove(f"{room}/busy-{host}")


room = ""
fresh(); a, b, c, d, e = go("a"), go("b"), go("c"), go("d"), go("e")
t("three go to three machines", said() == ["a:rhea", "b:zion", "c:kora"])
go("p", "pictures", "rhea+zion"); t("pictures go beside a build on rhea", said()[-1] == "p:rhea")
go("q", "pictures", "rhea+zion"); t("zion has one place for both", len(said()) == 4)
b.kill(); time.sleep(3); t("who is first gets the next machine, and pictures only what is left", said()[4] in ("d:zion", "q:zion") and len(said()) == 5)
a.kill(); time.sleep(3); t("and so on", {"d", "q", "e"} >= {s[0] for s in said()[4:]} and len(said()) == 6)

fresh(); a, b = go("a"), go("b"); card = go("card", hosts="rhea+zion"); go("small")
t("who needs a card does not hold up kora", said() == ["a:rhea", "b:zion", "small:kora"])
late = go("late", hosts="rhea+zion"); a.kill(); time.sleep(2.5); t("in the order they came", said()[-1] == "card:rhea")

fresh(); go("a", hosts="rhea"); gone = go("gone", hosts="rhea"); after = go("after", hosts="rhea", lasts=0.1); gone.kill(); jobs[0].kill(); time.sleep(2.5)
t("a dead one in line holds up nobody", said() == ["a:rhea", "after:rhea"]); t("nothing is left behind", after.wait() == 0 and not [n for n in os.listdir(room + "/.blender-line/build") if "gone" not in n])

fresh(); busy("rhea"); go("a"); t("not on a machine that its owner uses", said() == ["a:zion"])
go("b", hosts="rhea+zion"); t("waits if another is only taken", said() == ["a:zion"]); busy("rhea", False); time.sleep(3); t("and goes there when it is free again", said()[-1] == "b:rhea")
fresh(); busy("rhea"); busy("zion"); a = go("a", "pictures", "rhea+zion"); time.sleep(1); t("ends with 75 if none is ours to use", a.poll() == 75)

fresh(); holds = subprocess.Popen(["flock", room + "/.rhea.lock", "sleep", "30"]); jobs.append(holds); time.sleep(0.3); go("a"); t("never beside an older copy", said() == ["a:zion"])
fresh(); jobs.append(subprocess.Popen(["flock", room + "/measuring", "sleep", "30"])); time.sleep(0.3); go("a", hosts="kora"); t("not on kora while somebody measures", said() == [])
fresh(); [go(f"{n:02}", lasts=0.4) for n in range(8)]; time.sleep(6); t("all get their turn", sorted(s[:2] for s in said()) == [f"{n:02}" for n in range(8)])
PLACE = """
import sys, time
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import afar
afar.WORK = sys.argv[2]
with afar.place(sys.argv[3], sys.argv[4]):
    open(afar.WORK + "/said", "a").write(f"{sys.argv[4]} ")
    time.sleep(1.5)
    open(afar.WORK + "/said", "a").write(f"{sys.argv[4]}-ends ")
"""


def at_once(host, *kinds):
    fresh()
    for kind in kinds:
        jobs.append(subprocess.Popen([sys.executable, "-c", PLACE, HERE, room, host, kind], stdout=subprocess.DEVNULL))
        time.sleep(0.4)
    [job.wait() for job in jobs]
    return said()


t("on zion a whole build and a small one go one after the other", at_once("zion", "release", "build") == ["release", "release-ends", "build", "build-ends"])
t("a game there goes beside a build", at_once("zion", "build", "game")[:2] == ["build", "game"])
t("on rhea one thing at a time", at_once("rhea", "build", "game") == ["build", "build-ends", "game", "game-ends"])
fresh()
os.system("pkill -f 'flock /home/kora/mindtide-work/.tmp/line-' ; rm -rf /home/kora/mindtide-work/.tmp/line-*")
print(f"{right} right, {wrong} wrong")
sys.exit(wrong > 0)
