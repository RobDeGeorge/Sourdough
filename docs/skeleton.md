# One skeleton for everybody: the plan (29 December 2026) and what is built of it (4c, 4d)

The owner: "character creation and character rigging needs a whole lot of love, we need these human figures to work like real
human bodies do." claude has bones and movement, Jr shape and face.

**In short.** We take the skeleton that comes with the base body we already use, folded from 163 bones to 88. It is CC0 like the
body and lies in the package we have, so nothing is downloaded. Its joints hang on marker points in the body: change the height
and they move along. `gait.rs` and the grips stay; a new layer between them and the skin spreads their movement over the
new bones and holds every joint within what real people can do. Mara, the fisherman and the sailor become people like all others.

## 1. The bones

| part | today | new | for |
|---|---|---|---|
| trunk | hips, spine, chest | hips, spine_1, spine_2, chest | a back that rounds instead of folding |
| neck, head | neck, head | neck_1, neck_2, head | looking down without a kink at the collar |
| shoulder, each | – | collar, blade | arms up: a third of that comes from here |
| arm, each | upper, fore, hand | upper, upper_twist, fore, fore_twist, hand | palm up or down turns along the whole forearm, not at the wrist |
| fingers, each hand | – (four stiff hand models) | 5 x 3 | any grip, one hand model |
| leg, each | thigh, shin, foot, toe | thigh, thigh_twist, shin, shin_twist, foot, toe | feet turned out |
| face | – | jaw, 2 eyes, 4 lids, 4 brows, 2 mouth corners, upper lip, lower lip, 2 cheeks | talking, blinking, a look; Jr's sliders stay free for the shape |
| helpers, each side | half shoulder, elbow, hip, knee | the same four | keep the volume, below |

Trunk and head 7, shoulders 4, arms 10, fingers 30, legs 12, face 17, helpers 8: **88**. The engine takes 256 bones and four to a point.

Tried with the makers' own weights: folded to these bones and cut to four, half of the 19,158 points lose nothing, 99 of 100 less than
about a tenth, and 460 points more than a twentieth, mostly at the neck, the chest and the shoulders
(278 of them on the skin itself). Just there bodies break first, so those get smoothed by hand and looked at. All 125 joint markers were
found (1,000 points), and the slider for height moves 992 of them.

## 2. What a joint may do

Degrees. **Measured** is the CDC's study of 674 healthy people, here ages 20 to 44, women / men
(archive.cdc.gov/www_cdc_gov/ncbddd/jointrom). It has only these.

| joint | measured |
|---|---|
| shoulder, arm forward and up | 172 / 169 |
| elbow, bent / over-stretched | 150 / 145; 5 / 1 |
| forearm, palm down / up | 82 / 77; 91 / 85 |
| hip, forward / back | 134 / 130; 18 / 17 |
| knee, bent / over-stretched | 142 / 138; 2 / 1 |
| ankle, toes up / down | 14 / 13; 62 / 55 |

**Not checked at the source yet.** The pages with the rest would not open for a program; these come from search summaries of them or
are common textbook values, and are to be compared with a book or an open table before they go into the code:
wrist down 80, up 60 to 70, sideways 20 and 30; finger joints 90, 100, 70; shoulder turned out 90,
arm sideways 150 to 180. Two tries were made; in the code these are marked as estimates.

Hip and shoulder blade have a source now, and wrist and fingers something to be held against: `docs/people-facts.md` 6.

Neck and back are read at the source, the US rules for rating injuries (38 CFR 4.71a, The Spine, note 2, "normal"): neck down 45, back 45,
sideways 45, turned 80; back and hips together forward 90, back 30, sideways 30, turned 30.

Joints that depend on each other, also from textbooks: of an arm going up about two parts are the shoulder joint and one the
blade; a straight knee stops the hip at about 80; finger ends bend with the middle joint, about two thirds as far.
Ball joints get a cone and a twist, hinges one angle. Near the end a joint gives way softly, it does not stop dead.

