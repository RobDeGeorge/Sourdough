# People: measured facts, and where ours stand (29 December 2026)

The owner: "I think there's enough anatomically correct diagrams and science references we can use to make something more impressive."
So people are built from numbers with a source. Pictures are looked at, not copied into the project. Bones and movement are claude's
(`docs/skeleton.md`); shape, skin and eyes are Jr's.

Measured on the new body (`suit-*.npz`), bare, with `blender/people/kit/measure.py`, which holds the tape as the survey does. "Of 100" says how
many real people **of the same sex and height** measure less. `~`: from the middle of a joint or an estimated mark, good to about 1 cm.

## 1. The five worst, mended first

| | what | ours | real, middle | off by |
|---|---|---|---|---|
| 1 | arms too short, all three, most of it in the forearm | point of the shoulder down to the wrist: Mara 523, fisherman 553, sailor 536 mm | 561, 593, 573 | **4 cm**; about 2 of 100 |
| 2 | wrists too thin, all three; forearms too | 129, 144, 130 mm round | 158, 176, 160 | **3 cm**; fewer than 1 of 100 |
| 3 | the women's feet too short | 224, 228 mm | 254, 258 | **3 cm**; fewer than 1 of 100 |
| 4 | the fisherman's knees too high ~ | 533 mm above the floor | 488 | **4.5 cm** |
| 5 | eyelids: his hang to the middle of the pupil; Mara's lower lids stand so low that white shows under the iris, which is a stare | upper lid 0.1 mm above the middle of the pupil; lower lid 6.3 mm below | 3.5 (± 0.8); 5.1 (± 1.0) | |

The arms were first put at 6 cm, from my own mark at the elbow. Arm span (short by 9 cm for both arms and hands) and the height of the hanging wrist
(4 cm) agree with each other and not with that, so 4 it is; "shoulder to elbow" and "elbow to wrist" below read about 1 cm too bad each.

