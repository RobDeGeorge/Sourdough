"""What lies in the pine wood, made ready for the game: python3 blender/wood.py
Out of `blender/things/wood/*.glb`, as their maker handed them over, into `assets/things/`.
The game reads one set of colours; these files keep the paint in the second, behind a white one."""
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "lib"))
from slim import slim

for f in sorted((HERE / "things/wood").glob("*.glb")):
    data = f.read_bytes()
    size, = struct.unpack_from("<I", data, 12)
    doc, body = json.loads(data[20:20 + size]), data[20 + size:]
    for mesh in doc["meshes"]:
        for part in mesh["primitives"]:
            has = part["attributes"]
            if "COLOR_1" in has:
                has["COLOR_0"] = has.pop("COLOR_1")
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    to = HERE.parent / "assets/things" / f.name
    to.write_bytes(b"glTF" + struct.pack("<IIII", 2, 20 + len(text) + len(body), len(text), 0x4E4F534A) + text + body)
    slim(str(to))
    print(to.name, to.stat().st_size)