## 3. Volume at shoulder, elbow, knee, hip

- **Twist** is spread over two bones, so forearm and thigh do not wring like a wet cloth.
- **Bend**: the half bones we have, which turn half as far, and now also move a little: elbow point and kneecap outwards, seat and
  shoulder cap up. How far is a curve per joint, set by eye against photographs.
- **Not** dual quaternions: known to bulge at bent joints, and they would need a shader of their own in three places (picture,
  depth, shadow). Four bones to a point and helpers are what the engine does by itself.
- Measured, not guessed: the volume of a ring round elbow and knee in every hard pose, as a test. First aim: never below 85 % of straight.

## 3b. Where today's body breaks (29 December, step 2)

Ten poses in the game, turned once round, beside the photographs in `reference/pose/`. The people were about 250 dots tall, so this
judges trunk, arms and legs; hands and faces were too small. Worst first.

| pose | what one sees | a real body (photograph) | mended by |
|---|---|---|---|
| both arms up | shoulders stay down; the arms leave the chest like pipes, with a sharp corner sticking out at the armpit | shoulder rises to the ear, blades turn out, the back widens in one line from hip to elbow (08, 14) | collar and blade, a third of the way |
| one arm out sideways | a web of jersey from the upper arm to the waist, like a bat's wing | the armpit is a hollow; the side of the chest stays where it is | weights at the armpit: chest side to chest and blade only |
| arm up, from the side | dark dents and folds in the armpit | smooth | the same, and a shoulder helper that lifts |
| bent forward | the back is a board, the whole fold sits in the hip; the hem stands up like a thorn over the seat | the back rounds from the neck to the hips (07, 11) | two spine bones and two in the neck; hem hangs on the hips |
| squatting | the jersey stands off behind like a plate and hides the seat | seat and thigh one round shape (05) | hem on hips and thighs; seat helper |
| kneeling | boots stiff as when standing, toes in the air | toes bend against the ground | toe bone, already there: posture |
| sitting | the best of them: seat round, thighs keep their thickness; the back very upright | a little rounded, weight on the seat (10, 12) | spine bones; seat helper only a little |
| sword right up, own eye | the elbow slides in front of the glove, the sleeve does not run into it | forearm in line with the glove | shoulder that rises, so that the arm reaches |

So the order inside step 3: shoulder and armpit first, then the back, then the seat.

Two more, seen by claude-9, that belong to movement and not to the weights:
- **Squatting she would fall over backwards.** Weighed (`anatomy.rs`, on trial measures of somebody 1.72 m tall, estimates until ten bodies are measured): crouching
  as `gait.rs` does it today, eye at 0.92 m, the middle of the weight is 11 cm behind the ankles, so behind the heels; standing it is over them.
  Tried on a copy, the eye staying where it is: leaning further alone makes it worse (17 cm), for then the hips go back. **Both together** do it:

  | feet back | lean | weight, from the ankle | hips high | trunk | shin | knee bends |
  |---|---|---|---|---|---|---|
  | today | today | 11 cm behind | 0.32 m | 32 | 29 | 129 |
  | – | x 1.6 | 17 cm behind | 0.43 m | 51 | 29 | 100 |
  | 12 cm | today | 1 cm ahead | 0.32 m | 32 | 38 | 143, more than a knee can |
  | **20 cm** | **x 1.6** | **2 cm ahead** | **0.43 m** | **51** | **34** | **124** |

  The last is the one to look at beside photograph 05 (its trunk and shins lean too, but that man has a book under his heels and his arms out ahead). Not seen in the game yet.
- **Bending down the hips do not go back**, as the man's do in 11. The same sum says how far.
- And the **elbow stays behind the glove**: its pole is the way the cuff looks. Of all places the elbow could be, that one is most in line.

