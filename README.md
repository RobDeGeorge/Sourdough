<p align="center">
  <img src="logo/3-wide-logo/sourdough-header.svg" alt="Sourdough: artisanally crafted with the Bevy engine" width="100%">
</p>

<p align="center">
  <b>A homemade kit for making games.</b><br>
  Keep the dough alive, take a piece of it, bake something new.
</p>

<p align="center">
  <a href="#the-physics">The physics</a> ·
  <a href="#moving">Moving</a> ·
  <a href="#people">People</a> ·
  <a href="#sound">Sound</a> ·
  <a href="#tools-for-building">Tools</a> ·
  <a href="#the-words">The words</a> ·
  <a href="#starting-it">Starting it</a> ·
  <a href="#state">State</a>
</p>

Sourdough is the ground a game stands on: water, wind, light, weight, sound, movement and people that already behave, written in Rust on
[Bevy](https://bevyengine.org) 0.20 for Linux.

**One idea holds it together: every rule exists once, and everything asks it.** There is one sea, one wind and one clock. The
boat rides the same wave that is drawn. The smoke leans with the same gust as the grass. When the moons turn, the tide
follows, and so does the wet edge on the sand.

## The physics

### Water

<img src="docs/pictures/dock_night.jpg" alt="Lantern light on moving water, at night by the dock" width="100%">

- **Waves know the seabed.** The shallower the water, the slower a wave runs, so waves bend round a headland, turn to face the
  beach, stand up, break and run up the sand.
- **Moons make the tide.** Each pulls the sea up on its own side of the world and on the far side. The sandbox has two, to see
  what happens: together they make big tides, a quarter of the sky apart small ones.
- **Water answers.** Around the player the surface is a live wave simulation: push it and rings spread, bounce off posts and
  rocks, cross each other and die away.
- **Under water** the world goes dull and quiet, and you hear your own strokes and bubbles.
- **Things float by their weight and size.** The lift is worked out at many points inside a thing, so a log lies level, a barrel
  rolls, and a stream carries both along.

### Air

- **One wind** with gusts and eddies, slower near the ground. Leaves, smoke, rain, hanging lanterns and the sea all feel it.
- **Smoke is one body of air.** Puffs drag and push each other, roll over at the edge of a rising column, and swirl behind
  whatever moves through them.
- **Rain knows what is overhead.** No drop falls through a roof, and what lies under one stays dry.
- **Weather comes and goes by itself:** fog, wind, clouds, rain, and thunderstorms with lightning.

### Light

<p align="center">
  <img src="docs/pictures/path_noon.jpg" alt="A path at noon" width="49%">
  <img src="docs/pictures/path_dusk.jpg" alt="The same path at dusk" width="49%">
</p>

- **One clock** drives sun, moons, stars, lamps and creatures. The moons have true phases, lit by the sun from where it stands.
- **Our own lighting on every surface,** with mist that catches the beams of lamps.
- **No two evenings alike.** Dusk and dawn run from gold to violet through the clouds, and a clear night has a Milky Way.
- **From below, the water's surface is a window:** the whole sky drawn into a round hole overhead, and a mirror beyond its edge.

<img src="docs/pictures/sky_dusk.jpg" alt="Violet and orange clouds at dusk, seen from a cockpit over the sea" width="100%">

### Weight

- **Loose things** fall, roll, tip, float, and can be pushed, carried and thrown. A throw is an amount of work, so a heavy thing
  flies less far. Solid bodies run on [Avian](https://github.com/avianphysics/avian).
- **Things break into their own parts:** a barrel into boards and hoops, a bottle into shards. Trees that are not too thick
  come down when something heavy flies into them.
- **Hanging things are pendulums,** and their light swings with them.
- **Portals keep your speed:** what goes in fast comes out fast, whichever way the other one faces.
- **Wood burns:** it catches, flares, chars and falls to embers.

### Sound

- **Made while you play, from noise and pure tones.** The game plays no recordings. Rain, wind, fire, sea, streams, birds, crickets
  and footsteps come from our own engine in [`sound/`](sound/), which learned from reference sounds and makes them afresh each time.
- **It is heard in the real place.** Echoes come off the walls that are there, corners dull what is behind them, and far things
  arrive late.
- **Things sound like what they are.** Barrels, bottles and cans ring by their material and size, and every shard is heard where it lands.
- **You can look at it.** Press J to see the world by its sounds.

### Room

- **Land comes in tiles as you walk,** fine underfoot and coarser further off.
- **The middle of the numbers travels with you,** so nothing trembles, however far you go.

## Moving

<p align="center">
  <img src="docs/pictures/wall_run.jpg" alt="Running along a rock wall" width="49%">
  <img src="docs/pictures/zip_line.jpg" alt="Hanging from a zip line by both hands" width="49%">
</p>

The aim is flow: whatever gives you speed, the next move lets you keep.

- **Slide, vault, run along walls, jump off them, and jump once more in the air.** A slide gains speed downhill, and speed from a
  slide, a wall or a slope fades slowly instead of being gone when you land.
- **Edges, ladders, ropes and zip lines.** Catch an edge on the way down, pull up or move along it, ride a cable and leap off it
  with all its speed.
- **Jumps forgive a little:** Space still counts a moment after the edge, and a moment before the ground.
- **The body does what the move is.** Feet go on the wall, hands on the ledge. Feet stay where they are set down, so they do not
  slide. Walking and jogging follow the measured strides of real people.
- **Swimming, diving, crawling and climbing** are in as well, and a timed course in the sandbox puts the moves in one lap.

The numbers are in `assets/recipes/moves.json`.

## People

<img src="docs/pictures/people.jpg" alt="Four made-up people from the character page, with curls, short hair, a beard and white hair" width="100%">

- **A character page from head to foot:** sliders for face and body, skin, hair, dyes and clothes, several people kept, and undo.
- **Hair strand by strand:** a short cut, curls, a ponytail and two beards on the character page, and fine strips of it in the world.
- **Skin that light runs into,** with pores, lines and freckles.
- **Clothes in layers** that bend together, made so that nothing underneath comes through.
- **Your own body is there** when you look down, in mirrors and in your shadow. Hands reach for door handles and for what you pick up.
- **Others breathe, blink and look away now and then,** timed as it was measured on people.

Everybody here is invented. Faces, hair and cloth are what we are working on most.

## Also in the box

- A ship that flies, dives and takes damage, a sledge that skims over land and sea, and a rowing boat
- A portal gun, a laser rifle, a sword, a spell book, a cannon to climb into, and robots to practise on
- Health, things that heal, and a bag for what you carry
- Menus with themes, a map, a console, and four graphics levels

## Tools for building

- **Build mode** (M): place things and shape the ground while the game runs.
- **The dev page** (F1): hide whole layers, change time and weather, jump to places, flip switches.
- **Switches:** nearly every part has one in `assets/switches.json`, and many keep their numbers in `assets/recipes/`. Change one,
  start again, nothing is compiled.
- **Telemetry:** the game writes down what every picture cost and why one came late.
- **Tests:** more than 1,300 unit tests, and walks that play the game by themselves and check how it went.
- **A speed limit:** 60 pictures a second in full HD on a GTX 1080 Ti is the goal at every spot we measure. What is new has to
  show what it costs.

## The words

| in the kitchen | here |
|---|---|
| **Dough** | the kit: everything a game can be made of |
| **Baked** | a game made with it |
| **Test kitchen** | Mindtide, a sandbox island to try every new part in. It has no story and is not a game |
| **Pantry** | models, sounds and textures (`assets/`, `blender/`) |
| **Kitchen** | the dashboard for whoever builds, empty for every new game (`kitchen/`) |
| **Recipe** | settings in files: change one, start again, nothing is compiled (`assets/recipes/`) |
| **Proofing** | a TEST version, resting before it is done |

## Starting a game of your own

    git clone https://github.com/RobDeGeorge/Sourdough.git my-game
    cd my-game
    kitchen/new --name "My game"
    python3 kitchen/server.py

That gives the new game its own kitchen: a dashboard with an empty board, notes and questions, and one page of rules for a crew
of agents. It lives beside the project and outside git, and opens on this computer alone. More in [`kitchen/`](kitchen/).
The kit and its sandbox are still one program, so for now a new game begins with the island in it.

## Starting it

    scripts/mt        what the build tool can do
    scripts/island    makes the island (needs Blender)

The island's finished files are made by scripts and are not kept here, so a fresh copy needs that step first. Linux only.

| key | |
|---|---|
| W A S D, mouse | move and look |
| Shift, Space, Ctrl | run, jump, crouch (at a run: slide) |
| E, G | use, pick up or put down |
| Tab | your bag |
| V | see yourself from outside |
| Esc | menu, with all the other keys |

## State

Early, and changing every day. One program still holds both the kit and the test kitchen. Being worked on now: hair, faces and
clothes, smoother movement, and speed. Later: an empty world that uses the kit without the island.

- `main`: the newest version that was good enough to try
- `play`: the last released one

`AGENTS.md` holds the rules for everybody who works on it, `docs/` the rest.

## Whose is what

You are welcome to look around. No licence is given yet, so all rights to the code and our own models stay with their maker. The photographs in `reference/` are for looking at only:
who took them and under which licence is in `reference/SOURCES.md`. The fonts Victor Mono (`assets/fonts/victor_mono`) and Outfit
(`logo/7-font`) and the sound library in `vendor/web-audio-api` carry their own licences. What the sound engine
learned from is in `sound/README.md`, and whose measurements and shapes helped with the people is in `assets/credits.txt`. The logo is in `logo/`.
