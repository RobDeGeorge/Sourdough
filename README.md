<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/3-wide-logo/sourdough-wide-transparent-for-dark-backgrounds.svg">
    <img src="logo/3-wide-logo/sourdough-wide-transparent-for-light-backgrounds.svg" alt="Sourdough: artisanally crafted with the Bevy engine" width="760">
  </picture>
</p>

# Sourdough

A kit for making games. Keep the dough alive, take a piece of it, bake something new.

Sourdough is written in Rust on [Bevy](https://bevyengine.org) 0.20 and runs on Linux. Mindtide is its island,
where the kit began; that name is still in many places in the code.

| in the kitchen | here |
|---|---|
| **Dough** | the kit: everything a game can be made of |
| **Baked** | a game made with it |
| **Test kitchen** | Mindtide, the island where every new part is tried out first |
| **Pantry** | models, sounds and textures (`assets/`, `blender/`) |
| **Recipe** | settings in files: change one, start again, nothing is compiled (`assets/recipes/`) |
| **Proofing** | a TEST version, resting before it is done |

## What is in the dough

- Day and night, weather, two moons and the tides they pull
- Sea with waves that break; swimming, diving, a rowing boat, a ship that flies
- Walking, climbing, sliding, double jump
- Your own character, made on a page of its own, with a body you can see
- Things to hold and use: tools, a laser rifle, a portal gun
- Build mode: place things and shape the ground while the game runs
- Sound made by the program itself, menus with themes, a console

Nearly every part has a switch in `assets/switches.json`.

## Starting it

    scripts/mt            what the build tool can do
    scripts/island        makes the island from the cove and `assets/areas/island` (Blender is needed)

The island's finished files are made by scripts and are not kept here, so a fresh copy needs that step first.

## State

One program still holds both the kit and the test kitchen. Next: an empty world that uses the kit without the island.

- `main`: the newest version that was good enough to try
- `play`: the last released one

`AGENTS.md` holds the rules for everybody who works on it, `docs/` the rest.

## Whose is what

The code and our own models are private; no licence is given yet. The photographs in `reference/` are for looking at only:
who took them and under which licence is in `reference/SOURCES.md`. The fonts Victor Mono (`assets/fonts/victor_mono`) and Outfit
(`logo/7-font`) and the sound library in `vendor/web-audio-api` carry their own licences. The logo is in `logo/`.
