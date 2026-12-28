cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night
b() { flock /home/kora/mindtide-board/.building "$(dirname "$0")/../mt" spare blender --background "blender/areas/$1.blend" --python-exit-code 1 --python "blender/$2.py" 2>&1 | grep -E 'PROBLEM|Error|rror:|copper|created|FURNITURE|^exported'; }
for a in ${@:-twinmoon_cove}; do
  # The cove's lighthouse and house go up on the new land; the furniture comes
  # last, since props.py clears away everything called Prop_ or Seat_.
  b $a make_land
  [ $a != twinmoon_cove ] || { b $a station; b $a bottle; }
  b $a props
  # And Mara, or the old one in the .blend goes live again. The same steps as blender/areas/<area>.steps.
  [ $a != twinmoon_cove ] || { b $a furnish; b $a people; }
  b $a export_area
done
