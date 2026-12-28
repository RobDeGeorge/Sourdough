# Nature sound engine

`engine.js` generates sound from `models.js`. No recording is stored or played.

- `models.js`: for each reference sound, the level of 40 noise bands every 0.7 to 2.9 ms, the exact loudness, pitch and phase of every pure tone (birds, owl, frogs, gulls, crickets), the ringing tones of knocks and footsteps, and fine ticks every 0.4 ms. Measurements, not audio.
- `engine.js`: shapes fresh random noise and sine waves with those models, choosing, layering and varying them so nothing loops. No dependencies, browser or Node.
- `world.js`: the 3D cove, drawn with three.js (`three.min.js`, 0.187.0, MIT). It follows the engine's timed cues, so what you see lands with what you hear. It starts at full quality (bloom, dense grass) or a lighter one on phones, and steps down by itself if the machine can't keep up.
- `jungle.js`: the rainforest, a second place built on `world.js`. A place is a class that extends `World` with its own `enter`, `build`, `look`, `place`, `cue` and `frame`. To add another: write such a file, list its sounds in `PLACES` in `engine.js`, add lines to `BUILD`, `HOST` and `ART` (and `NEED` if it loads on demand) in `index.html`, icons and `HOME` spots for new sounds, and give its scenes entries in `PRE`, `PAL` and `LOOK`. Places are built the first time you visit them and share one renderer.
- `farm.js` and `farm_models.js`: the farm. Both are fetched the first time you go there (`NEED` in `index.html`). `BODY` lists where each animal's neck, jaw, hips and tail are, so one shader can make them all graze, walk and call.
- `assets.js`: bark, leaf, ground and rock surfaces from EZ-Tree (MIT). `three.min.js` also holds EZ-Tree's generator, which grows the trees.
- `worker.js`: runs the engine on its own thread and saves WAVs.
- `index.html`: the page.
- `render.js`: write a WAV from the command line, e.g. `node render.js footsteps 10 out.wav surface=2 pace=90` or `node render.js prop:glass 3 glass.wav force=1`.
- `tools/`: the Python analyser that made `models.js`. It needs the reference clips, which are not included; `build.py` lists them.

References are individually CC0 or public domain: Freesound clips (via the ESC-50 collection, whose compilation is labelled CC BY-NC), five ambience files, Kenney's RPG Audio and Impact Sounds, footsteps from the CC0 `game-sound-effects` collection, and US National Park Service wildlife recordings (public domain: https://www.nps.gov/subjects/sound/gallery.htm, https://www.nps.gov/yell/learn/photosmultimedia/soundlibrary.htm, https://www.nps.gov/romo/learn/photosmultimedia/soundlibrary.htm). CC0 footsteps on OpenGameArt by Fantozzi, Corsica_S and TinyWorlds and Peludo (opengameart.org/content/water-splash-and-sand-footsteps). Water and mud, all CC0 on Freesound: "Splashing Footsteps Shallow Water" (861369) and "Splashing Stomps Impacts Shallow Water" (861370) by ChristopherJngs, "Footsteps Water 01" (265582) by aglinder, "Closer record of footsteps on waterly ground" (413935) by felix.blume and "Squelch.flac" (wellies in a muddy puddle, 167927) by billox30. `tools/cut_steps.py` cuts them into steps and `tools/bubbles.py` follows every single bubble in them, because water made of noise alone sounds like static. Each step is stored whole and split at the lull between heel and toe, so the engine can join two different feet. `tools/voice.py` follows the animal voices. The wind chimes have no reference and are hand-made synthesis.

Rainforest references: dawn chorus at Kīpuka Kī by Dr. Jacob Job, NPS and Colorado State University ("feel free to download and share", https://www.nps.gov/havo/learn/nature/dawn-chorus.htm); CC0 cicadas by syncopika (opengameart.org/content/cicada-sounds); the CC0 AustralWaves pack by yorgen on OpenGameArt (rainforest nights, river in flood, forest and sand footsteps). The bird model names in `build.py` (`apa`, `iiwi`…) are nicknames, not checked identifications. The coquí frogs and drips have no reference.

Farm references: CC0 clips from Freesound via ESC-50 (each clip's own licence was checked). `X(...)` lines in `build.py` follow the pitch of the throat and every harmonic of it (`throat` and `harmonics` in `tools/voice.py`), then keep the breath and rasp left over as noise bands. The church bell's tones and decay times were measured from the same collection.

## 3D models

- `creatures.js`: birds, owl, frog (recoloured for the rainforest), cricket, seabird, backpack, campfire, log (Mint free 3D models, CC0, made with AI: https://github.com/mintdotgg/free-3d-models) and the hiker with captured walk and run (Microsoft Rocketbox, MIT, notice in the file: https://github.com/microsoft/Microsoft-Rocketbox).
- `farm_models.js`: farm animals, buildings, tractor and tools (Mint, CC0). Packed by `tools/pack_farm.js`.
- `props.js`: foley props from Mint. Loaded after the scene is up.
- `tools/pack_models.js`, `tools/pack_hiker.js`, `tools/glb.js`: how they were trimmed, simplified and packed.

## Look

The controls are a tiling desktop. Each scene has its own palette (`PAL` in `index.html`). Keys 1 to 9, 0, - and = switch scenes, and the arrow keys or j/k move through the sound list.

## Rust version
`rust/` holds the start of a Rust port for games (rain, wind, fire and footsteps so far). See `rust/README.md`, and `rust/bevy/README.md` for the Bevy plugin.
