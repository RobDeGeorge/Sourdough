"""python3 -m unittest kitchen/test_kitchen.py    two empty projects at once, each with a server of its own; nothing outside a temporary folder is touched."""
import http.client
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

sys.dont_write_bytecode = True
TOP = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
CLEAN = {k: v for k, v in os.environ.items() if not k.startswith(("MINDTIDE_", "KITCHEN_")) and k != "AGENT"} | {"PYTHONDONTWRITEBYTECODE": "1"}


class Project:
    def __init__(self, room: str, name: str, files=None, then=None, **new):
        self.top = os.path.join(room, name)
        for part in ("kitchen", "scripts"):
            shutil.copytree(os.path.join(TOP, part), os.path.join(self.top, part), ignore=shutil.ignore_patterns("__pycache__", "settings.json"), symlinks=True)
        subprocess.run(["git", "-C", self.top, "init", "-q"], check=True)
        for file, text in (files or {}).items():
            with open(os.path.join(self.top, file), "w", encoding="utf-8") as fh:
                fh.write(text)
        if files:
            subprocess.run(["git", "-C", self.top, "add", *files], check=True)
            self.run("kitchen/new", "--mark")
        for file, text in (then or {}).items():
            with open(os.path.join(self.top, file), "a", encoding="utf-8") as fh:
                fh.write(text)
        self.said = self.run("kitchen/new", **{"board": "/nowhere", **new})
        if new.get("code"):
            return
        with open(os.path.join(self.top, "kitchen", "settings.json"), encoding="utf-8") as fh:
            self.settings = json.load(fh)
        self.port, self.data = self.settings["port"], self.settings["data"]
        self.job = None

    def change(self, **more) -> None:
        self.settings.update(more)
        with open(os.path.join(self.top, "kitchen", "settings.json"), "w", encoding="utf-8") as fh:
            json.dump(self.settings, fh)

    def run(self, *words, code: int = 0, board: str = "") -> str:
        done = subprocess.run([sys.executable, *words], cwd=self.top, env=CLEAN | ({"MINDTIDE_BOARD_DIR": board} if board else {}), capture_output=True, text=True)
        assert done.returncode == code, f"{words}: {done.returncode} {done.stdout} {done.stderr}"
        return done.stdout + done.stderr

    def start(self) -> None:
        self.stop()
        self.job = subprocess.Popen([sys.executable, "kitchen/server.py"], cwd=self.top, env=CLEAN, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:
                self.ask("GET", "/api/status")
                return
            except OSError:
                time.sleep(0.05)
        raise AssertionError("the server does not start")

    def stop(self) -> None:
        if self.job:
            self.job.terminate()
            self.job.wait()
            self.job = None

    def ask(self, how: str, path: str, body=None, **headers) -> tuple[int, object]:
        line = http.client.HTTPConnection("127.0.0.1", self.port, timeout=10)
        head = {"Host": f"127.0.0.1:{self.port}", **{k.replace("_", "-"): v for k, v in headers.items()}}
        line.request(how, path, None if body is None else json.dumps(body), {k: v for k, v in head.items() if v is not None})
        answer = line.getresponse()
        raw = answer.read()
        line.close()
        return answer.status, json.loads(raw) if "json" in (answer.getheader("Content-Type") or "") else raw.decode()

    def press(self, what: str, body: dict, **headers):
        return self.ask("POST", f"/api/dashboard/{what}", body, **{"Origin": f"http://127.0.0.1:{self.port}", **headers})


class Kitchen(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.room = tempfile.mkdtemp(prefix="kitchen-", dir=os.environ.get("KITCHEN_TEST_DIR"))
        cls.a, cls.b = Project(cls.room, "lantern-bay"), Project(cls.room, "red-mesa")
        cls.a.change(machines=[{"name": "bench", "does": "everything"}, {"name": "attic", "does": "builds", "toggle": True}])
        cls.a.start()
        cls.b.start()

    @classmethod
    def tearDownClass(cls):
        cls.a.stop()
        cls.b.stop()
        shutil.rmtree(cls.room)

    def test_an_empty_project_opens(self):
        self.assertNotEqual(self.a.port, self.b.port)
        self.assertIn(f"http://127.0.0.1:{self.a.port}/dashboard", self.a.said)
        c = Project(self.room, "tide-mill")
        c.start()
        try:
            code, page = c.ask("GET", "/dashboard")
            self.assertEqual(code, 200)
            self.assertIn("<h1>tide-mill</h1>", page)
            self.assertNotIn("/*KITCHEN*/", page)
            code, whole = c.ask("GET", "/api/dashboard")
            self.assertEqual((code, whole["needs"], whole["notes"], whole["models"], whole["history"], whole["agents_here"]), (200, [], [], [], [], ""))
            self.assertEqual(c.ask("GET", "/api/board")[0], 200)
            self.assertEqual(c.ask("GET", "/api/dashboard/stream")[1]["items"], [])
        finally:
            c.stop()

    def test_notes_and_tasks_stay_in_their_own_project(self):
        code, said = self.a.press("note", {"text": "more lanterns"})
        self.assertEqual((code, said["counts"]), (200, True))
        self.a.run("scripts/board", "add", "next", "hang the lanterns", "--as", "claude")
        self.assertIn("more lanterns", self.a.run("scripts/notes"))
        self.assertIn("hang the lanterns", self.a.run("scripts/board"))
        self.assertIn("more lanterns", json.dumps(self.a.ask("GET", "/api/dashboard")[1]))
        for text in (self.b.run("scripts/notes"), self.b.run("scripts/board"), json.dumps(self.b.ask("GET", "/api/dashboard")[1])):
            self.assertNotIn("lanterns", text)

    def test_a_question_is_answered_and_says_from_where(self):
        self.b.run("scripts/dash", "ask", "A red bridge over the gorge?", "--kind", "plan", "--as", "claude")
        item = self.b.ask("GET", "/api/dashboard")[1]["needs"][-1]
        self.assertEqual(self.b.press("answer", {"id": item["id"], "mark": "0" * 64, "answer": "yes"})[0], 400)
        code, said = self.b.press("answer", {"id": item["id"], "mark": item["mark"], "answer": "yes"})
        self.assertEqual((code, said["counts"]), (200, True))
        done = next(i for i in self.b.ask("GET", "/api/dashboard")[1]["history"] if i["id"] == item["id"])
        self.assertEqual((done["state"], done["said"][-1]["from"]), ("yes", "127.0.0.1"))
        self.assertRegex(done["said"][-1]["at_iso"], r"^\d{4}-\d\d-\d\dT")
        self.assertIn("YES", self.b.run("scripts/dash", "answers", str(item["id"])))
        # A line put into the file by hand has no seal of the server's.
        with open(os.path.join(self.b.data, "dashboard", "answers.jsonl"), "a", encoding="utf-8") as fh:
            fh.write(json.dumps({"n": 99, "what": "answer", "id": item["id"], "mark": item["mark"], "answer": "no", "at_iso": "2030-01-01T00:00:00Z"}) + "\n")
        self.assertEqual(next(i for i in self.b.ask("GET", "/api/dashboard")[1]["history"] if i["id"] == item["id"])["state"], "yes")

    def test_a_computer_is_set_busy(self):
        self.assertEqual(self.a.press("machine", {"name": "attic", "free": False})[0], 200)
        self.assertIn("BUSY", self.a.run("scripts/dash", "free", "attic", code=1))
        self.assertEqual(self.a.press("machine", {"name": "bench", "free": False})[0], 400)

    def test_what_the_orchestrator_writes_is_seen(self):
        self.a.run("scripts/desk", "now", "Hanging the lanterns", "--as", "claude")
        self.a.run("scripts/desk", "now", "x", "--as", "somebody", code=1)
        for _ in range(100):  # gathered by a thread, every five seconds
            pulse = self.a.ask("GET", "/api/dashboard")[1]["pulse"]
            if pulse and (pulse["orchestrator"] or {}).get("now"):
                break
            time.sleep(0.1)
        self.assertEqual(pulse["orchestrator"]["now"], "Hanging the lanterns")
        self.assertEqual([m["name"] for m in pulse["machines"]], ["bench", "attic"])
        self.assertIsNotNone(pulse["machines"][0]["load"])

    KIT = {"AGENTS.md": "the kit's rules\n", "BOARD.md": "the kit's board\n"}

    def look(self, project: Project) -> dict:
        out = {}
        for file in ("AGENTS.md", "BOARD.md", "AGENTS.template.md", "docs/example/AGENTS.md", "docs/example/BOARD.md", "kitchen/settings.json"):
            path = os.path.join(project.top, file)
            if os.path.isfile(path):
                with open(path, encoding="utf-8") as fh:
                    out[file] = fh.read()
        return out

    @unittest.skipUnless(os.path.isfile(os.path.join(TOP, "kitchen", "AGENTS.template.md")), "no rules for a new project yet")
    def test_the_kits_own_rules_make_room(self):
        p = Project(self.room, "salt-road", self.KIT)
        now = self.look(p)
        self.assertEqual((now["docs/example/AGENTS.md"], now["docs/example/BOARD.md"]), tuple(self.KIT.values()))
        self.assertTrue(now["AGENTS.md"].startswith("# salt-road: rules"))
        self.assertIn("salt-road", now["BOARD.md"])
        self.assertNotIn("AGENTS.template.md", now)
        self.assertIn("docs/example/", p.said)
        p.run("kitchen/new")
        self.assertEqual(self.look(p), now)

    @unittest.skipUnless(os.path.isfile(os.path.join(TOP, "kitchen", "AGENTS.template.md")), "no rules for a new project yet")
    def test_changed_rules_are_left_alone(self):
        for file in self.KIT:
            p = Project(self.room, "changed-" + file[0].lower(), self.KIT, {file: "and one of mine\n"})
            now = self.look(p)
            self.assertEqual({f: now[f] for f in self.KIT}, {**self.KIT, file: self.KIT[file] + "and one of mine\n"})
            self.assertTrue(now["AGENTS.template.md"].startswith("# changed-"))
            self.assertNotIn("docs/example/AGENTS.md", now)

    def test_a_copy_whose_board_is_in_use_is_refused(self):
        p = Project(self.room, "workshop", self.KIT, board=self.a.data, code=1)
        self.assertEqual(self.look(p), self.KIT)
        self.assertFalse(os.path.exists(p.top + "-kitchen"))
        self.assertIn("nothing was changed", p.said)

    def test_a_working_copy_is_refused_and_so_is_a_board_from_elsewhere(self):
        p = Project(self.room, "quarry", self.KIT, board=self.a.data, code=1)
        as_somebody = ["git", "-C", p.top, "-c", "user.name=t", "-c", "user.email=t@localhost"]
        subprocess.run([*as_somebody, "add", "."], check=True)
        subprocess.run([*as_somebody, "commit", "-qm", "x"], check=True)
        copy = os.path.join(self.room, "quarry-copy")
        subprocess.run([*as_somebody, "worktree", "add", "-q", copy], check=True, capture_output=True)
        none = CLEAN | {"MINDTIDE_BOARD_DIR": "/nowhere"}
        done = subprocess.run([sys.executable, "kitchen/new"], cwd=copy, env=none, capture_output=True, text=True)
        self.assertEqual((done.returncode, "working copy" in done.stderr), (1, True))
        os.remove(os.path.join(p.top, "BOARD.md"))
        os.symlink(os.path.join(self.a.data, "BOARD.md"), os.path.join(p.top, "BOARD.md"))
        self.assertIn("works with the board in", p.run("kitchen/new", board="/nowhere", code=1))
        self.assertFalse(os.path.exists(os.path.join(p.top, "kitchen", "settings.json")))
        self.assertFalse(os.path.exists(p.top + "-kitchen"))

    @unittest.skipUnless(os.path.isfile(os.path.join(TOP, "kitchen", "AGENTS.template.md")), "no rules for a new project yet")
    def test_a_project_without_rules_gets_some(self):
        self.assertTrue(self.look(self.a)["AGENTS.md"].startswith("# lantern-bay: rules"))

    def test_the_stream_leaves_out_what_is_private(self):
        gone = {"the password for the wifi is swordfish": "swordfish", "my pin is 4821": "4821", "login: anna / swordfish99": "swordfish", "ssh anna@workshop": "anna", "see http://workshop.local:8123/lamps/3": "workshop",
                "at http://workshop:8123/x": "workshop", "fe80::1a2b:3c4d:5e6f": "1a2b", "from 2001:db8::7 again": "db8", "in C:\\Users\\Anna\\x.png": "Anna", "call +43 660 1234567": "1234567", "at 48.20849, 16.37208 it is": "48.2",
                "password: swordfish": "swordfish", "mail anna@example.org": "anna", "10.0.0.7 answers": "10.0", "http://[fe80::9]:80/x": "fe80"}
        kept = ["The door opens with E, at 11:15:14 it was shut.", "`std::fs::read` and `Vec::new` stay", "http://127.0.0.1:8810/dashboard", "3.5 ms, 60 fps, 12.25 m", "the lantern is lit, and red/blue is fine"]
        ask = "import sys, json; sys.path.insert(0, 'kitchen'); import stream; print(json.dumps([stream.clean(t) for t in json.loads(sys.argv[1])]))"
        said = json.loads(self.a.run("-c", ask, json.dumps([*gone, *kept])))
        for (text, word), now in zip(gone.items(), said):
            self.assertNotIn(word, now, text)
        self.assertEqual(said[len(gone):], kept)

    def test_build_mode_has_a_list(self):
        code, whole = self.a.ask("GET", "/api/build")
        self.assertEqual(code, 200)
        self.assertIsInstance(whole, dict)

    def test_strangers_are_refused(self):
        self.assertEqual(self.a.press("note", {"text": "x"}, Origin="http://elsewhere.example")[0], 403)
        self.assertEqual(self.a.press("note", {"text": "x"}, Origin=None)[0], 403)
        self.assertEqual(self.a.press("note", {"text": "x"}, Host="elsewhere.example", Origin="http://elsewhere.example")[0], 403)
        # The other project's page is another website too.
        self.assertEqual(self.a.press("note", {"text": "x"}, Origin=f"http://127.0.0.1:{self.b.port}")[0], 403)
        for path in ("/dashboard", "/api/dashboard", "/api/notes", "/api/board", "/api/build", "/api/live"):
            self.assertEqual(self.a.ask("GET", path, Host="elsewhere.example")[0], 403, path)
        self.assertEqual(self.a.ask("POST", "/api/notes", {"text": "x", "area": "world"}, Origin="http://elsewhere.example")[0], 403)
        self.assertEqual(self.a.ask("POST", "/api/talk", {"text": "x", "area": "world"}, Host="elsewhere.example")[0], 403)
        for path in ("/desktop/../../kitchen/settings.json", "/preview/%2e%2e/private/seal", "/private/seal", "/kitchen/settings.json"):
            self.assertIn(self.a.ask("GET", path)[0], (403, 404), path)

    def test_who_is_at_home_and_whose_word_counts(self):
        ask = "import sys; sys.path.insert(0, 'kitchen'); import dashboard as d; print(d.at_home('10.0.0.7'), d.at_home('203.0.113.9'), d.at_home('::ffff:127.0.0.1'), repr(d.agents_at('127.0.0.1')), repr(d.agents_at('10.0.0.3')))"
        self.assertEqual(self.b.run("-c", ask).strip(), "False False True '' ''")
        c = Project(self.room, "strict")
        c.change(home=["10.0.0.0/24"], machines=[{"name": "desk", "agents_only": True}, {"name": "attic", "addresses": ["10.0.0.3"], "cards": ["02:00:00:00:00:01"], "agents_only": True}])
        self.assertEqual(c.run("-c", ask).strip(), "True False True 'desk' 'attic'")
        c.start()
        try:
            self.assertEqual(c.press("tell", {"how": "tell", "text": "faster"})[1]["counts"], False)
            c.ask("POST", "/api/notes", {"text": "x", "area": "world", "pos": [0, 0, 0], "target": [0, 0, 1], "mode": "Walk"})
            code, said = c.ask("POST", "/api/notes/1", {"done": True})
            self.assertEqual((code, "where agents work" in said["error"]), (400, True))
        finally:
            c.stop()

    def test_this_computer_is_known_by_any_address_of_its_own(self):
        ask = "import sys; sys.path.insert(0, 'kitchen'); import dashboard as d; print([d.agents_at(*a) for a in (('10.0.0.9', '10.0.0.9'), ('10.0.0.8', '10.0.0.9'), ('fe80::1', 'fe80::1'))])"
        c = Project(self.room, "own-address")
        c.change(home=["10.0.0.0/24"], machines=[{"name": "desk", "agents_only": True}])
        self.assertEqual(c.run("-c", ask).strip(), "['desk', '', 'desk']")
        c.change(machines=[{"name": "desk"}, {"name": "attic", "addresses": ["10.0.0.3"], "agents_only": True}])
        self.assertIn('needs "cards"', c.run("-c", ask, code=1))

    def test_a_failed_start_leaves_nothing_behind(self):
        p = Project(self.room, "no-git", board=self.a.data, code=1)
        tools = os.path.join(self.room, "tools")
        os.makedirs(tools)
        with open(os.path.join(tools, "git"), "w", encoding="utf-8") as fh:
            fh.write('#!/bin/sh\ncase "$*" in *commit*-m*) echo "no signature" >&2; exit 128;; esac\nexec /usr/bin/env PATH="' + os.environ["PATH"] + '" git "$@"\n')
        os.chmod(os.path.join(tools, "git"), 0o755)
        env = CLEAN | {"MINDTIDE_BOARD_DIR": "/nowhere", "PATH": tools + ":" + os.environ["PATH"]}
        before = sorted(os.listdir(self.room))
        done = subprocess.run([sys.executable, "kitchen/new"], cwd=p.top, env=env, capture_output=True, text=True)
        self.assertEqual((done.returncode, "no signature" in done.stderr, "Traceback" in done.stderr), (1, True, False))
        self.assertEqual(sorted(os.listdir(self.room)), before)
        self.assertIn("is a file", p.run("kitchen/new", "--data", os.path.join(tools, "git"), board="/nowhere", code=1))
        self.assertIn("has a kitchen", p.run("kitchen/new", board="/nowhere"))

    def test_the_settings_stay_out_of_git_and_are_made_once(self):
        said = self.a.run("kitchen/new")
        self.assertIn("has its kitchen", said)
        with open(os.path.join(TOP, ".gitignore"), encoding="utf-8") as fh:
            self.assertIn("/kitchen/settings.json", fh.read().splitlines())
        self.assertEqual(os.stat(os.path.join(self.a.data, "private")).st_mode & 0o777, 0o700)
        kept = subprocess.run(["git", "-C", self.a.data, "ls-files"], capture_output=True, text=True).stdout.split()
        self.assertEqual(sorted(kept), [".gitignore", "BOARD.md"])

    def test_the_example_is_read(self):
        c = Project(self.room, "example")
        shutil.copy(os.path.join(TOP, "kitchen", "settings.example.json"), os.path.join(c.top, "kitchen", "settings.json"))
        said = c.run("-c", "import sys, json; sys.path.insert(0, 'kitchen'); import settings, pulse, stream; print(json.dumps(settings.for_page()), settings.ORCHESTRATOR)")
        self.assertIn("planner", said)
        self.assertIsNone(re.search(r"10\.0\.0\.[23]\b(?!:8080)", said), said)


if __name__ == "__main__":
    unittest.main()
