#!/usr/bin/env bash
# Puts together a folder to play the island from, as one packed file: trial.sh <build of zion's, without autotest> <baked island> <folder for it>
# Everything in it is of the one commit the program was built from, and the island is made from that commit's cove.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../.."
dist=$(readlink -f "$1") island=$(readlink -f "$2") to=$(readlink -f "$3")
no() { echo "trial: $*" >&2; exit 1; }
commit=$(sed -n 's/^commit \([0-9a-f]\{7,40\}\)$/\1/p' "$dist/what.txt")
git cat-file -e "$commit^{commit}" 2>/dev/null || no "$dist does not say which commit it is of"
grep -q '^features none' "$dist/what.txt" || no "that is a build for testing: it has no sound"
(cd "$dist" && sha256sum --quiet -c sums.txt) || no "the program is not whole, or Dropbox is not done yet"
(cd "$island" && sha256sum --quiet -c files.txt) || no "the island is not whole"
name=mindtide-island-$commit
[ ! -e "$to/$name.tar.gz" ] || no "$to/$name.tar.gz is there already"
work=$(mktemp -d -p target trial.XXXXXX); trap 'rm -rf -- "$PWD/$work"' EXIT
mkdir "$work/$name"
git archive "$commit" assets | tar -x -C "$work/$name"
cp -r "$island" "$work/$name/assets/areas/island_cove"
# The same sum as island_fits in src/area.rs: an island made from another cove would not open.
python3 - "$work/$name/assets/areas" <<'P' || no "the island was made from another cove than this commit's"
import json, sys
from pathlib import Path
sys.path.insert(0, "blender")
import ast
tree = ast.parse(Path("blender/set_in.py").read_text())
space = {}
exec("import numpy as np", space)
exec(compile(ast.Module([n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "number"], []), "set_in.py", "exec"), space)
areas = Path(sys.argv[1])
sys.exit(json.loads((areas / "island_cove/area.json").read_text())["made_with"] != f"{space['number']((areas / 'twinmoon_cove/scene.glb').read_bytes()):016x}")
P
cp "$dist/mindtide" "$dist/what.txt" "$work/$name/"; chmod +x "$work/$name/mindtide"
git show "$commit:scripts/desktop/island.sh" > "$work/$name/island.sh" || no "that commit has no scripts/desktop/island.sh"
chmod +x "$work/$name/island.sh"
(cd "$work/$name" && find . -type f ! -path ./files.txt -print0 | sort -z | xargs -0 sha256sum > files.txt)
tar -C "$work" -czf "$to/.$name.part" "$name" && mv "$to/.$name.part" "$to/$name.tar.gz"
sha256sum "$to/$name.tar.gz"; du -m "$to/$name.tar.gz" | cut -f1
