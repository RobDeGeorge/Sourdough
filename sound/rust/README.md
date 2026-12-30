# nature-sound

The nature sound engine in Rust, for games. Every sound is generated live; nothing is a recording.

So far: **rain, wind, fire, sea, streams, waterfalls, songbirds, owls, crickets, gulls, footsteps and small water (splashes, drips, oars, lapping), knocks, doors and creaks**. For Bevy, use the plugin in [`bevy/`](bevy/README.md); this core works without it.

```rust
let mut bank = Bank::new();
bank.add(packs::FOOTSTEPS)?;                                 // only the packs you need
let (mut control, mut mixer) = engine(Config::default(), bank);

let feet = control.play(Sound::Feet, Place::at([2.0, 0.0, -3.0]))?;
control.step(feet, Step { surface: Surface::Snow, ..Step::default() });   // when the foot lands

for cue in control.update() { /* once a frame: steps and pops, for animation */ }
mixer.render(&mut buffer);                                   // in the audio callback
```

`Control` stays in the game and `Mixer` goes to the audio thread. Distances are metres, and directions follow Bevy (-Z ahead, +Y up).

## Files
- `src/voices.rs`: the sounds. `maker.rs` builds sound from learned models, `space.rs` is the echo, `mixer.rs` places and mixes, `bank.rs` reads packs.
- `packs/*.nspk`: learned measurements, one file per sound. Made from `models.js` by `node tools/pack_rust.js`.
- `tests/golden`: output of the JavaScript engine, made by `node tools/golden_rust.js`. Voices must agree with it to 80 dB, echoes to 120 dB. The details that only this version adds to footsteps are switched off for that.

## Commands
- `cargo test`: all checks. `cargo test --release --test realtime` proves that the audio thread never allocates memory.
- `cargo run --release --example camp -- camp.wav`: a 36-second scene.
- `cargo run --release --example steps`: writes `steps.wav`, a listening test of grounds, wetness and movements.
- `cargo run --release --example water`: writes `water.wav`, a listening test of splashes, drips, rowing and lapping.
- `cargo run --release --example cost`: how much of a processor core each sound takes.

`RUSTFLAGS="-C target-cpu=native"` lets the compiler use newer processor instructions, but the program may then not run on older computers.

## Small water
`control.happen(place, Event::Splash { size: 0.3 })` plays something once, and it ends by itself. There are `Splash` (0.05 is a pebble, 1 a person), `Drip` and `Oar`. `Sound::Laps` is the water under a boat or a jetty and goes on until it is stopped. They use the footsteps pack, and exist only in this version, not in the JavaScript one. The bubbles follow van den Doel, *Physically based models for liquid sounds* (2005).

## Real places
Instead of choosing a `Space`, let the engine find out what is really there. The game answers one question, "a ray from here, that
way: what does it hit?", and a `rays::Tracer` does the rest, a few hundred rays a frame:
```rust
let world = |from, way, far| my_physics_ray(from, way, far).map(|h| Hit { distance: h.far, normal: h.normal, material: Material::ROCK, onward: None });
tracer.listen(&world, ear, &[Source { id: 1, at }], 200, dt);
if let Some(heard) = tracer.heard(1) { control.paths(id, Paths::from(heard)); }
control.room(Some(tracer.room()));
```
From then on this sound is late by its real distance, dull and soft from round a corner, and answered by the walls that are there;
the tail is as long and as loud as the place makes it. `rays::Spark` draws the same thing. Tested against known places in
`tests/rays.rs` and `tests/space.rs`: a wall 17 m off answers after 100 ms, a box rings as long as Eyring's formula says.

## Things
`Event::Knock { on: Matter::Wood, size: 0.5, force: 0.4 }` strikes something: wood, stone or metal, from a cup (0.1) to a ship (1). There are also `Door`, `Creak` (a hinge at 0, a ship's timbers at 1) and `Rope`. They use the things pack. `cargo run --release --example things` writes a listening test.

## Footsteps
A `Step` says what the foot does as well as what it lands on:
- `surface`: gravel, wood, snow, dry leaves, pavement, sand, grass, mud or shallow water.
- `motion`: `Walk`, `Up` and `Down` (stairs, steep slopes), `Turn`, `Scuff`, `Jump`, `Land`.
- `wet`: 0 is dry, 0.3 is after rain, 1 is a puddle. Mud and water are always wet.
- `force`, `weight`, `pace`, `boots`, `cloth` and `gear` shape it further.

## Sea
`Sea { period: 0.0, .. }` only murmurs until the game says `control.wave(id, due, size)`: that wave is loudest in `due` seconds, so it breaks when
the one on the screen does. Tell it three or four seconds ahead. With a `period` it sends waves by itself.

## Animals
`Birds { kind: None, .. }` is a mixed flock for `Place::everywhere()`; with a `kind`, `count: 1` is one bird in its tree: give each tree its own.
`Owl`, `Gull` and `Crickets` work alike. `control.call(id)` makes one call now, for a bird that is seen opening its beak; `CueKind::Call`
says when one begins by itself and for how long. `hush` holds them back in rain or when somebody comes close.

## Good to know
- `Fire { snaps, .. }` below 1 holds the loudest snaps down and leaves the rest of the fire as it is.
- Beyond `max_active` sounds (24), the quietest wait silently. Raise it on fast computers.
- A step starts within a few milliseconds of being asked for, plus the delay of the audio device. `step_in` with 0.1 s of warning keeps the whole scrape before the heel.
- Walls: the game decides how much is in the way and sets `Place::blocked`.

## Hearing where a sound is
With `Hearing::Headphones` (the default) each sound is shaped the way a head and two ears do it, so ahead, behind, above and below differ. Everyone's ears are a little different, so it works better for some people than for others, and turning your head helps. Use `Hearing::Speakers` for loudspeakers.

To judge it yourself, run `cargo run --release --example around` and play `around.wav` on headphones.

The filters were fitted to measurements of a dummy head: Bill Gardner and Keith Martin, "HRTF Measurements of a KEMAR Dummy-Head Microphone", MIT Media Lab, 1994. The measurements themselves are not included.
