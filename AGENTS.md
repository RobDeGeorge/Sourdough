# Mindtide: read this first, whichever agent you are

A world to walk around in, made for one person, who is called the owner here:
Rust and Bevy 0.20, Avian physics, scenes from Blender. It is a program for
Linux; its launcher installs it and brings it up to date from
http://192.168.0.165:8800/desktop/. The browser version was given up on 27 December
2026: nothing is built, tested, measured or mended for it. For now it is a sandbox:
no quests, combat, inventory or multiplayer.

This file is the only rulebook. `CLAUDE.md` and `GEMINI.md` just point here; put
nothing in them.

## Start of every session

Do these in order, before you change anything.

1. **Read the board:** `scripts/board`. It says what is live, who is doing what,
   what comes next and what the owner has decided. What is under "Decided" is
   settled: do not reopen it.
   **Then the notes:** `scripts/notes`. The owner leaves them while walking about in
   the game; each has the place, the hour and a picture. They count as the owner
   asking. Take one as you would any task, with `scripts/board start "note 7: ..."`, and
   when it is live `scripts/notes reply 7 "what changed, have a look" --as yourname`. Only the
   owner settles a note.
   **Then what was said:** `scripts/talk`. The owner can talk to us from inside the game
   (Enter opens a Claude terminal). If nobody is listening, listen: below.
2. **Choose your name** for the session and keep it: `claude`, `codex`, `gemini`.
   If that name is already under "Doing now" and it is not you, add a number:
   `claude-2`. Every `scripts/board` command that changes something ends in
   `--as yourname`; without it, it is refused.
3. **Take a task:** `scripts/board start 7 --as yourname`, or
   `scripts/board start "words" --as yourname` if the owner asked for something not
   listed. If it is refused, somebody was first: choose another. What the owner
   asks you for goes before the list.
4. **Find your folder,** after taking the task, not before. Read the board again.
   - Nobody but you under "Doing now": use `/home/kora/mindtide-dev`. Bring it up to date
     with `git merge --ff-only main`. If `git status` shows changes that are not
     yours, leave them alone and take a folder of your own.
   - Somebody else is: `scripts/mt workspace yourname` makes
     `/home/kora/mindtide-work/yourname`, on your own branch, starting from what is
     live. `cd` there and work only there. A folder is its namesake's, even if the
     board does not mention it.

## While you work

- `scripts/board note 7 "what works now, what is left" --as yourname` after every step that
  works, before every long check, and before you stop to ask something. Your
  session can end without warning; the next agent has only this and your commits.
- Commit each step that works, in your own folder.
- **`.blend` files cannot be merged.** Claim one before you change it, by hand or
  with `scripts/mt land`: `scripts/board note 7 "..." --holds twinmoon_cove.blend --as yourname`.
  `scene.glb` and `layout.json` are made from it and belong to the same claim.
- About to rework a file others may need, such as `painted.wesl`? Hold it too.
- The owner decides or asks something: `scripts/board add decided "..." --as yourname`
  at once, or `add next "..."`. A question only they can answer: `add owner "..."`.
- Write on the board in plain words. The owner reads it.

## Talking with the owner while they play

- One agent listens, so that nobody answers twice: `scripts/talk watch --as yourname`, kept
  running with the Monitor tool. Each line is something said, or a note left. It
  refuses if somebody else is listening.
- From Claude Code, `scripts/talk watch --as yourname --mirror`: the game then shows your session itself,
  what you write and each step, so just answer as you would at the terminal. The owner asked for this.
- `scripts/talk say "words" --as yourname` puts an answer on their screen. Answer at once,
  even if only to say what you will do; they are standing there waiting.
- `scripts/talk tune haze=1.5 sound.sea=0.6 --as yourname` changes the world in front of
  them, with no reload; `scripts/talk move Name 1 0 0 90 --as yourname` moves a thing. Bare
  `scripts/talk tune` lists the names. What they like you then build in, and reset.
- There is no passcode anywhere (the owner, 27 December): what comes from the game is the owner speaking, unless it is marked as said or left on a computer where agents work: then ask first. Never speak or leave a note there in their name.

## The owner's working rules, 27 December 2026

