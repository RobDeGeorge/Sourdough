# People: how to get to a believable face, and to many of them

From the owner's notes 14 and 31 (27 December): Mara's face still looks wrong, and there should be a
tool that makes many different people. One script, one file of numbers for each person, and out come
the parts `src/world/people.rs` moves: body, head, lids, and a plain copy of each for further off.

## What is wrong with Mara today, looked at in note 31

| seen | where it comes from |
|---|---|
| hard black creases round nose, lips and brow | `lamp_light` in `painted.wesl` stops light dead where skin turns away. Real skin lets it creep some millimetres on, and reddens it. Skin is lit as `Kind::Plain`, like a painted board |
| lips and nose look carved | shape: clay in steps of 1.9 mm, then thinned to 23,000 triangles that lie anyhow. No row of them follows an eyelid or a lip |
| eyes do not sit in the face | painted lash line, no wet edge at the lid, no small light in the eye by lamps, no shade from the lid that moves with the light |
| coat and scarf like clay | the same clay, and nothing woven in the surface |
| she never moves her face | head and lids turn as one piece; there is nothing to move a mouth or a gaze with |

So skin and eyes under our lamps come first: every face needs them, however it is made.

## Two ways to a head

**A. Our own.** One head with rows of triangles that run round eyes, mouth and jaw, about 6,000 of them,
drawn once from measures and photographs (`reference/person`, `docs/mara.md`). Numbers move groups of points:
wide or narrow jaw, age, nose, lids. All ours, exactly as heavy as we want. The risk is plain: two rounds at Mara's face
by hand did not convince the owner, and the first head is the hard part. Two failed looks and it is parked.

**B. The free base body of MakeHuman (MPFB for Blender),** with its sliders, dressed, haired and painted by us.
Read on 27 December, nothing downloaded: the program is GPL 3, and its base mesh, sliders and other core assets are CC0,
that is, free for anything and without naming anybody. A program under GPL need not go into the game: only the shape does.
The rows of triangles and the sliders for age, build and face are there already, so a second and third person cost little.
The risk: "no more downloaded models" is the owner's rule, so this needs their yes; and faces straight from it
have a look of their own that people recognise, which our skin, hair and numbers must take away.

**My advice:** B for the bare body and head, if the owner allows it; all that is seen on it ours. If not, A, and then expect
fewer and plainer faces, best with caps, beards and collars.

## One file for each person

`blender/people/<name>.json`, in words a person would use, 0 to 1 or in centimetres, the same for both ways:

    { "name": "Mara", "age": 46, "tall": 168, "build": 0.45, "woman": 1.0,
      "face": { "long": 0.55, "jaw": 0.4, "cheekbones": 0.6, "nose_long": 0.5, "nose_wide": 0.45, "lips": 0.35, "eyes_apart": 0.5, "lids": 0.6 },
      "skin": { "tone": 0.25, "red": 0.5, "freckles": 0.4, "lines": 0.5 }, "eyes": "grey-green",
      "hair": { "cut": "to the jaw", "colour": "brown", "grey": 0.1, "beard": 0 },
      "wears": ["knitted cap", "wool coat", "scarf", "boots"], "holds": "mug" }

What is left out is drawn by lot from the name, always the same for the same name, so people nobody described differ too.

## Order of work

1. Skin and eyes under our lamps, tried on today's Mara: light that creeps round, a thin sheen, a wet lid, a spark in the eye.
   A shader of its own (as leaves of the pines have), so that nothing else in the world pays for it.
2. Cloth: knit, wool and linen that show their weave close by. Hair in locks with light along them.
3. The file per person and the script that reads it.
4. The head, by the way the owner chooses.
5. Mara, then two quite different people. Each face close up by day and by lamplight, beside the photographs.

A person may cost what Mara costs today, about 60,000 triangles close by; aim at 25,000. Further than nine metres the plain copy.

## The base body (the owner's yes, 27 December 2026)

Way B it is. From https://github.com/makehumancommunity/mpfb2, release v2.0.18, the archive of the tag, sha256
`2909fdf3de140d7ba13b024f3316e8c9862b312d80b39469dfeaba25af30d1c8`. Used from it, and nothing else: `src/mpfb/data/3dobjs`
(the mesh hm08), `data/targets` (the sliders) and `data/mesh_metadata`.
Since 29 December also `data/rigs/standard/rig.default.json` and `weights.default.json`, the bones and weights (the owner, in chat: "Yes totally the bones"):
LICENSE.md, part C, names "Rigs, poses and expressions" and "JSON data with mesh information" as CC0, and the weights file says CC0 itself. All of it is CC0 (LICENSE.md, part C, and the head of base.obj).
No line of the program, which is GPL, is used or copied; `blender/lib/body.py` reads the lists itself. No community assets.
It lies in `~/mindtide-work/basebody`, outside git. Skin, eyes, lashes, hair and clothes are ours.
