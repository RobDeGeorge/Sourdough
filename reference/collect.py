"""Fetch reference photographs from Wikimedia Commons, with their credits.

    python3 -I reference/collect.py find lighthouses          list judged categories
    python3 -I reference/collect.py list "Quality images of lighthouses"
    python3 -I reference/collect.py get lighthouse "File:Some lighthouse.jpg" ...

Look through a list, choose by eye, then get the ones worth copying. Pictures
land in reference/<subject>/ and credits in reference/SOURCES.md. They are for
looking at, never for use as textures in the world.
"""

import json
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
AGENT = {"User-Agent": "reference-photo-collector/1.0"}
FREE = re.compile(r"^(CC0|CC BY|Public domain|PD)", re.I)


def fetch(url):
    """One request at a time, unhurried; when told to wait, wait."""
    for _ in range(4):
        time.sleep(3)
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=40) as r:
                return r.read(12_000_000)
        except urllib.error.HTTPError as e:
            if e.code != 429:
                raise
            time.sleep(max(20, min(int(e.headers.get("Retry-After") or 60), 300)))
    sys.exit("the site asked us to slow down; try again later")


def ask(**what):
    query = urllib.parse.urlencode({"action": "query", "format": "json", **what})
    reply = json.loads(fetch(f"https://commons.wikimedia.org/w/api.php?{query}"))
    if "error" in reply:
        sys.exit(f"Commons said: {reply['error'].get('info')}")
    return reply.get("query", {})


def find(*words):
    for word in words:
        for judged in ("Quality images of ", "Featured pictures of "):
            for c in ask(list="allcategories", acprefix=judged + word, aclimit=12)["allcategories"]:
                print(c["*"])


def show(*categories):
    for category in categories:
        print("#", category)
        for m in ask(list="categorymembers", cmtitle=f"Category:{category}", cmlimit=100)["categorymembers"]:
            print(m["title"])


def get(subject, *titles):
    if not re.fullmatch(r"[a-z0-9_-]+", subject):
        sys.exit("subject: a-z 0-9 _ -")
    pages = ask(titles="|".join(titles), prop="imageinfo", iiprop="url|extmetadata|mime", iiurlwidth=960)["pages"]
    folder = HERE / subject
    folder.mkdir(exist_ok=True)
    sources = HERE / "SOURCES.md"
    if not sources.exists():
        sources.write_text("# Reference photographs\n\nFor looking at, not for use in the world.\n\n"
                           "| file | title | by | licence |\n|---|---|---|---|\n")
    number = len(list(folder.glob("*.jpg")))
    for page in pages.values():
        info = (page.get("imageinfo") or [None])[0]
        meta = (info or {}).get("extmetadata", {})
        licence = meta.get("LicenseShortName", {}).get("value", "")
        if not info or info["mime"] != "image/jpeg" or not FREE.match(licence):
            print("skipped", page.get("title"), licence)
            continue
        data = fetch(info["thumburl"])
        if data[:3] != b"\xff\xd8\xff":
            print("not a jpeg", page["title"])
            continue
        number += 1
        name = f"{number:02d}.jpg"
        (folder / name).write_bytes(data)
        artist = " ".join(re.sub(r"<[^>]+>|\|", " ", meta.get("Artist", {}).get("value", "unknown")).split())[:80]
        with sources.open("a") as f:
            f.write(f"| `{subject}/{name}` | [{page['title'][5:65]}]({info['descriptionurl']}) | {artist} | {licence} |\n")
        print("got", subject, name, page["title"])


{"find": find, "list": show, "get": get}[sys.argv[1]](*sys.argv[2:])