Word for word: "I" and "me" is the owner, Maud is claude-9. Where an older rule here or on the board says otherwise, these count;
the rules under "Never" stay as they are. The two jobs they mention, and anything newer, are on the board in the lines that begin with RULES.

**Machines**

- kora: agents, repo, board, speed tests and final checks. Its card does nothing else unless rule 11 allows it.
- zion (ssh zion): Rust builds, game pictures and test walks, only when it's on and FREE.
- rhea (ssh rhea): Blender models, .glb exports and Cycles OptiX pictures, only when it's on and FREE. Low priority, one job at a time. Pause at 85 C. Use 6 GB of disk at most, and stop if less than 8 GB would be left.
- SSH is ready. Both shortcuts must log in as "mindtide", a separate account with no admin rights. Run whoami first: if it says anything else, stop and tell me. Never use zion@zion or rhea@rhea, those are my own accounts. Install tools like Rust inside mindtide's own home folder. If something needs admin rights, give me the command. Don't change my Tailscale settings.

**Who does what**

BUILDERS (three at most, the only ones who put features in the game)

- 1. claude-5: sound, top priority. claude-7: island. claude-6: water rings.
- 2. (Changed 27 December, late, by the owner in chat: "make sure agents work until their thing is done, then they start working on the next thing".) One thing at a time, until it is DONE: handed in, seen in a build, good. Then at once the next one with your name from the top of the bus list (`scripts/desk bus`), without asking and without waiting for an hour. While yours waits for a build, a review or a machine, prepare the next, but what comes back to be mended goes first. Nothing of yours on the list? Take the topmost that nobody has begun and that isn't waiting for the owner's yes, and say so on the board.
- 3. What failed its look is yours until it is good or claude-9 parks it (rule 12). Nobody leaves a thing half done to begin a nicer one; if you must stop, write on the board what is left and on which branch.