`src/world/anatomy.rs` has the arithmetic, with ten tests: soft ends of joints, hips and shoulders as balls with their limits, the bend shared
out over the back, collar bone and blade that rise with the arm (5 to 10 cm at the top), the elbow behind the cuff, the middle of the weight.
It is built for the tests only, until the new bones are there. What is an estimate is marked as one there.

## 3c. The first figure on the new bones (29 December, step 3)

`blender/people/bones/figure.py` draws Mara's bare body in the makers' close suit, with their weights folded to our bones, four to a point, and the rules of
`anatomy.rs`; no game and no card needed. Sheet beside today's body and the photographs: `~/mindtide-work/.tmp/skeleton-first.jpg`.
- Right: the shoulders rise, flank, armpit and arm are one line, no pipes and no wing; the back is round; the seat is one shape with the thigh when squatting.
- What both bones at a joint hold goes to the half bone between them. That and the moving collar bone do most of it.
- The notch between neck and raised shoulder is gone (`slope`): the makers' weights let the arm hold that slope. A muscle bone of its own was tried and is not needed.
- Under the seat and behind the knee `folds` makes the weights even; the rags there are gone.
- The hollow between neck and raised shoulder: a bone in the shoulder muscle (`swells`) rises 2.5 cm with the arm, one per side, and three bones to each finger, 67 in all. Hanging, flat or closed round a handle: `hands-mara.json`, found by Jr's `handposes.py`; where the handle runs through the fist comes with it.
- Not right yet: a corner at the top of the seat when bending, for the suit has few triangles there; the squatter's soles are flat, which not everybody can do so low.
- In the game: switch `new_bones`, off; `src/world/bones.rs` carries the 27 bones of `gait.rs` over to the 67 new ones, `export.py` writes the figure (25,030 triangles).
- Not shown: clothes, hands closing, faces, movement. Fingers, twist bones and face are left out here on purpose.

## 4. What becomes of what we have

| thing | becomes |
|---|---|
| `gait.rs`, `postures.rs` | stay: they say where hips, chest, head, hands and feet are. A new `anatomy.rs` makes 88 bones from that: back, collarbones, twist, limits |
| the grips | a grip is a set of finger angles (oar, rung, stick, sword, gun, mug). The eight stiff hands go once the fingers look as good; `IN_FIST` stays |
| gloves | the bare hand's weights, one model per side |
| clothes, hair, beard, hats | take the weights of the nearest skin below them, by script; hats and hair hang on the head |
| the ten people | numbers only, as now: their joints come from their own markers |
| Mara, fisherman, sailor | today stiff models without bones. Each becomes a person file, clothes and a posture (stands with a mug; sits and mends; leans). `people.rs` keeps breath, blinking and looking at you, but turns neck, eyes and lids. Old models stay until the owner has said yes to the new ones, side by side |
| the werewolf | keeps his own 29 bones |

## 4b. Recordings of real people

