# Plan: the ground brush (claude-8, 28 Dec 2026). No code before the owner's yes

**What it is.** In Build Mode, G changes from things to ground. A ring on the ground shows where the brush works. Hold the left
button: raise. Shift: lower. Two more brushes on the wheel: smooth, and flatten to the height where you began. Alt and wheel: how
wide, 2 to 16 m. Z, F5 and the panel as now. From kora: `scripts/build ground raise --here --wide 8 --by 1`, the same strokes.

**How it is kept.** The baked land is never touched. What is kept is the *strokes*, in order: which brush, along which points, how
wide, how much. They go into kora's list beside the things: the same numbers, undo, save and pack, readable in the file. One press
of the button is one stroke and one undo. The game lays the strokes over the baked heights; if the island is baked anew they
still apply.

**Why it can be done cheaply.** Everything that asks how high the ground is (what is drawn, what is solid, grass, trees, reeds)
reads it from the loaded tile, 128 m wide with a point every half metre. We change the heights and slopes *in that tile, in memory*,
and mark the 32 m patches under the brush as old. What has asked already must ask again; that is the work.

| question | answer |
|---|---|
| within a second | Drawn ground of the one to four patches under the brush: anew several times a second while you hold. Solid ground: a few times a second. Grass of those patches: when you let go, on its own threads, ahead of all other grass; until the new is there the old stays, and may hang or be buried for a moment. How long grass takes I do not know yet: the first try measures it |
| trees, bushes, rocks of the island | They are not placed but follow rules, each by its own number, so they move up and down with the ground and no other changes. Where it gets too steep for a kind, that one goes, and comes back with undo. Trees go by lots of 32 m and more: when you let go, not while you hold |
| things placed with M | Those on the ground go along; those with a height of their own stay |
| paths | They bend with the ground and stay paths: the paint is part of the tile. New paint is a brush for later |
| water | The sea finds its level by itself, so digging below 0 lets it in, also inland. First version: no lower than 0.3 m above the sea, except on the shore. Not within 6 m of the stream, the ponds and the tide pools: their beds are baked |
| buildings, camp, yard, course, fixed things | They do not move, so the ground there is locked, with 3 m round them, fading out so that no step shows |
| seams | A point on the rim of two tiles gets the same strokes in both, so they meet. The coarse land far off is worked out from the same strokes at its own points; the skirts that hide its cracks today are kept |
| shade | Sunlight, moonlight and cast shadows are live and right at once. The soft baked shade in hollows stays as it was: a new pit is a little too light, a levelled one a little too dark. Mended later by working it out for the changed patches |
| never under the ground | Drawn and solid ground change in the same frame; whoever stands there is lifted with it, and loose things too. A test drops a player on every kind of stroke. At most 1.5 m a second, and no steeper than 43 degrees: past 44 no herbs grow and turf looks painted on, past 48 nobody walks. Higher hills take a wider brush |
| limits | Between -16 and 60 m; steps of 4 mm; nothing finer than about a metre. No overhangs, no caves |

**Where it does not work.** The largest gap first: **the cove itself**, a square 120 m wide round the lighthouse, dock and house. Its ground
is one shaped model of its own, not a tile. Everything placed with M works there, the ground brush does not. Then: the cave
mouth and the ground over the cave, the lab, the waterfall. The ring turns red there, and the panel says why. The cove would be a
job of its own, after this one: I would not promise it.

**The first try, one to two hours.** Raise and lower with the mouse on the green, on kora, nothing kept. It answers what can sink the
plan: does the drawn and solid ground keep up while you hold (goal: no picture over 33 ms); how long grass and trees take; does a
player on top stay on top; does a seam open between two tiles or to the coarse land. You get a short film, and a clear yes or no.

**If it holds,** then in this order: strokes on kora with undo and save; smooth and flatten; locked places; trees and placed things;
`scripts/build ground`; tests and speed; TEST. Build Mode took about an hour and a half from first line to TEST; this is harder,
since it changes code that all else stands on, so I count on about three hours.

**What the owner decides:** yes or no to the first try; and whether it is worth it without the cove.

## What the first try showed (28 Dec 2026, commit 87f11a98f, players' build on kora)

It holds. Two rounds of six strokes, two seconds each, other agents' work running beside:

| | without | while holding |
|---|---|---|
| on the green, at the rim of two tiles, a player on top | 7 to 21 ms on average, worst 11 to 47 | 8 to 18 ms on average, worst 12 to 29 |
| in the thick wood | 33 to 36 ms, worst 34 to 44 | 32 to 36 ms, worst 33 to 42 |

- The brush's own work: 0.3 to 0.8 ms a picture, 2.3 at worst. Drawn and solid ground change in the same picture.
- Trees stand anew after 0.01 to 0.05 s. Grass after 0.5 to 0.7 s; up to 1.4 s in the wood or while kora is busy. Until then the old plants are buried in a hill, or hang over a hollow.
- Two tiles agree to the last bit on their rim, in height and slope (a test).
- A player on top goes up with it. One who flew came under the ground at first; mended, with a test.
- No steeper than 43 degrees, not 60 as planned: see above.
- Not done: the robots do not go along (one stands sunk, one floats); land further off than about 400 m, seen from there, stays as it was;
  nothing is kept or undone; the panel does not speak of the ground; a stroke that is refused only shows in the ring.
