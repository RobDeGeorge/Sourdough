#!/usr/bin/env python3
"""desktop_list.py <dist> <version> <what>: what the launcher (web/desktop/mindtide.py) fetches, with checksums.
Run in the checkout: the world's files are those git knows under assets/ and those of assets/made.txt, as the server hands them out."""
import hashlib, json, os, subprocess, sys

dist, version, what = sys.argv[1:4]
names = subprocess.run(["git", "ls-files", "-z", "assets"], capture_output=True, text=True, check=True).stdout.split("\0")
# And what is too big for git and came by its number: assets/made.txt.
names += subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "made.py"), "list", "."], stdout=subprocess.PIPE, text=True, check=True).stdout.splitlines()
files = []
for path, real, url in [("mindtide", f"{dist}/desktop/mindtide", "/desktop/mindtide")] + [(n, n, "/" + n) for n in names if n]:
    data = open(real, "rb").read()
    files.append({"path": path, "url": url, "size": len(data), "sha256": hashlib.sha256(data).hexdigest()})
launcher = hashlib.sha256(open(f"{dist}/desktop/mindtide.py", "rb").read()).hexdigest()
# The short one last: the game asks for it, and it speaks of the long one.
for name, words in (("files.json", {"version": version, "launcher": launcher, "files": files}), ("version.json", {"version": version, "what": what[:120]})):
    with open(f"{dist}/desktop/{name}.new", "w") as out:
        json.dump(words, out)
    os.replace(f"{dist}/desktop/{name}.new", f"{dist}/desktop/{name}")
# Signed with the key that only this account can read; the launcher holds the other half: `KEY` there.
key = os.environ.get("MINDTIDE_SIGNING_KEY", os.path.expanduser("~/.local/share/mindtide-signing/desktop"))
if os.path.exists(f"{dist}/desktop/files.json.sig"):
    os.unlink(f"{dist}/desktop/files.json.sig")
subprocess.run(["ssh-keygen", "-q", "-Y", "sign", "-f", key, "-n", "mindtide-desktop", f"{dist}/desktop/files.json"], check=True, stderr=subprocess.DEVNULL)
print(f"desktop: {len(files)} files, {sum(f['size'] for f in files) / 1e6:.0f} MB, version {version}")
