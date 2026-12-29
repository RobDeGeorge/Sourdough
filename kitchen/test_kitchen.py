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
    def __init__(self, room: str, name: str):
        self.top = os.path.join(room, name)
        for part in ("kitchen", "scripts"):
            shutil.copytree(os.path.join(TOP, part), os.path.join(self.top, part), ignore=shutil.ignore_patterns("__pycache__", "settings.json"), symlinks=True)
        subprocess.run(["git", "-C", self.top, "init", "-q"], check=True)
        self.said = self.run("kitchen/new")
        with open(os.path.join(self.top, "kitchen", "settings.json"), encoding="utf-8") as fh:
            self.settings = json.load(fh)
        self.port, self.data = self.settings["port"], self.settings["data"]
        self.job = None

    def change(self, **more) -> None:
        self.settings.update(more)
        with open(os.path.join(self.top, "kitchen", "settings.json"), "w", encoding="utf-8") as fh:
            json.dump(self.settings, fh)

    def run(self, *words, code: int = 0) -> str:
        done = subprocess.run([sys.executable, *words], cwd=self.top, env=CLEAN, capture_output=True, text=True)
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
        c.change(home=["10.0.0.0/24"], machines=[{"name": "desk", "agents_only": True}, {"name": "attic", "addresses": ["10.0.0.3"], "agents_only": True}])
        self.assertEqual(c.run("-c", ask).strip(), "True False True 'desk' 'attic'")
        c.start()
        try:
            self.assertEqual(c.press("tell", {"how": "tell", "text": "faster"})[1]["counts"], False)
        finally:
            c.stop()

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
