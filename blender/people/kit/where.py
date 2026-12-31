"""Where the scripts find what they build from. The base body lies outside git (docs/people.md): the folder that has `mpfb` in it is named by
BASEBODY, else it is ~/mindtide-work/basebody. The pages' heads and wardrobe are in the repository."""
import os, pathlib

BASE = pathlib.Path(os.environ.get("BASEBODY") or pathlib.Path.home() / "mindtide-work/basebody")
PAGE = pathlib.Path(__file__).resolve().parents[3] / "assets/things/people/page"


def weights():
    """The makers' weights: how much each bone moves each point of the base body."""
    file = BASE / "mpfb/src/mpfb/data/rigs/standard/weights.default.json"
    if not file.is_file():
        raise SystemExit(f"No base body at {file}. Set BASEBODY to the folder that has mpfb in it; docs/people.md says where it comes from.")
    return file


def page(name):
    file = PAGE / name
    if not file.is_file():
        raise SystemExit(f"{file} is missing.")
    return file
