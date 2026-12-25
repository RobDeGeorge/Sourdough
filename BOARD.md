# Mindtide board

Kept by Claude, for the owner and for the next session. See it at
http://192.168.0.165:8800/board

## Where I left off

- Everything finished is live. Nothing is half done in the working copy.
- Last put live on 2026-12-25: mallow, chickweed, straw and morning frost, built from the owner's backyard photographs.

## Doing now

- Nothing. Pick from Next, or ask the owner.

## Next

- Chickweed as thick as in the owner's photograph; ours still shows ground between the sprigs.
- The rest of the backyard photographs: long toothed leaves, yellowing mallow leaves, snapped stubs of straw.
- Listen to the sounds with the owner and fix the ones that sound wrong.
- The lantern you carry lights through things when you are far from it or near the fire (`docs/blemishes.md`).
- The world on a computer other than kora: is it fast enough?

## Ideas

- Hanging out in the world together. The owner said it would be fun, once the place is fixed up.
- Load areas as you walk, with distant detail. Only matters once there is more than one biome.
- Weather to go with the hours: rain, sea fog, a windy night. (Claude's idea.)

## Needs the owner

- Which sounds are wrong? They have only been measured, never listened to.
- Does it run well on your other computers?
- More photographs are welcome: rocks, sand, wood, water, skies, anything.

## Decided

- One biome for now: the shore, the beach and the lighthouse. Everything in it is a sandbox.
- Browser only. A desktop version is a long way off, if ever.
- We make our own land and things from real photographs, the owner's first. No stock assets.
- Good light matters. So do sounds that are never twice the same.
- A version goes live only after the full check passes and the pictures look better than before.

## Done

- 2026-12-25: this board.
- 2026-12-25: mallow, chickweed, straw, frost at dawn.
- 2026-12-25: day and night, with time settings; every sound varies.
- 2026-12-25: lamp light stops at walls; first visit 22 MB instead of 65; slow computers get less detail; the page retries lost downloads.
- 2026-12-25: the cove rebuilt with our own land tool; sea, smoke, fire, boat, lanterns, seats, gulls, Mara.
- 2026-12-25: engine rebuilt, areas split up, tests and `scripts/mt`.

## How to pick this up

1. Read `CLAUDE.md` here. Work in `~/mindtide-dev`, never in `~/mindtide`.
2. `git status` and `git log -5` say whether anything was left unfinished.
3. `scripts/mt check` takes about ten minutes: run it in the background, logging to a file, and edit nothing meanwhile.
4. Look with `SET=herbs scripts/look/shoot.sh twinmoon_cove a b c` (pictures from `tests/views/`), and measure speed with `RUNS="A=1 SLOW=4" scripts/look/fps.sh` after `scripts/mt web`.
5. After `scripts/mt land`, use `scripts/look/rebuild.sh` so wood grain and baked shade are redone.
