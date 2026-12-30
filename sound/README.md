# The sound engine

Sourdough's sound engine, grown from the SoundEngine repository; its history is part of this one. It used to have a web
page with 3D places to listen in; that is gone, and still in the history.

`engine.js` generates sound from `models.js`. No recording is stored or played.

- `models.js`: for each reference sound, the level of 40 noise bands every 0.7 to 2.9 ms, the exact loudness, pitch and phase of every pure tone (birds, owl, frogs, gulls, crickets), the ringing tones of knocks and footsteps, and fine ticks every 0.4 ms. Measurements, not audio.
- `engine.js`: shapes fresh random noise and sine waves with those models, choosing, layering and varying them so nothing loops. No dependencies, browser or Node.
- `render.js`: write a WAV from the command line, e.g. `node render.js footsteps 10 out.wav surface=2 pace=90` or `node render.js prop:glass 3 glass.wav force=1`.
- `tools/`: the Python analyser that made `models.js`. It needs the reference clips, which are not included; `build.py` lists them.

References are individually CC0 or public domain: Freesound clips (via the ESC-50 collection, whose compilation is labelled CC BY-NC), five ambience files, Kenney's RPG Audio and Impact Sounds, footsteps from the CC0 `game-sound-effects` collection, and US National Park Service wildlife recordings (public domain: https://www.nps.gov/subjects/sound/gallery.htm, https://www.nps.gov/yell/learn/photosmultimedia/soundlibrary.htm, https://www.nps.gov/romo/learn/photosmultimedia/soundlibrary.htm). CC0 footsteps on OpenGameArt by Fantozzi, Corsica_S and TinyWorlds and Peludo (opengameart.org/content/water-splash-and-sand-footsteps). Water and mud, all CC0 on Freesound: "Splashing Footsteps Shallow Water" (861369) and "Splashing Stomps Impacts Shallow Water" (861370) by ChristopherJngs, "Footsteps Water 01" (265582) by aglinder, "rubber boots steps on mud.wav" (660693) by bruno.auzet and "Squelch.flac" (wellies in a muddy puddle, 167927) by billox30. `tools/cut_steps.py` cuts them into steps and `tools/bubbles.py` follows every single bubble in them, because water made of noise alone sounds like static. Each step is stored whole and split at the lull between heel and toe, so the engine can join two different feet. `tools/voice.py` follows the animal voices. The wind chimes have no reference and are hand-made synthesis.

Rainforest references: dawn chorus at Kīpuka Kī by Dr. Jacob Job, NPS and Colorado State University ("feel free to download and share", https://www.nps.gov/havo/learn/nature/dawn-chorus.htm); CC0 cicadas by syncopika (opengameart.org/content/cicada-sounds); the CC0 AustralWaves pack by yorgen on OpenGameArt (rainforest nights, river in flood, forest and sand footsteps). The bird model names in `build.py` (`apa`, `iiwi`…) are nicknames, not checked identifications. The coquí frogs and drips have no reference.

Farm references: CC0 clips from Freesound via ESC-50 (each clip's own licence was checked). `X(...)` lines in `build.py` follow the pitch of the throat and every harmonic of it (`throat` and `harmonics` in `tools/voice.py`), then keep the breath and rasp left over as noise bands. The church bell's tones and decay times were measured from the same collection.

## Rust version
`bench/` is for what nature does not make, engines, weapons, portals: a page with knobs, and an MCP server. See `bench/README.md`.

`rust/` is the one for games, and where the work goes on: rain, wind, fire, sea, streams,
waterfalls, songbirds, owls, crickets, gulls and footsteps so far. Everything else (thunder, birds, frogs, farm animals, tools) exists only in `engine.js` until it is carried over. See `rust/README.md`, and `rust/bevy/README.md` for the Bevy plugin.
