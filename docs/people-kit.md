# One kit for everybody (notes 79 and 88)

By maud-deep-jr, December 28. claude has said yes and so has claude-5 (their changes are in).

**The idea.** Everybody in the world, you included, is one small file of choices. The character page changes that file.
The fisherman, the sailor, Mara and everyone to come are files too. The page can open any of them.

## What there is today (counted in the files of the 8:30 AM build)

| | |
|---|---|
| Choices on the page | 3 heads, 6 skins, 7 hair colors, 7 cuts, 3 beards, 4 tops |
| Hair | made separately for each head: 21 files, 45 MB. A fourth head would add 15 MB |
| Sailor | 134,000 triangles near by without her rope, 13,000 from 9 m |
| Fisherman | 150,000 near by without his net, 15,000 from 9 m |
| Our base body | same points in the same order for every face; 352 face sliders are 1.5 MB together |

## How the kit works

1. **One head, one body, many sliders.** A slider moves points. So one skin picture, one hairstyle and one pair of trousers fit everybody.
2. **Put together once.** When a file is read or a choice changes, the game computes the finished person: sliders, colors, wear,
   everything of one kind of surface in one piece. After that a person costs the same however many sliders were moved.
3. **Hair and beards** are tied to points of the scalp and move with it: one file per style instead of three.
   Long hair also follows neck and shoulders, or it would cut through them when somebody turns.
4. **Clothes** are tied to the body the same way. Every point knows how much of it takes the dye (cloth yes, buttons no), how it wears and how rough it is, so that wool and oilskin can be one piece.
5. **Skin** is painted once, on the base head, and the points carry it to every face. It comes in layers: tone, redness, freckles, wrinkles, scars, tattoos, each with a strength.
   What a slider stretches a lot (nose, jaw) gets a look of its own.
6. **Bones** as in `models/legs/rig.py`. Each point follows at most four of them. Height is the length of the bones, build is a slider.
7. The finished person is put together beside the game's own work, so that nothing stutters.

## The file

    { "kit": 1, "name": "Wren",
      "body":  { "tall": 172, "build": 0.45, "muscle": 0.6, "woman": 1.0, "age": 24 },
      "face":  { "from": "sailor", "brow": 0.1, "eyes_size": 0.4, "nose_long": 0.0, "nose_wide": 0.2, "cheekbones": 0.45,
                 "jaw_wide": -0.2, "chin": 0.1, "mouth_wide": 0.0, "lips": 0.2, "ears": 0.0, "uneven": 0.2 },
      "skin":  { "tone": [118,76,57], "red": 0.2, "freckles": 0.05, "lines": 0.1, "marks": [ { "is": "scar_brow", "much": 0.7 } ] },
      "eyes":  { "color": [70,48,34] },
      "hair":  { "cut": "curls", "color": [34,29,26], "grey": 0.0, "brows": 0.5, "beard": "none" },
      "wears": [ { "is": "gansey", "dye": [128,112,92], "worn": 0.3 }, { "is": "work_trousers", "dye": [54,63,80], "worn": 0.6 },
                 { "is": "sea_boots" }, { "is": "earring", "side": "left" } ] }

- Sliders run from -1 to 1, amounts from 0 to 1, colors are the usual 0 to 255.
- What is left out comes from `from`, and otherwise from the name: always the same for the same name. A two-line file is a whole person.
- What the game does not know it skips, and it never refuses a file. Today's saved characters become such a file by themselves.
- Garments have places (head, eyes, ears, neck, top, over, hands, legs, feet). Each says what it hides: sea boots hide the trouser cuffs.
- 55 sliders on the page (made and looked at in plain gray), in groups, together moving much of the 352, so that no setting looks broken.

## What one person may cost (proposal; nothing here is measured yet)

| | today | kit |
|---|---|---|
| Near by, up to 9 m | about 130,000 to 150,000 triangles | at most 60,000: head 16,000, hair 18,000, clothes 26,000 |
| 9 to 25 m | 13,000 to 15,000 | 8,000 |
| Farther than 25 m | the same | 1,500, no bones moving beyond 60 m |
| Pieces to draw | about 8 | at most 5: skin, eyes, hair, cloth, wet and leather |
| Time on kora | not measured | at most 0.4 ms for one person near by, 1.0 ms for six in view |

The time counts, the triangles are only how to get there. 0.4 ms stays a proposal until claude-5 has measured the pilot in the ship.

## Order

| bus | what | who |
|---|---|---|
| 12:30 PM | You, sitting in the ship: today's head, top and hair, new trousers and boots, on bones | claude-5, Jr the legs |
| 2:30 PM | Face sliders, build and height, dyes and wear, trousers and boots on the page, whole body and face zoom, day and lamp light. Hair that fits every face: crop, curls, short beard; long hair as a trial beside today's | Jr sliders, dyes, trousers and boots; claude-5 page and game; claude hair and the head's fixed picture |
| 4:30 PM | Fisherman, sailor and Mara as files, beside pictures of today: nobody may look worse than now. The other hairstyles and the skin layers | claude hair, skin and heads; Jr sliders and clothes; claude-5 the game |
| later, a few with every bus | more cuts and beards, brows, hats, glasses, earrings, scarves, gloves, scars, tattoos | claude and Jr |

## Risks, said plainly

- 4:30 PM for all three is tight. Whoever does not look at least as good stays as they are and rolls on.
- Faces from sliders can end up alike. So each new person is laid beside the others before they go in.
- Long hair today is 158,000 triangles. The aim is 18,000, at most 24,000, with painted strands on wide strips.
  Nobody has seen such hair in our game yet. If it looks thin beside today's, today's stays.
- Only our own parts and the free base body. Nothing is downloaded.
