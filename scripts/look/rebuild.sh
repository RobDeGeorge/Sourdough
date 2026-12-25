cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night
for a in ${@:-twinmoon_cove}; do scripts/mt land $a 2>&1 | grep -E 'PROBLEM|Error|rror:'; blender --background blender/areas/$a.blend --python blender/props.py 2>&1 | grep -E 'PROBLEM|Error|line|copper'; scripts/mt export $a; done
