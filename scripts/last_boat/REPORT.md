# Last Boat: what worked and what didn't

Written 30 December 2026 by the agent that made it, in a cloud session without a graphics card or a sound card.
How to play and how the place is made: `README.md` beside this file.

## What worked

- **The engine carried most of the game.** Picking up, throwing, physics, sea, sky, lamps and shadows were there. The game
  itself is two new files: `src/world/last_boat.rs` (the rules) and `src/ui/desktop/slip.rs` (the slip on the right).
- **NVIDIA's models fitted.** All 51 came in at true size. Thinning took them from 1.5 GB to about 45 MB.
- **Rules apart from the world.** They could be unit tested without starting the game.
- **The automatic walker was the best test.** It found faults that neither the pictures nor the unit tests showed.

## What didn't work at first

| what went wrong | why | what was done |
|---|---|---|
| horrd.com could not be reached | the cloud environment's network blocked it | you allowed it; it is still on that environment's list |
| things fell through floor and shelves | I had made them solid as thin shells | solid blocks instead |
| things missed the pallet | I took the pallets for larger than they are (0.8 x 1.2 m), which left gaps of 40 cm | six, edge to edge |
| the walker dropped things badly | it pushed them down, then let go while still moving | a new `put_down` step for routes, which waits first |
| a dark ring across floor and ceiling | the engine took a house to end 10 m from its middle | now 20 m, in `air.wesl` |
| labels, fence and ceiling glittered | the models' pictures have no smaller copies for afar | made while the area loads |
| candle flames under the ceiling lights | every lamp in the engine gets a flame | lamps can be marked `electric` |
| one of your tests failed | I had put the game in the travel menu, and the test expects one place there | taken out again |

## What was checked

- A whole night by the walker: 20 of 20 things delivered, the wrong one refused, 5 of 5 orders, 470 points, 48 legs
  without a failure. That was before the last change, which only took the flames off the lamps. After it, a short walk
  passed: one thing delivered, a new shift, the same thing again.
- Orders that run out of time: seen in earlier walks, and in the unit tests.
- Unit tests: 631 passed, none failed, 8 are marked to be skipped.
- The cove's main walk: 50 legs, none failed. That was before the flame change too.
- Pictures from several places in the warehouse.

## What was not checked

- **Speed on a real graphics card.** The area draws about 1.1 million triangles, not counting the sea.
- **Sound.** The sounds for right, wrong and order filled were chosen by name. Nobody has heard them here.
- **The release build**, which `scripts/last_boat/play` makes. Only the development build was run.
- **A person playing.** The walker knows where everything is. The times are my guess.
- **The keys R (another shift) and F (throw).** R's effect was tried by asking for the same journey; the key was not
  pressed. The slip at the end of the night, and the full pallets going up, were never seen in a picture.
- **Climbing** the yellow steps and the racks. Everything ordered can be reached from the floor.
- **Making the place again from nothing.** The download script was tried on one model, and the thinning commands in the
  README were not run as they stand there.
- **kora's part:** the board, `scripts/mt check`, the ten speed spots, and the review by another agent.

## Worth looking at while you play

1. Does it stay smooth, above all looking down the length of the hall from the gate?
2. Are the times fair? Is a third of the time the right moment for the distances to appear?
3. Can the small things be seen on the shelves, or is it too dark there?
4. Do the lookalikes amuse or annoy? Is 8 seconds too hard?
5. Do things stay on the pallets when thrown?
6. Do the sounds suit what happens?

Times, points and the 8 seconds are in `assets/areas/last_boat/orders.json`; nothing is compiled after a change. The moment
the distances appear is `HELP` in `src/world/last_boat.rs`, and that does need compiling.