The owner said yes on 29 December: movements only, licence read at the source, and it must allow use, change, passing on and
selling. Found, read at the archive itself (Zenodo, figshare, the lab's own page). No CC0 so far; CC BY asks that the makers be named,
so they are, beside the files (`assets/things/people/strides-source.txt`) and in `docs/people-facts.md` 7. **Taken so far: ACCAD, for walking, jogging and
running** (29 December, switch `real_walk`). 100STYLE was looked at: its actor walks only 0.8 m/s, in a loop, too slow for us.

| source | licence | has | for |
|---|---|---|---|
| 100STYLE, Ian Mason, zenodo.org/record/8127870 | CC BY 4.0 | walk, run, backwards, sideways, standing; one actor in 100 manners; whole body, BVH, 1.5 GB | walk, run, stand; probably start and stop |
| ACCAD Open Motion Project, Ohio State University | CC BY 3.0 | walk, run, turns; three people; BVH and C3D | turns, a second and third body |
| Whole-body marker data, non-cyclic activities, doi 10.7274/28689221 | CC BY 4.0 | whole body, ten people, about 1.5 GB each; C3D: markers, no bones | sit down, get up |
| Gait120, doi 10.6084/m9.figshare.27677016 | CC BY 4.0 | 120 men: walk, stairs up and down, slopes, sit and stand; 1.4 GB per ten people | stairs, slopes. Whether arms are in it: not seen |
| Sitting to Walking, doi 10.26180/24515092 | CC BY 4.0 | 65 people, legs only, about 18 MB each | getting up and going, by age; small enough to begin with |

Left out: Bandai Namco (its older set is non-commercial, no changes). CMU's database: its own page did not answer, twice.

**Since 1 January 2027, for the body seen from outside: one person's whole takes** (`src/world/takes.rs`, switch `lives_by_takes`;
the owner found the body moved like a puppet). 60 takes of ACCAD's Male1, `takes.bin`, made by `blender/people/bones/takes.py`. Several
times a second the moment is found that best fits feet, hips and the way wanted; from there it is played on. Feet that are down are still held,
to the ground as it is. No speed and no time of a jump is written there: both are read off how the player moves. In one's own eyes, crouched,
sliding, climbing and holding on, what follows still counts.

**What was taken before: curves, not films.** A recording played as it is slides its feet, for the ground here is never flat.
- `gait.rs` keeps hips, feet and hands: a foot that stands keeps standing, to the millimetre. That is not up for change, and its tests stay.
- From the recordings come, over one stride and by speed: how far the hips drop, turn and tilt, how back and shoulders turn against
  them, how the arms swing, how the head stays still, when heel and toe leave the ground. They replace the numbers guessed by eye.
- Starting, stopping, turning on the spot: how many steps, which foot first, how far the body leans ahead of them. `gait.rs` sets the feet by it.
- Sit down, get up, shift weight: a short curve each, stretched to the height of the seat. The feet are set first and stay.
- Then a test: laid over the recording, how many degrees are we off at hip, knee, elbow and shoulder?
In the repository: small tables of numbers, a few hundred kB, with a text on source, makers, licence and what was changed. The big files stay
outside git, in a folder of their own, and nothing in them is run.

## 4c. Faces that move (built 30 December, `src/world/faces.rs`, switch `new_bones`)

The owner: "characters need to be able to like move there faces and stuff correctly as well like with emotions and talking and stuff liek that".
**Bones, no blended shapes:** both our shaders bend by bones already, and no triangle is added. 20: jaw, tongue, 2 mouth corners, middle of the upper and of the
lower lip, 2 cheeks, nose, chin, 4 lids, 4 brows, 2 eyes. From 9 m the face is still. Price: to be measured with ten people.
- Jr: shapes, weights, teeth and tongue, and a table: expression or sound of the mouth -> bone -> shift (metres) and turn (radians) at full strength, left and right apart: `poses-face.json`, one per person. The corners ride on the jaw; the table holds what comes on top.
- claude: blinking and small eye movements at uneven intervals; eyes and head look at whoever is near; expressions blend in 0.2 to 0.5 s, never quite
  alike on both sides; the mouth follows the loudness and sound of a voice (no voices yet). In the console: `face smile`.

## 4d. What is built, 30 December (branch `work/claude-skeleton`; switches `new_bones`, `real_walk`, both off)

| file | what |
|---|---|
| `src/world/bones.rs` | the three bodies with 87 bones, near and for 3, 9 and 25 m; from the pose of `gait.rs` to where each bone is |
| `src/world/gait.rs`, `strides.rs` | walking, jogging, running after recordings; `Manner`: somebody old takes steps a quarter shorter, swings the arms less, has a bent back |
| `src/world/faces.rs` | 20 bones of the face: feelings, sounds, blinking, where the eyes look |
| `src/world/islanders.rs` | Mara, sailor, fisherman where the stiff figures stand; put an `Islander` on an entity and somebody lives there |
| `src/ui/desktop/whole.rs` | makes one's own figure and those of the three |
| `blender/people/bones/export.py` | from Jr's files to `assets/things/people/islander-*.glb`: `WHO`, `CLOTHES` |

