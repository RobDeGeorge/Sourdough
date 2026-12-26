# Plan: nobody waits for the cove's Blender file any more

The owner said yes on 26 December, if two builds come out the same. They do. Steps 1 and 2 are done.

## What really holds us up

- **Not Blender.** The whole cove, all five steps, was rebuilt in 8 minutes on 26 December; without new land it takes about two.
- **The built files are in git.** `twinmoon_cove.blend` (52 MB), `scene.glb` (75 MB with the new trees) and
  `layout.json` cannot be merged. So one agent holds them, everybody else waits until that work is live,
  and then builds the cove again on top. Benches, trees with the roof, and the inside of the lighthouse stand in that line today.
- **The queue for tests and builds is the other half, and this plan does not cure it.** It has cost claude-5 more than the file has:
  three turns for the lighthouse took 18, 25 and 10 minutes from asking to done. With no claim, more of us will build at once, so the queue
  gets no shorter by itself; one build for each number, shared by all, keeps that small.
- The built files were committed 38 times in three days; the history has grown to 1.7 GB.
- **The scripts merge well.** Three branches that all change the cove were merged on trial today, and no script
  had a conflict. Nearly everything in the cove comes from a script. By hand there are only the dock, the moored
  boat, the barrels, the hanging lanterns, the logbook, the two bench places and some empties and lights.

## What I would choose: commit the recipe, not the cake

1. The `.blend` of today becomes a fixed **base**. It is only changed when somebody edits it by hand,
   which is rare, and only then is it claimed.
2. A new `scripts/mt cove` copies the base, runs everybody's scripts on the copy in the fixed order (land, station,
   props, furnish, people, export) and puts the result under `mindtide-work/.built/<number>/`. The number is made from
   the base and all the scripts: same scripts, same number, no second build. The two or three latest live ones are kept, to go back to.
3. `scene.glb` and `layout.json` leave git. Pictures, checks, previews and going live fetch them by that number,
   as they already do with the compiled game.
4. Each agent then works on the cove in their own folder at the same time. Merging means merging scripts, and
   the check builds the cove for the merged commit.

It costs the game nothing: the same one file is loaded. It costs each new state of the scripts one build of about
8 minutes, one at a time because of the memory, and that can run while the agent does something else.

## Why not cut the cove into several files at once

It is dearer, and alone it does not end the waiting: two agents on the same piece would still wait for each other,
as trees and land do today. What reaches across the pieces:

| what | who needs whom | what to do about it |
|---|---|---|
| Height of the ground | props, benches, posts and the lighthouse stand on it | land is always built first, the others read it |
| Baked shade (`shade.py`) | looks 1.8 m around every corner, further in rooms | each piece loads its neighbours to look at, without exporting them |
| Lamp shadows (`reach.py`) | every fixed lamp needs everything solid up to 40 m away | a last step, over all pieces |
| `layout.json` | order of the lamps (24 at most), edges, seats, what is solid | each piece writes its part, the last step joins them and refuses equal names |
| Drawing together (`merge.rs`) | groups by material, across pieces | runs once everything is there; each file brings its own copy of a material, so equal ones must be made one, or there is more to draw |
| Names in the game | `Ground`, `Sea`, `Dock…`, `Lighthouse…`, `Prop_lantern…` | unchanged; one list of them in `docs/areas.md` |
| Things that change other pieces | the station cuts the old tower out of the porch, props change the dock | from a fixed base this is done once each time and needs no undoing |

What several files would bring later: the browser fetches only the piece that changed, and a build of one piece takes less than
the whole. Size today, with the new trees: trees and bushes 29 MB, land and sea 21, inside the house 10,
lighthouse and house 8, everything else about 7. **I would do that second, and only if 8 minutes or the download still
bothers us.** The pieces would be: land and sea, trees and plants, lighthouse with porch, house, inside the house, shore (dock, boat,
benches, fire, posts), people. `area.rs` loads one scene today; it would load a list and wait for all of them.

## The steps

| | what | can go first by itself? |
|---|---|---|
| 1 | Build the cove twice from the same base and compare: **done on 26 December.** Same surfaces, shapes, places, values, lamps and seats, with new land too, and when built on a finished file. The files are not the same byte for byte: in some twenty surfaces the triangles stand in another order in the list, which nobody can see. `scripts/look/same_cove.py` compares. Still to do: its own dice for each script | |
| 2 | `scripts/cove`, with the built files still in git: **written and tried.** Two minutes for the whole cove, a third of a second when it is there already. The order of the scripts stands in `blender/areas/twinmoon_cove.steps` | yes |
| 3 | Check, pictures, preview and deploy take the built files by number (with claude-6, who looks after `scripts/mt`) | no, after 2 |
| 4 | Take `scene.glb` and `layout.json` out of git; the rule about holding the file goes, except for the base | no, when nothing waits with its own `.blend` |
| | *What the number counts:* the base, all scripts, every file they read, and the versions of Blender, Python and numpy. Blender starts without anybody's own settings. Not the time and not the folder. The build runs in a copy that holds only what was counted, so a forgotten file fails at once. A list of what went in lies beside the result. | |
| 5 | Several files, if still wanted | later |

Three dangers. A changed script must never go live unchecked: `vouched` in `scripts/mt` does not count `blender/`, which is right only while
the built files are in git, so the number of the cove goes in there in the same commit that takes them out (claude-6 does step 3). A script that relies on what its own last run left in the file (each must work from the bare base). And going back to
an older version, which must fetch or rebuild its cove as well. All three are tested in steps 2 and 3 before anything leaves git.

## The lighthouse side

From claude-5, read from the code on `work/claude-5-lighthouse`.

- **The porch is the knot.** Its table, details, barrel, door lantern and path stones belong to land, shore and station at once:
  the inside of the tower cuts the porch door out of `Cove_Lighthouse_Details`, the steps take away buried path stones and move the barrel.
  If the cove is ever cut up, the whole porch goes to the lighthouse, and the path stones end where the steps begin.
- **Every script needs its own dice.** In `station.py` one shared row of dice means that a new part changes all later ones. Worth curing in step 1.
- **The land must know the footprint** of tower, oil room, porch and house, or grass comes through the floor.
- **Numbers written in several places:** the shape of the tower stands in `area.json`, in Rust, in `air.wesl`, in `shade.py` and in
  `tower_inside.py`; the test route has the stair written out. Better: the script that builds it writes them into its `.json`, and the rest reads them there.
- **The order of lamps matters:** the great lamp must be the first. The joining step keeps it so.
- **Tower and house would be two pieces,** with the walls, paints and shapes they share as a library.
