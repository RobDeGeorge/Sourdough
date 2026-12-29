# bevy-nature-sound

Live generated nature sounds for **Bevy 0.20**. A sound is a component.

```toml
[dependencies]
bevy = "0.20"
bevy-nature-sound = { git = "https://github.com/RobDeGeorge/SoundEngine" }
```

```rust
use bevy::prelude::*;
use bevy_nature_sound::*;

App::new().add_plugins((DefaultPlugins, NatureSoundPlugin::default()));

commands.spawn((Camera3d::default(), NatureListener));                     // the ears
commands.spawn((NatureSound::fire(), Transform::from_xyz(4.0, 0.0, -2.0))); // with a Transform: from there
commands.spawn(NatureSound::rain());                                        // without one: all around
commands.entity(player).insert(WalkSteps::default());                       // footsteps as it moves
```

The sound packs are part of the program, so there are no files to copy.

| To do this | Use |
|---|---|
| Change a sound while it plays | edit its `NatureSound`, for example the rain's `intensity` |
| Set volume, how far it carries, or walls in between | `SoundSettings` on the same entity |
| Change the ground | `walk_steps.step.surface = Surface::Snow` |
| Wet ground | `walk_steps.step.wet`, from 0 to 1 |
| Jump and land | set `walk_steps.grounded`; a longer fall lands harder |
| Stairs, turning on the spot, stopping short | nothing, `WalkSteps` notices them. Set `moves: false` for plain steps only |
| Match footsteps to an animation | `NatureSound::feet()` and write `Footstep` messages |
| React to a step or a popping log | read `Footstep` and `SoundCue` messages |
| Caves, rooms, forests | `Soundscape::space` |
| Headphones or speakers | `Soundscape::hearing`, worth a line in your settings menu |
| Pause or change the volume of everything | `Soundscape` |
| Ship fewer packs | `NatureSoundPlugin { packs: vec![packs::RAIN], ..default() }` |

It opens the sound device itself, next to Bevy's own audio, so music and other sounds can keep using `bevy_audio`. If the device is unplugged it moves to the next one, and without any device the game runs on silently.

If your game has no other sounds, turn Bevy's own audio off with `DefaultPlugins.build().disable::<bevy::audio::AudioPlugin>()`. On Linux it keeps a processor core busy, and floods the log, if the sound server ever stops.

## Demo
```
cargo run --release -p bevy-nature-sound --example walk
```
Run it in the `rust` folder. The first build takes several minutes, because it builds Bevy. On Linux, Bevy needs a few system packages: `sudo apt install libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev pkg-config`.

## Tests
`cargo test -p bevy-nature-sound` plays a small game without a window and checks the sound that comes out.
