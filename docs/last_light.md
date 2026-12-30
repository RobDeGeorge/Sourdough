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
brings no oil and has to lose. The bot is set down where it wants to be and lights the lamp from afar, so it does **not**
show that everything can be walked to, that the tower can be climbed in time, or that it is any fun.

`MINDTIDE_HASTE=6` lets the days go by six times faster, for a quick look. The last check is at the true pace.
