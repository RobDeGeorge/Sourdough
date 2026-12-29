<p align="center">
  <img src="logo/3-wide-logo/sourdough-header.svg" alt="Sourdough: artisanally crafted with the Bevy engine" width="100%">
</p>

<p align="center">
  <b>A homemade kit for making games.</b><br>
  Keep the dough alive, take a piece of it, bake something new.
</p>

<p align="center">
  <a href="#the-physics">The physics</a> ·
  <a href="#built-on-top">Built on top</a> ·
  <a href="#the-words">The words</a> ·
  <a href="#starting-it">Starting it</a> ·
  <a href="#state">State</a>
</p>

Sourdough is the ground a game stands on: water, wind, light, weight and sound that already behave, written in Rust on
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
- **Things float by their weight and size.** The lift is worked out at many points inside a thing, so a log lies level, a barrel
  rolls, and a stream carries both along.

### Air

- **One wind** with gusts and eddies, slower near the ground. Leaves, smoke, rain, hanging lanterns and the sea all feel it.
- **Smoke is one body of air.** Puffs drag and push each other, roll over at the edge of a rising column, and swirl behind
  whatever moves through them.
- **Rain knows what is overhead.** No drop falls through a roof, and what lies under one stays dry.
- **Weather comes and goes by itself:** fog, wind, clouds and rain.

### Light

<p align="center">
  <img src="docs/pictures/path_noon.jpg" alt="A path at noon" width="49%">
  <img src="docs/pictures/path_dusk.jpg" alt="The same path at dusk" width="49%">
</p>

- **One clock** drives sun, moons, stars, lamps and creatures. The moons have true phases, lit by the sun from where it stands.
- **Our own lighting on every surface,** with mist that catches the beams of lamps.
- **From below, the water's surface is a window:** the whole sky drawn into a round hole overhead, and a mirror beyond its edge.

### Weight and movement

- **Loose things** fall, roll, tip, float, and can be pushed, carried and thrown. A throw is an amount of work, so a heavy thing
  flies less far. Solid bodies run on [Avian](https://github.com/avianphysics/avian).
- **Hanging things are pendulums,** and their light swings with them.
- **Feet stay where they are set down** until they are lifted, so they never slide. Knees and hips follow from that.
- **Walking, climbing, sliding, vaulting, running along walls, double jump, swimming and diving.** A slide gains speed downhill.
- **Portals keep your speed:** what goes in fast comes out fast, whichever way the other one faces.
- **Wood burns:** it catches, flares, chars and falls to embers.

### Sound

- **Made while you play, from noise and a few tones.** No recordings. It depends on what is underfoot, what just hit what, how
  near the surf is, and whether you are indoors.

- **[`sound/`](sound/) is the engine behind it,** now being fitted in: rain, wind, fire, water, animals and footsteps on many
  grounds, learned from reference sounds and made afresh each time.

### Room

- **Land comes in tiles as you walk,** fine underfoot and coarser further off.
- **The middle of the numbers travels with you,** so nothing trembles, however far you go.

## Built on top

- A character page, and a body you can see
- A rowing boat, a ship that flies, tools, a laser rifle, a portal gun
- Build mode: place things and shape the ground while the game runs
- Menus with themes, a map, a console

Nearly every part has a switch in `assets/switches.json`, and many keep their numbers in `assets/recipes/`: change one, start
again, nothing is compiled.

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

The island's finished files are made by scripts and are not kept here, so a fresh copy needs that step first.

## State

One program still holds both the kit and the test kitchen. Next: an empty world that uses the kit without the island.

- `main`: the newest version that was good enough to try
- `play`: the last released one

`AGENTS.md` holds the rules for everybody who works on it, `docs/` the rest.

## Whose is what

You are welcome to look around. No licence is given yet, so all rights to the code and our own models stay with their maker. The photographs in `reference/` are for looking at only:
who took them and under which licence is in `reference/SOURCES.md`. The fonts Victor Mono (`assets/fonts/victor_mono`) and Outfit
(`logo/7-font`) and the sound library in `vendor/web-audio-api` carry their own licences. What the sound engine
learned from is in `sound/README.md`. The logo is in `logo/`.