What went wrong once and must not again: weights that do not add up to exactly 1 pull a point metres away, for the island lies far from the middle of the
numbers; a direction of length nought is a white dot; whatever is hollow (a mouth) must not be turned to look outwards; whoever wears boots stands on their
soles, so the export lifts the body by them; black hair needs less shine than fair.

## 5. Price

Known: one's own body today costs 0.6 ms at most on kora. More bones are little arithmetic; dear is every triangle, drawn
up to three times (depth, shadow, picture). So the aims, **not measured**: own body no more than today; ten people in view 2 ms.
- Further than 9 m: a plain copy with a quarter of the triangles, fingers and face at rest. Further than 25 m: no shadow of its own, moved every second picture.
- **First step before any model changes:** ten of today's bodies at one spot, measured on kora. If that is over 2 ms, fewer triangles come before more bones.
- **Measured, 29 December, late** (kora's card, 1080p, ten people 3.5 to 5 m away, each run from 60 C, none slowed by heat; the empty beach took 13.1 ms by
  day and 16.9 by night). What ten people add, by day / by night:

  | | triangles | adds, ms |
  |---|---|---|
  | today's body | 1,175,590 | 8.5 / 13.1 |
  | today's, without hair | 808,990 | 2.8 / 4.1 |
  | new body | 881,030 | 7.5 / 11.1 |
  | new body, without hair | 514,430 | **0.6 / 1.4** |

  So it is the hair: 36,660 see-through triangles a head. Skin, suit, bones and their shadows together are under the aim. Not told apart yet: how much of
  the hair is its shadow. Earlier numbers here (10 and 16 ms) were taken on a hot card.
- **Measured again, 30 December, night, with all other work halted** (the numbers above were taken beside running builds: the empty beach was 1 to 2.5 ms
  slower then). From 60 C, none slowed by heat. The empty beach: 12.0 ms by day, 14.3 by night. What ten new people add:

  | | beach, day | beach, night | path |
  |---|---|---|---|
  | whole shapes however far | 7.1 | 9.8 | 5.5 |
  | light shapes from 3 m, shadow from the light one | **0.9** | **0.5** | 2.5 |

  A second run of the light ones, a little slowed by heat, gave 13.3 / 15.1 ms in all, after 13.0 / 14.9. The aim of 2 ms is met on the beach, not on the path.
  Light and whole look the same at 3.2 m, enlarged, noon and night. **Start at 60 C:** from 70 the card slows itself, and the empty beach at night read 17.5.
  Not known yet: how much of the hair close by is its shadow (that run was too hot to use).

## 6. What Jr has to change

1. Head and body as one skin over the neck; one bare hand per side, fingers a little apart, in the makers' rest pose.
2. Run the joint markers through the same sliders as the skin and write their places down for every person (today's 27 come from `kit.joints`).
3. Weights by the folding table of the script, for skin first; clothes, hair and hats by nearest skin.
4. Loops round lids and lips closed, and something behind them: teeth and the inside of the mouth, or the jaw stays shut.
Until the names and one file in rest pose are there: no model changes.

## Order

1. Ten bodies measured. 2. The hard poses with today's bones, beside photographs: where does it break? 3. Bones and weights on the bare body,
the same poses. 4. `anatomy.rs`: limits, back, shoulders, twist. 5. Hands with fingers. 6. Face. 7. Clothes. 8. Mara, fisherman, sailor.
Each step can be seen in a build and has a switch; today's body stays until the new one is better in every pose.

## For the owner

- The bones and weights of the base body: yes, 29 December, in chat ("Yes totally the bones"). Same package as the mesh, same CC0.
- How good will it be? Bodies that bend like bodies: yes. Muscles sliding under skin, cloth that falls by itself: no, not in this plan.