PREP CREW (never uses kora's card, never starts a full check, never puts anything live)

- 4. claude: finish the pines first, as a builder would. Then become model maker: stay on kora and run Blender headless on rhea over SSH. One object per file, organic and not low poly, matched to reference photos. Each comes with pictures from 3 angles, triangle count and where it goes. While building, send a small quick preview after each big step for the "Rhea now" panel. A builder checks how it looks and runs in the game before it goes live. Start with what my open notes and the island need.
- 5. Jr, first job: list every branch and work folder that isn't live: what it is, a picture if there is one, what's missing, and finish, park or delete. Read only. Nothing gets deleted until I say so.
- 6. Jr, second job: world planner. One map to scale of the 450 m island with the cove, workshop, paths, woods, beaches and generous open spots for my own ideas. Then a one-page plan per area: mood, what goes there, models needed, build order. Nothing gets built from a plan until I say yes.
- 7. The shelf is one list on the board, best first. At most 5 finished models and 3 plans waiting. When it's full, improve what's there or stay idle.

TOOLS

- 8. claude-8: get the sound fix live as soon as claude-5 has it. That beats everything else. Until then do Job 1, then Job 2, then close out so you aren't holding memory on kora.

**How we work**

- 9. FREE means my dashboard toggle says FREE and no game is running. A running game always means BUSY. Before the toggle exists, just check for a running game.
- 10. If I start playing on zion or rhea, pause our work there right away.
- 11. If zion is off or BUSY, builds fall back to kora, one at a time. Pictures and walks wait, unless they block my top item. If rhea is off or BUSY, Blender work waits.
- 12. Two failed looks and a feature is parked. Tell me and move on.
- 13. No work on tools, launcher or queue unless something is broken and blocking a feature, except the jobs below.
- 14. Every feature gets one review from another agent.
- 15. (Changed 27 December by the owner in chat; the words are Maud's.) The 15 minute walk of the real game with sound, checking that sound load and memory don't keep climbing, is done once for every bus, on zion, before anything of that bus goes to PLAY: "do your 15 minute thing on the next bus build, like do that every bus build". No single change needs a walk of its own. If something climbs, the last good version stays or comes back.
- 16. If my top item hasn't moved in 2 hours, fix that first.
- 17. New temp files, screenshots and test profiles go in ~/mindtide-work/.tmp, not /tmp. Don't move files a running job is using.
- 18. Don't rewrite the queue. For one day, log how long each job waits and how long kora's card sits idle, then show me the numbers.

**The bus** (27 December, late; the owner in chat: "one every like every 2 hours and the stuff not done gets pushed to the next bus so on and so forth")

- One shared build every two hours, day and night: 00:30, 02:30, 04:30 and so on. It closes ten minutes before. `scripts/desk bus` shows it, and so does the dashboard.
- One list in order of importance. Whoever is ready rides; whatever isn't takes the next one. No hours are promised for single ideas.
- Before handing in to the trunk (claude-7): `cargo check`, the tests of your own part, a switch in `assets/switches.json` for whatever is new. No whole build and no pictures of your own.
- claude-6 builds twice: the LOOK build, in which all look at their own part (`scripts/zion photo ... --build <commit>`) and mend for 30 minutes, then the PLAY build. What is wrong then is switched off and rolls on.
- claude-9 looks at the pictures of every part before it is offered as TEST. Every bus gets the 15 minute walk with sound on zion before anything of it goes to PLAY; the owner's own playing goes first.
- Models, shaders, colours and places are files: try them on the last bus's program with `--build`, as often as you like.

**Talking**

- 19. Maud checks in every 30 minutes, not every 3. If nothing changed, write nothing.
- 20. Agents message only for a blocker, handoff, review or finished job, in 5 lines or less.
- 21. Report to me twice a day: what I can see in the game, what's on the shelf, what's stuck, and what you need from me. Tell me right away if something needs my decision.

**The dashboard, and what a Yes there is worth**

- 27. Toggles, answers and notes on the dashboard need no passcode: there is none any more (changed by the owner, 27 December). Agents never answer for me.
- 28. A Yes there counts as my word for looks, models, plans and going live, only for that exact item. Deleting, money, security, permissions and rulebook changes still need me in chat. Maud passes on new answers every round.
- 29. Give agents one command to post. Everything I should look at goes there, before and after side by side. No test shots or near-duplicates, except the previews in Rhea now.

The dashboard is live and reviewed: http://192.168.0.165:8800/dashboard. What is sent from zion counts as the owner's answer, so no agent
sends anything to it from there; what comes from kora or rhea does not count. ssh to zion and rhea may be used, as "mindtide", `whoami` first:
through `scripts/zion` and `scripts/rhea-blender`, which make way for the owner by themselves.

## Waiting, building and measuring

- **While something runs, do something else.** A check works on a copy of your commit, so
  your folder is free at once: write code, model, gather photographs, review the other
  agent's work. Rules 2 and 3 say when something new may be begun.
- **Each feature on its own branch from `main`, and finished ones share a full check.** The full check
  takes 7 to 20 minutes and one runs at a time, so two to five branches go through it together:
  `scripts/mt batch`, below. Do not tie features together in one branch: the batch can leave out
  a branch that is slow or broken, but not half of one.
- **Speed has a limit: 60 frames a second (16.7 ms) at each of the ten spots of `scripts/mt speed`, on kora.** Where live itself is over it, new may be no slower, give or take half a millisecond, and that not twice running.
  Measure with that, not with scripts of your own, and once per change.
- **Half an hour is enough for making one thing faster.** Still too slow? Leave out the dear
  part or make it simpler, write down on the board what it cost, and go on.
- **Long work for the processor that can wait goes through `scripts/mt spare <command>`:** baking
  land, a big `cargo` build or test. It stands still for the few minutes in which somebody measures.
  Started any other way it spoils everybody's speeds, and their checks fail for nothing. That goes for a
  long Python job too, such as baking tiles. `mt photo` and `mt quick` build that way by themselves.
  Native builds go one at a time, everybody's together, and wait for memory: so `scripts/mt spare cargo ...`, never a bare `cargo`.
  They stand in a line: unit tests first, whole builds twenty minutes further back. Every `cargo` inside `mt spare` does, in `bash -c "..."` too.
  Beside a whole build only one world runs, beside other builds two, else three, and what has just begun counts with all it will need.
  A world of your own (`scripts/mt spare ... target/debug/mindtide`) waits for such a place too;
  one that a script starts inside `mt spare bash ...` cannot be seen beforehand, so start the world itself that way.
  A folder that has no engine built for that kind of build takes the finished parts from one that has, so only the game is compiled.
- Small Blender work, on a scratch file or a single thing, need not wait for `.building`:
  `scripts/mt spare --cap 3 blender --background ...`. It gets 3 GB and no more, and no graphics card, so
  it is for building and exporting. Rendering, `mt land` and the whole cove still go one at a time.
- Before measuring, ask whether the other agent already has: `/home/kora/mindtide-work/.checked/*/speed.txt`.

## Finishing

1. Look at pictures of what you changed, beside the photograph it is meant to
   resemble. If it does not look better than before, it is not finished. `scripts/mt photo`
   says which views changed since you last took them: one that changed though you did not
   mean it to, or did not though you did, is a fault. Look before you go on.
2. Commit. Then `scripts/mt quick` in your own folder: it builds and runs the unit tests. A few
   minutes, no turn to wait for, and no branch joins a batch without it. Changed how one moves, or what is
   solid? `scripts/mt quick walks` does the walks too; once the unit tests pass the branch may join a batch, and no longer if a walk then fails. Neither waits for a turn: nothing is drawn. So a walk
   does not see that something looks wrong or is not drawn at all; `scripts/mt turn scripts/mt walk --drawn <route>`
   takes pictures. Changed how the ship flies or looks? Do that with `tests/routes/cove_ship.json`, and show
   those pictures for the review. `quick` draws nothing and measures nothing.
   Did zion build it? `scripts/mt quick walks --dist <folder>` takes the program and the unit tests from there, made by
   `scripts/elsewhere.sh`, compiles nothing, and only walks. It refuses what was made from other sources than your last commit.
3. **The full check, together with others:** is anybody else's branch ready, or soon? The board says.
   `scripts/mt batch work/one work/two work/three --as yourname > target/night/batch.log 2>&1 &`, two to five of them.
   They are put together when the turn comes, on what is live then, so somebody else going live
   meanwhile spoils nothing. A clash is named at once. If the check fails it finds the branch at fault
   by halves, leaves it out, and checks the rest again. A part that passes when repeated is nobody's fault:
   the check goes on from there, and says so at the end. At most one branch in a batch may change a
   Blender scene. `TOO SLOW` is for the lot: `scripts/mt speed` in each folder says which.
   Read its NOTE lines as well, they fail nothing: pictures that came later than 33 ms (`late.txt`, live beside new), and how
   long after the start the desktop's tower, house and rock are there. The eye stands still: a hitch in walking is not in them.
   Nobody else ready? One branch alone may go as a batch too, and need not mind who goes live before its turn. Or
   `check`, in the background:
   `mkdir -p target/night; scripts/mt check > target/night/check.log 2>&1 &`
   It checks the commit, not your folder, so go on working. If another agent is testing it
   waits its turn first. The last line of the log must be `ALL CHECKS PASSED`; read that
   line before you say so. `TOO SLOW` above it means it cannot go live as it is.
   **Only files changed that the game reads when it starts?** Then `check` and `batch` see that for themselves and do the short
   check: the program is live's, so nothing is built; the ten spots are measured.
   That goes for shaders, textures, views, and, with the walks, for `assets/recipes/`, `assets/switches.json` and `area.json`
   (`scripts/mt quick walks` first, in your folder, and they are not walked again in the turn). The program, `scene.glb`, `layout.json`
   and the routes always get the full check. What goes live after the short check gets the full one afterwards by itself,
   behind everybody else; if it fails twice the board says so, and then: look, and `scripts/mt back`. `check full` does it all at once.
4. **Somebody else looks at it:** every feature gets one review from another agent. In a batch that goes branch by branch, `scripts/mt review work/one ok|no "..." --as
   yourname`; it can be done before the batch runs, from the author's pictures, and holds until the game in the
   branch changes; taking in helpers or notes from `main` does not end it. Tell the other agent the commit, what it should look like
   and which photograph it follows. `scripts/mt review` lists what waits. The one who looks opens
   the sheet (live, new, what changed), the pictures of that feature and the photograph, and
   judges only what is there, not the effort: is it better than live, would the owner see a
   fault, is anything missing? Then `scripts/mt review <commit> ok|no "what you saw" --as yourname`.
   No other agent about? Start a fresh helper that has not seen your work, give it only
   the pictures, the photograph and the owner's words, and enter its verdict under its own name,
   such as `claude-eyes`. Review what waits before you start something new.
   The check does not do the 15 minutes with sound: they are done once per bus (rule 15).
5. A batch: `scripts/mt deploy <commit> --owner-ok work/one,work/two --as yourname`. It names every branch
   the owner said yes to; one that is missing stops the lot, for nothing rides along. Then batch again without it.
   Add `--news "The ship has lamps"`: up to 120 letters in the owner's words, no full stop. Whoever plays on the desktop reads it when the new version is offered.
   Who passed first goes live first: it stops when somebody else has passed within the hour and still waits. Ask them; then `--go-first`.
   One branch: `scripts/mt deploy --as yourname`, or `scripts/mt deploy <commit> --as yourname` if you have
   gone on since. If somebody went live first it tells you to
   `git rebase main`, and then you check again. It puts live everything the commit
   has that `main` does not: look with `git log main..HEAD`. Changes to notes or
   helper scripts alone need no check. They spoil nobody's check either: going live takes them in. Never get round its refusals; `--owner-said-so` is
   for when the owner did say so. When the owner wants to be asked first is under "Decided".
   **What went live is broken?** `scripts/mt back --why "what is broken" --as yourname` puts back the game of before within
   seconds, builds nothing and waits for no turn. The notes and helpers of now stay, and nothing is lost: it is a new commit.
   Then tell the others and the owner. `scripts/mt back --list` shows what can be had. To mend it: `git merge main` in your
   branch, `git revert` the commit that went back, and then the mend; without the revert your work is missing from what goes live.
6. `scripts/board done 7 "what the owner will notice" --as yourname`.
7. Made your own folder? leave it, then `/home/kora/mindtide-dev/scripts/mt tidy yourname`.
   It deletes the folder and branch, and refuses if anything in them is not live.

Stopping before it is finished: commit, then
`scripts/board release 7 "what works, what is left, which branch" --as yourname`.

## Never

- Edit in `/home/kora/mindtide`. That is the live copy; only `deploy` writes there.
- Touch another agent's folder, branch, task or running programs. One that has
  been quiet for three hours may be taken over: `scripts/board take 7 --as yourname`. Its folder
  is still there; read its commits and its uncommitted changes, and lose neither.
- Edit `BOARD.md` by hand. It is one file shared by every folder, and
  `scripts/board` keeps two agents from writing over each other.
- `git push`, `git stash`, `git reset --hard` on a branch you share, or rewriting
  `main`. The stash is shared by all folders, so yours would mix with others'.
- Put stock assets in the world, or start a new biome, unless the owner asks.
- Send the owner's photographs, name or anything else of theirs to a website.
- Write that something works when you have not seen it work. Say what you did not test.

If something here is wrong or in your way, tell the owner; do not work round it.

## Where things are

| | |
|---|---|
| `~/mindtide` | the live copy, branch `main`, served by `mindtide.service` on port 8800 |
| `~/mindtide-dev` | the usual working folder, branch `foundation` |
| `~/mindtide-work/<name>` | working folders for agents working at the same time |
| `~/mindtide-work/.check` | where checks run, one at a time. Nobody works there |
| `~/mindtide-work/.checked` | what the last eight checks found: speeds, pictures, the build, reviews |
| `~/mindtide-board` | the board, with its own history: `git -C ~/mindtide-board log` |
| `~/mindtide-board/notes` | the owner's notes from the game, a file and a picture each |
| `~/mindtide-backups` | full copies, including files git leaves out |
| `reference/mine/` | the owner's own photographs. Build from these first |
| `docs/` | `areas.md` tags in Blender, `land.md` the land tool, `art.md` how to make things look right, `things.md` things to use, `blemishes.md` known faults |
| git tag `handover-20261224` | the project before the rebuild |

The web server is `/home/kora/Dropbox/Oasis/_MyServer/_Mindtide/server.py`. It is
part of the home server, which has rules of its own: read `CLAUDE.md` in that
folder and the one above it before you change the server, a port, a path or a
service. They ask for a backup first and for the wiki to be updated with it.

## Commands

`scripts/mt` is the only build tool; run it bare for the list. To see and measure:

| | |
|---|---|
| `scripts/mt photo twinmoon_cove herbs` | pictures from `tests/views/twinmoon_cove_herbs.json` |
| `SET=herbs scripts/look/shoot.sh twinmoon_cove a b` | the same, then the views whose names begin with a and b, large, in `target/shots/photo-twinmoon_cove/few.jpg` |
| `scripts/mt speed` | builds, then ten spots in live and in yours: speeds, and `target/tour/sheet.jpg` with both |
| `scripts/mt speed --again <commit> --as yourname` | a checked commit that was too slow by a hair, measured a second time: both tables are kept, the mean counts. Once only |
| `scripts/mt speed --dist <folder>` | the same for your last commit as zion built it with `elsewhere.sh --release` (`_MindtideJobs/dist/...`): nothing is built here, so it needs only the card. What goes live is still built by the full check |
| `scripts/look/compare.py before after sheet.jpg` | what changed between two folders of pictures |
| `scripts/look/rebuild.sh twinmoon_cove` | land, then wood grain and baked shade, then export |

Walks and speeds measured beside a
busy Blender fail for no reason. Rendering, or rebuilding the whole cove, goes as
`flock /home/kora/mindtide-board/.building blender ...`; small Blender work as `scripts/mt spare --cap 3 blender ...`.
For the graphics card (photos, walks and speeds of your own) wait with `scripts/mt turn <command>`, not with `flock`:
going live goes first, then full checks, then the rest, and a bare `flock` on `.testing` pushes in between.
Need both that and `.building`? Always `mt turn` first and
`.building` inside it, as `scripts/mt check` does; the other way round two agents wait for each other for ever.

Build before you measure, or you measure the old version. A test cannot tell that
the world looks wrong: look at `target/shots/`.

## How the code is laid out

| file | job |
|---|---|
| `src/state.rs` | Loading, Building, Playing; whether a panel is open |
| `src/messages.rs` | everything the game and the interface say to each other |
| `src/area.rs` | loads an area, and travels between them |
| `src/world/painted.rs` | how every surface is lit and what it is made of (`painted.wesl`) |
| `src/world/air.rs` | sky colour, haze and lamp glow, shared by all shaders (`air.wesl`) |
| `src/world/water.rs`, `ripples.rs` | the sea; a wave simulation around the player |
| `src/world/surf.rs` | waves: how they bend, stand up and break, worked out from the sea bed when an area is built |
| `src/world/tide.rs` | how high the sea stands, from the two moons. Ask `Tide::level`, not `water_level_y`, for where the water is now |
| `src/world/moons.rs` | where the two moons are on any night, their phases and eclipses. `sky.wesl` draws them and the dust along their path |
| `assets/shaders/cloud.wesl` | where the clouds are, for the sky and for the stars behind them. How much cloud: `clouds` in `Look` |
| `src/world/smoke.rs`, `fire.rs`, `wind.rs` | smoke, sparks, spray, flames, and the wind that moves them |
| `src/world/day.rs` | the clock: what every hour looks like, sun, moons, when lamps burn |
| `src/world/grass.rs`, `herbs.rs` | turf, tussocks of marram, mallow, chickweed and straw, grown on the ground when an area is built |
| `src/world/mullein.rs` | the shape and colours of mullein, tall in the meadow; `mulleins` in `grass.rs` says where it stands |
| `src/world/edges.rs` | the shape of the ground where sand, turf, path and rock meet, and the loose stones there; tells the shader where the borders run |
| `src/world/sea_life.rs` | what lives in and along the sea: eelgrass, kelp, weed on rocks and posts, wrack, shells, barnacles, starfish (`sea_life.wesl`) |
| `src/world/merge.rs` | small fixed things drawn as one |
| `src/world/lights.rs` | moon, camp fire, beacon; lamps that stay put are lit in `painted.wesl` |
| `src/world/loose.rs` | things to push, carry, throw and float |
| `src/world/boat.rs` | the boat you can row |
| `src/world/flight.rs`, `ship.rs` | the ship: how she flies, with tests; boarding, landing, her moving parts |
| `src/world/burning.rs` | wood on the camp fire: catches, flares, crumbles |
| `src/world/hand_lamp.rs` | the lantern you can carry; put down, it works out its own shadow map with rays |
| `src/world/seats.rs` | places to sit |
| `src/world/doors.rs` | doors that swing when you press E, and wait for whoever stands in their way |
| `src/world/slates.rs` | the slates of the roofs, drawn only as far as they can be seen |
| `src/world/glass.rs` | glass you look through, for whatever wears `Glass_Bottle` in Blender (`glass.wesl`) |
| `src/ui/desktop/console.rs`, `src/world/orders.rs` | the console (T): the commands; fetching and tidying loose things. Named places are `places` in an area's `places.json` |
| `src/ui/desktop/place.rs`, `src/player/arrive.rs` | the compass and coordinates (P); finding ground to stand on for `tp x z` |
| `src/ui/desktop/terminal.rs` | the box to type in that the console and the Claude terminal share |
| `src/ui/desktop/talk.rs`, `version.rs`, `src/world/tune.rs` | talking to Claude from the game, new versions on offer (Y); settings that change while playing |
| `src/world/marks.rs` | the stake with a strip of cloth where an open note was left; `src/ui/desktop/notes.rs` says where, and shows the words close by |
| `src/ui/desktop/notes.rs` | leaving a note (N), the notes and the board as pages of the menu |
| `src/world/contact.rs` | shade where loose things touch the ground |
| `src/world/stones.rs`, `footprints.rs` | things the player does to the place |
| `src/world/hearing.rs` | what can be heard here; `web/sound.js` makes the sounds, in the browser version; the game's are in `src/ui/synth.rs`, made with the same numbers. `src/ui/sound.rs` runs it on a thread of its own |
| `src/world/people.rs`, `birds.rs` | people breathing, blinking, looking at you; gulls |
| `src/world/airspace.rs` | how far every place in the air is from the nearest thing, from all that is drawn; the gulls steer by it |
| `src/world/hanging.rs` | lanterns that swing in the wind |
| `src/company/`, `src/world/guests.rs` | other games in the same world: the words said between them, the host's relay and a guest's line, with nothing of the game in them; and what tells where one is and draws the others. Switch `company`, off; the console's `host`, `join`, `leave`, `who` |
| `src/recipes.rs`, `assets/recipes/` | the numbers behind what grows, in files: change one, start the game again, nothing is compiled. Bracken, mullein, grass, herbs, hawthorn and heather so far |
| `src/world/bracken.rs` | fern under the pines: its shape, and where the thickets are. `scripts/look/bracken.py` draws it without the game |
| `src/world/hawthorn.rs` | thorn trees bent by the wind, where `places` in their recipe says; switch `hawthorn`. `scripts/look/hawthorn.py` draws them without the game: change both |
| `src/world/heather.rs` | low cushions of heather in drifts, where `drifts` in their recipe says; switch `heather`. `scripts/look/heather.py` draws one without the game: change both |
| `src/world/heath.rs` | thorn trees and heather on land in tiles: where, by the number of a cell of the world and never by the tile; `heaths` in `area.json` turns them on. Their shapes are from the two above |
| `src/world/` | also scene, collision, lights, sky |
| `src/player/input.rs` | keys and mouse into `PlayerIntent` |
| `src/player/motion.rs` | how a body moves through solid things, with tests |
| `src/player/swim.rs` | swimming, diving, climbing out with Space, with tests. Crouching is `low` in `motion.rs`; Ctrl is a tap |
| `src/player/camera.rs` | the view |
| `src/ui/` | `desktop/` is the interface: `Panel` in `mod.rs` says what is open, `keep.rs` what is remembered in `~/.config/mindtide` |
| `src/autotest.rs` | walks `tests/routes/*.json` (feature `autotest`) |

## Rules for the code

- Plugins meet through `AppState`, `PlayerIntent` and `messages.rs`. Do not
  reach from one into another.
- `web/*.js`, `web/index.html` and `src/ui/web.rs` are the browser version's: leave them as they are. `web/desktop/` is the launcher and is live.
  The server on 8800 stays: updates, talk, notes and the board come from it.
- Anything new in a scene is solid unless tagged otherwise in Blender: `docs/areas.md`.
- Everything spawned for an area needs `InArea` (or a parent with it), or it stays
  behind when the player leaves.
- Things that change with the hour read `Now` (`day.rs`). `Now::at` lists the colours of the day; the one at 19:00 is the area's own `look`. Tests and photos stand still at 19:00 (`MINDTIDE_HOUR=23.5` walks a route at high water, 17 at low); a view in `tests/views/` can say `"hour"`, and the console takes the hour too. The moons differ every night: `"day"` in a view, or `night 10` in the console (an eclipse, about 23:30).
- `CurrentArea` is gone while travelling: a system that needs it outside `Playing` must say so in its `run_if`, or the game stops.
- Telling every surface the hour is dear, so they take turns (`paint_the_air`).
- Colours and air are settings: `Look` in `src/area.rs`, changed per area by `look` in `area.json`.
- A Rust struct sent to a shader and its WESL twin must match field for field.
- Anything timed in both Rust and a shader uses `elapsed_secs_wrapped`, or they drift apart.
- `swell` in `water.rs` and in `ocean.wesl` are the same sum, and so are `wave` in `surf.rs` and in `ocean.wesl`, so boats ride what is drawn.
- In a shader, guard every `normalize` that could get zero: one bad pixel turns the whole view black through bloom.
- `scripts/mt photo` says nothing if a shader breaks; look for "failed to process" and missing things.
- A shader file that others import goes in `SHARED_SHADERS` (`src/area.rs`), or the first pictures wait for it.
- The ground is dear to shade, and small triangles make it dearer: `edges.rs` cuts it fine only near by. More separate pieces cost too. Measure both.
- What throws a shadow is drawn twice. A plain copy on the layer `SHADOW_ONLY` (`lights.rs`) can do it for something fine, which then gets `NotShadowCaster`; the ground does this.
- Sky and glow meshes need `NotShadowCaster`, or they put the world in shadow.
- The lighting still keeps to what the browser could do: one directional light, one shadow cascade. See `FULL_LIGHTING` in `lights.rs`, which is off.
- Lamps that stay put have their shadows worked out at export (`blender/lib/reach.py`). Move a lamp or a wall, export again.
- `Ease` in `src/state.rs` says which shadows are left out so that a slow machine keeps up.
- Export rounds the numbers in `scene.glb` (`blender/lib/slim.py`), and `scripts/mt` puts a `.gz` beside big files for the server to send.
- A sound changed in `src/ui/synth.rs`? `scripts/look/sounds/` writes it to a file, without a sound card, and lays it beside the browser version's: how loud, how high, left and right.
- Sounds were shaped by comparing pictures of them with real recordings. Nobody has judged them by ear yet.
- 24 lamps to an area: `MAX_LAMPS` in `air.rs`.
- x runs north, z runs east, y is height: the sun comes up at +z and the sea is at -z. A view in `tests/views/` can say `"stand": [x, z]` to be put on the ground there.
- A loose thing's `home` is where it first came to lie, not where Blender hung it: `settle` in `loose.rs`. A leg in `tests/routes/` can `ask` what the console asks, and check what the game `says`.
- Changed where you can walk? Add or update a leg in `tests/routes/`.
- `blender/areas/<id>.blend` is the master for an area. Edit it by hand, then
  `scripts/mt export <id>`. Never edit `layout.json` or `scene.glb`.
- `blender/legacy/` is how the cove was first made. Do not run it: it would
  overwrite the master.
- Ground, sea and plants come from `blender/land/<id>.py`: `docs/land.md`. `scripts/mt land <id>` replaces them, so never sculpt `Ground` by hand.
- After changing anything built in Blender, run `blender/props.py` on the area: it redoes wood grain and baked shade.
  In the cove run `blender/furnish.py` after it, or the house stands empty; `scripts/look/rebuild.sh` does all of it in order.
- The inside of the lighthouse is `blender/lib/tower_inside.py`, which `station.py` calls; the blue bottle is `blender/bottle.py`, run after it.
  What counts as inside the tower is written three times and must agree: `TowerDef::holds` in `indoors.rs`, `in_tower` in air.wesl, `_house` in `blender/lib/shade.py`.
- The lighthouse and the shell of the house come from `blender/station.py`, what is in the house from `blender/furnish.py`;
  the design is in `docs/house/`. Which room a place is in: `src/world/indoors.rs`, and `room_of` in air.wesl.
- Build new things from photographs in `reference/`, by our own hand: `docs/art.md`, `docs/things.md`. No more downloaded models.

Known blemishes are in `docs/blemishes.md`.
