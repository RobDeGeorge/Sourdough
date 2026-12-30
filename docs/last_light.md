# Last Light, the practice game

A whole game made in Sourdough, to learn what one takes before the jam. It is **not** the jam entry: the entry's own
work may only begin on 1 January 2027, so what is carried over is the engine and what was learnt, not this game.

You keep the lighthouse for five days and nights. By day you find oil and bring it to the tower. By night the great
light has to burn while ships pass; from the second night a wolf hunts whoever is outside. Each dawn you keep one of
three things. Lose three ships and you are sent away; bring them through and a boat fetches you.

## To play

    scripts/island                      # once: makes assets/areas/island_cove, which git leaves out
    BEVY_ASSET_ROOT=$PWD cargo run

Without `BEVY_ASSET_ROOT` a program started straight from `target/` finds no files and stands still at loading.

| Setting | What it does |
|---|---|
| `MINDTIDE_SEED=7` | the same luck every time |
| `MINDTIDE_GAME=1` | the game also in walks and pictures, where it is otherwise off |

## For Windows

    rustup target add x86_64-pc-windows-gnu      # once, and mingw-w64
    scripts/windows_zip                          # target/windows/LastLight-windows.zip

It checks the jam's limits. The first one was 331 MiB in 350 files. That it starts on a real Windows has not been seen.

## How it is put together

| File | What |
|---|---|
| `src/game/rules.rs` | the rules and every number, without the engine, with tests |
| `src/game/mod.rs` | what the rules mean in the world: oil, pages, ships, the wolf, the fire |
| `src/game/shown.rs` | the line of what matters now, the signs, the pages |
| `src/game/story.rs` | all the words |
| `src/game/bot.rs` | plays it through by itself (feature `autotest`) |

## To test

The rules: `cargo test --features autotest game::`. The whole game, without drawing:

    BEVY_ASSET_ROOT=$PWD MINDTIDE_GAME=1 MINDTIDE_BOT=1 MINDTIDE_BLIND=1 MINDTIDE_WEREWOLF=1 target/debug/mindtide

It ends well only if the week was finished with every page found, somebody rescued and the wolf met. `MINDTIDE_BOT=idle`
brings no oil and has to lose. `MINDTIDE_SHOTS=<folder>` with `MINDTIDE_OFFSCREEN=960x540` instead of `MINDTIDE_BLIND`
takes a picture of every stage; without a graphics card add `MINDTIDE_LEVEL=low` and leave it 9 GB to itself.

The bot is set down where it wants to be and lights the lamp from afar, so it does **not** show that every flask can be
walked to, or that it is any fun. The way up the tower is in the walks `cove_tower` (ten seconds) and `cove_great_light`.

`MINDTIDE_HASTE=6` lets the days go by six times faster, for a quick look. The last check is at the true pace.