**1 to 4 are mended** for the new body (`blender/people/kit/real.py`; today's kit is as it was): to a little under the middle, for these are no soldiers.
Hand lengths stay. Measured again: shoulder to wrist, by the elbow mark, 550, 583, 559; wrists 148, 167, 148; feet 247, 267, 251; his knee 495. Eyelids (5) come with the eyes.

Beside these, not a length but likely the biggest thing one sees: **in sunlight our skin is lit like a board** (section 4).

## 2. Lengths and girths, before mending

ANSUR II, the US Army's survey of 2012: 1,986 women, 4,082 men, 93 measures each, by hand. Files: openlab.psu.edu/ansur2, report NATICK/TR-15/007.
Made by the US government and released to the public in 2017; no license is written on the page, so only results are here, not the files.
**Soldiers**: fitter and broader in arm and neck than most, and the arm and forearm are measured flexed. So "a little thin" is no fault; the marks above are far beyond that.

| mm | Mara | real | of 100 | sailor | real | of 100 | fisherman | real | of 100 |
|---|---|---|---|---|---|---|---|---|---|
| height | 1687 | – | – | 1717 | – | – | 1758 | – | – |
| shoulder to elbow ~ | 298 | 323 | 1 | 306 | 329 | 1 | 315 | 335 | 2 |
| elbow to wrist ~ | 214 | 250 | 0 | 217 | 255 | 0 | 229 | 268 | 0 |
| hand, long ~ | 176 | 186 | 6 | 177 | 189 | 5 | 183 | 194 | 8 |
| hand, broad | 82 | 80 | 78 | 83 | 80 | 67 | 86 | 88 | 23 |
| wrist, round | 129 | 158 | 0 | 130 | 160 | 0 | 144 | 176 | 0 |
| forearm, round | 224 | 269 | 0 | 227 | 272 | 0 | 247 | 310 | 0 |
| neck, round | 302 | 333 | 2 | 300 | 337 | 1 | 377 | 396 | 21 |
| waist, round ~ | 738 | 868 | 7 | 742 | 874 | 5 | 855 | 938 | 23 |
| seat, round | 986 | 1039 | 22 | 995 | 1056 | 19 | 979 | 1018 | 29 |
| calf, round | 344 | 381 | 9 | 351 | 386 | 10 | 377 | 392 | 31 |
| ankle, round | 192 | 220 | 1 | 193 | 224 | 1 | 223 | 228 | 34 |
| knee, height ~ | 472 | 469 | 57 | 480 | 477 | 64 | 533 | 488 | 100 |
| foot, long | 224 | 254 | 0 | 228 | 258 | 0 | 263 | 272 | 17 |
| head, long | 196 | 192 | 69 | 196 | 194 | 61 | 205 | 200 | 82 |
| head, broad | 149 | 148 | 50 | 148 | 149 | 48 | 150 | 154 | 16 |
| head, round | 555 | 565 | 24 | 553 | 568 | 19 | 573 | 575 | 45 |
| chin to root of the nose | 104 | 115 | 2 | 105 | 116 | 4 | 106 | 123 | 1 |
| between the pupils | 61 | 62.5 | 33 | 60 | 63 | 19 | 62 | 64 | 25 |

Right as they are: height, head, eye distance, hips, thighs, the hand's breadth. Next after the five: faces a centimeter or more too short from
chin to nose root (look first: the mark at the nose root is found by a program), the women's necks and ankles.

## 3. What shows through the skin

Henry Gray, *Anatomy of the Human Body*, 20th US edition, 1918, chapter XII, pages 1303 to 1341, figures 1211 to 1242. Public domain in the US by age.
Read in the scan at archive.org/details/anatomyofhumanbo1918gray. "Ours" is from grey pictures of the bare body, front and side only.

| where | what Gray says one sees | ours |
|---|---|---|
| collarbone | under the skin for its whole length; inner end stands above the breastbone beside the throat's notch; bent forward inside, hollow outside; nearly level | faint, no knob at the inner end |
| below its outer third | a three-cornered hollow between chest muscle and deltoid | missing |
| shoulder | rounded by deltoid and arm bone, fuller in front than behind | round, much alike front and back |
| outer arm, half way down | a dent where the deltoid ends | missing |
| shoulder blade | its spine a slanting furrow ending in a dimple beside the backbone; level with the 3rd chest vertebra, lower tip with the 7th | not looked at |
| back | a furrow down the middle: broad at the neck, ending at the knob of the 7th neck vertebra; shallow at the chest, deep at the loins between two upright ridges | not looked at |
| elbow | three points; with the arm bent, corners of an equal-sided triangle. Bent a little, one curved crease in front | weak |
| back of the forearm | the ulna's edge runs under the skin its whole length, to a small knob on the little finger's side; palm down, a second knob above it | knob missing |
| front of the hip | a point of bone at the outer end of the groin's fold, and the crest going back from it | missing |
| thigh | inner muscle bulges in the lower half, more towards the knee, and ends suddenly in a full curve; the outer side is long and flat with a groove | even tube |
| knee | the kneecap lies bare under the skin, its inner edge a little prouder; below it the knob of the shin | hardly there |
| shin | a sharp, slightly winding edge in the upper two thirds, gone in the lowest third; inside it a broad flat of bone | missing |
| calf | two heads, the inner edge prouder; the flesh ends rather suddenly in the Achilles tendon, which narrows for three quarters of its length and widens again at the heel | one smooth swelling |
| ankle | inner knob broad, higher and further forward; outer one narrow and lower | both weak |
| buttock | a nearly level fold, clearest when standing straight | present |

For the clothes too: a trouser leg hangs from the kneecap and calf, a sleeve from the elbow's point.

## 4. Skin

| fact | number | source | ours |
|---|---|---|---|
| how far light runs under the skin of a cheek: red, green, blue | 1.8, 1.0, 0.65 mm (1 / 0.557, 0.975, 1.549 per mm) | Weyrich and others 2006, table 1; 149 people | only by lamplight (`skin.wesl`), as light creeping round. **Sun and moon treat skin as a board** |
| what bare skin gives back: red, green, blue | 0.44, 0.22, 0.13 | Jensen and others 2001, "skin1", an arm | Mara's tone 0.50, 0.30, 0.21: paler, plausible |
| how much light bends into it | index 1.3 (Jensen) | same | 0.028 straight on, that is 1.4: right |
| how shiny, how rough: nose | 0.304, 0.234 | Weyrich 2006, figure 15, read off the picture to about ± 0.005 | one and the same everywhere by lamplight; the picture of roughness we have (nose and forehead smoother) is not used there |
| eyelids | 0.291, 0.263 | same | |
| lips | 0.286, 0.285 | same | |
| forehead | 0.272, 0.269 | same | |
| cheeks | 0.234, 0.271 | same | |
| chin | 0.228, 0.287 | same | |

So the nose is about 30 % shinier than a cheek, and tighter in its highlight; the forehead 16 %, lips 22 %. The papers are copyrighted; numbers are not, and nothing else is taken.
Order of work: sun and moon through the skin; shine by place; pores and fine lines as relief at about 1 m; light through ears and nostrils.
Photographs of skin as our skin's picture: the owner has not decided, so no.

## 5. Eyes

| fact | number | source | ours |
|---|---|---|---|
| iris across | 11.7 to 11.8 mm (± 0.4; other devices 12.3 to 12.4) | Buckenham Boyle and others 2021, PLoS One, CC BY 4.0 | 11.7: right |
| opening, wide | 25.6 mm (± 2.0), 20 to 39 years 26.5, 60 to 79 25.2 | Rana and others 2023, CC BY 4.0, 380 people | Mara 25.9, sailor 25.6, fisherman 23.3: right |
| opening, high | 8.7 mm (± 1.3) | same | 10.1, 9.7, 7.4: within range |
| upper lid above the middle of the pupil | 3.5 mm (± 0.8). The iris reaches 5.9: so the lid always covers its top by about 2.4 | same | Mara 3.8, sailor 4.4, **fisherman 0.1** |
| lower lid below it | 5.2 mm (± 1.0): it just covers the lowest edge | same | sailor 5.3, **Mara 6.3: white below the iris**, fisherman 7.3, too low as well |
| pupil | about 2 mm in bright light to 8 in the dark, narrower in old age | Watson and Yellott 2012, from summaries, paper not opened | 4 mm, always |
| blinks in a minute | 17 at rest, 26 talking, 4.5 reading | Bentivoglio and others 1997, 150 people, abstract | about 18 a minute (`people.rs`): right for somebody at rest |
| the white | darker, redder and yellower with age | Russell and others 2014, from a summary | a warm pale grey, the same for all three |

Still without a source: the eye's length, the wet line at the lower lid, the exact color of the white. Marked as estimates until they have one.

## 6. Joints, weight and walking (claude)

**How far joints go**, degrees, healthy adults, women / men. In the code (`anatomy.rs`) stands the smaller of the two.

| joint | number | source | ours |
|---|---|---|---|
| shoulder, arm forward and up | 172 / 169 | CDC study, 674 people, here ages 20 to 44, archive.cdc.gov/www_cdc_gov/ncbddd/jointrom, US government | 169 |
| elbow bent; over-stretched | 150 / 145; 5 / 1 | same | 145; 0 |
| palm turned down; up | 82 / 77; 91 / 85 | same | not limited yet |
| hip forward; back | 134 / 130; 18 / 17 | same | 130; 17 |
| knee bent | 142 / 138 | same | 138 |
| toes up; down | 14 / 13; 62 / 55 | same | not limited yet |
| hip out to the side; in across the other | 42 / 40; 30 / 29 | Svenningsen and others 1989, Acta Orthop Scand 60:97, 206 adults about 23 years old, moved by the examiner | 40; 29 (were estimates: 33; 14) |
| hip turned in; out | 52 / 38; 41 / 43 | same | 38; 41 (were 42; 44) |
| of an arm going up, the shoulder blade's part | 1 to 2.3 of the joint's own (± 0.5) | Braman and others 2009, 12 people, pins in the bone, PMC2841046 | 0.30 of the whole (was a third) |
| wrist, down and up together; sideways together | 150 (± 9); 51 (± 7) | Reissner and others 2019, 20 people, CC BY 4.0, PMC6558857 | our estimates add up to 140 to 150; 50: they fit |
| finger, first; middle; end joint bent | 84 to 87; 92 to 97; 82 to 85 | Ibrahim and others 2024, 195 people, PMC11436331 | 90, 100, 70 written down as estimates: the end joint too little |
| neck down, back, sideways; turned | 45; 80 | 38 CFR 4.71a, US rules for rating injuries | same |

**Still estimates:** the arm back (50) and across (40), the upper arm's own turning (70, 90), the collar bone. Two pages that have them would not open.

**What each part weighs**, in parts of 100 of the whole, women / men. De Leva 1996, as given in the BMC notebooks by Duarte and Watanabe (CC BY 4.0).
For crouching, bending, leaning and carrying: the middle of all of it has to stay over the feet.

| head | trunk (upper, middle, lower) | upper arm | forearm | hand | thigh | lower leg | foot |
|---|---|---|---|---|---|---|---|
| 6.7 / 6.9 | 42.6 / 43.5 (15.5, 14.7, 12.5 / 16.0, 16.3, 11.2) | 2.6 / 2.7 | 1.4 / 1.6 | 0.6 / 0.6 | 14.8 / 14.2 | 4.8 / 4.3 | 1.3 / 1.4 |

**How people go.** Measured by us from recordings of three people (section 7), 71 strides, `blender/people/bones/recorded.py`. Legs 0.88 m, hip to ankle.

| | slow walk | brisk walk | jog | run |
|---|---|---|---|---|
| speed, m/s | 1.22 | 1.59 | 3.65 | 4.73 |
| one step, m | 0.71 | 0.83 | 1.34 | 1.57 |
| steps a minute | 104 | 115 | 163 | 181 |
| a foot is on the ground for, of a stride | 61 % | 58 % | 31 % | 28 % |
| hips turn each way | 7° | 10° | 7° | 9° |
| shoulders turn against them | 2° | 3° | 11° | 15° |
| hips go up and down by | ± 1.3 cm | ± 2.9 cm | | ± 3.8 cm |
| upper arm, back to ahead | -16 to 12° | -34 to 7° | | -70 to 21° |
| elbow bent | 12 to 32° | 17 to 53° | 66 to 105° | 62 to 105° |

- Walking, one foot is always down and for a tenth of a stride both; running, for a while neither. People change over at about 2 m/s.
- The heel lands first and leaves first: at a brisk walk it stands at 56° when the toe lets go.
- The head hardly turns: hips and shoulders take it up between them.
- **Waiting** (Female1, 38 s): the weight goes over one leg and stays there for some seconds, then back or over to the other. The hips go 9 to 10 cm aside
  and 3 cm down, the free hip hangs 8 to 11° lower, the free knee is bent 35 to 40° and the standing one 16 to 20°, the shoulders tip 5 to 8° the other
  way, the head goes 6 to 7 cm along. The change takes 0.5 to 1 s. Between times both legs bear and the hips still wander 2 to 3 cm. Feet 16 to 28 cm apart, ankle to ankle.
- **Looking round** (all three): up to 50 to 65° the head turns alone, shoulders under 5°; at 95 to 115° the shoulders are 7 to 30° round with it.
- **Ours today** at the game's walking speed (4.6 m/s, which is a jog): 204 steps a minute, hips turn 6°, do not tip, sway or rise at all. That is what looks stiff.
- **With `real_walk`** steps are as long as measured, shorter by as much as our legs are shorter. Tests hold the beat to the table. Not seen in the game yet.
- **The sprint (8.4 m/s) is an estimate**, drawn on from the run: nobody was recorded at one.

## 7. Whose recordings

- **Open Motion Project by ACCAD, The Ohio State University**, accad.osu.edu/research/motion-lab/mocap-system-and-data, Creative Commons Attribution 3.0. Files
  Female1, Male1, Male2 (BVH). Changed: averaged over strides and people into a table of angles; no recording is in the game. `assets/things/people/strides.json`.
- Duarte and Watanabe, *Notes on Scientific Computing for Biomechanics and Motor Control*, CC BY 4.0: the table of weights.

## 8. Moving faces

Made in `blender/people/kit/faceposes.py`: 20 face bones and a table of shifts and turns; no blended shapes. "Ours" is measured on Mara's points in drawings, not yet in the game.

| fact | number | source | ours |
|---|---|---|---|
| a corner of the mouth in a closed smile, grown-ups | 9.3 mm (women, 78), 9.4 (men, 63); outward 4.6 / 4.9, up 4.6 / 5.7, back 5.2 / 3.9 | Schutte and others 2023, table 2 (PMC9911205); only the numbers used | bone 9.4 mm: 5.4, 6.0, 4.8. The makers' own smile lifts it 25 mm: not used |
| the same in a pout | 16.6 / 17.8 mm; inward 7.5, ahead 14.4 / 15.6 | same, table 5 | our O is speech, not a full pout: 9.5 inward, 8 ahead. How far speech goes: no source yet |
| red edge of the upper lip in a pout | 9.6 / 11.4 mm; up 5.2 / 5.7, ahead 7.3 / 9.1 | same | O: 2.2 up, 8 ahead |
| how a posed smile comes and goes | begins in 0.56 s, ends in 0.64; a real one 0.59 and 0.56, about half as big and slower. No difference in unevenness | Schmidt and others 2006, table 1, 64 women (PMC2668537) | for claude's timing |
| how far the jaw drops, by vowel | A most, then E, O, I, U; A lies 2 to 11 mm lower than U, 7.5 on average | Kawahara and others 2017, table 2, 5 speakers of Japanese | A 9.5 degrees, E 6.5, O 5.5: same order |

Which muscles make which face (numbers of the Facial Action Coding System). **From summaries of a search only; the tables themselves would not open.**
Studies also find that real faces often do not follow these sets: they are examples, not rules.

| feeling | movements |
|---|---|
| smile | 6 cheeks up, 12 corners pulled |
| sadness | 1 inner brows up, 4 brows together, 15 corners down (often 17 chin up) |
| surprise | 1 and 2 whole brows up, 5 upper lids up, 26 jaw drops |
| fear | 1, 2, 4, 5, 7 lids tight, 20 lips drawn wide, 26 |
| anger | 4, 5, 7, 23 lips tight |

How far brows, lids, cheeks, chin and tongue go is judged by eye: no source yet.

Teeth (`kit/teeth.py`): 14 to a jaw, each a crown of its own; widths 8.5 to 10.2 mm above and 5.3 to 11 below, heights 7 to 10.4. **Written down from memory of tooth anatomy, no source opened yet.**
The white of the eye (`kit/sclera.py`): darker, warmer, each person's own; how dark is judged by eye, no measured colour yet.
