# Studying a record

How to build a record's sounds again from nothing, and learn from it. No piece of a record ends up in a sound that is in git: there it is measured, never copied in.
Needs `ffmpeg`, and Python with numpy, scipy and matplotlib. `W` is a work folder outside the repository.

1. `python3 study/listen.py scan <folder>`: which songs keep time like a machine and repeat exactly. Those can be read; take one from the top.
2. `python3 study/listen.py open <song> W`: tempo, first beat, and how full every strip is, bar by bar. If its first beat is off, give it: `open <song> W 102 0.0147`.
3. `python3 study/listen.py fold W <from> <to> <loop> out.png` and `notes W ...`: repeats laid over one another, so that the voice sinks away and the notes stay.
4. `python3 study/listen.py hit W kick 4,12 .4 1-7,16-23`: one drum from many places. It says how many agree. Few do? Then another part rings there: choose other bars.
5. `node study/drum.mjs W kick <file> "<name>" "<song>" [clean from Hz]`: builds that drum from the parts such a drum has.
6. Build the tuned instruments by hand from their partials, and write a sheet: `export default { file, name, about, bpm, bars, tracks, parts, side }`.
   A track is `{ sound, notes, probe: { bars, step, long, strip }, trim }`, with `hit: true` in place of `long` for a drum; the probe is a moment and a strip where that part stands alone in the record.
7. `node study/remake.mjs W sheet.mjs`: sets every level by its probe, scores each section, says strip by strip where it is off, writes the song and `W/side.wav`.
8. `python3 study/still.py W hook:26:42`: the same without the voice.

Nearer still, for this machine only:

9. `split.py W` takes the record apart into drums, bass, guitar, voice and the rest with [Demucs](https://github.com/adefossez/demucs) (MIT). It runs here and sends nothing anywhere;
   it wants a Python with `demucs`, `scipy` and a graphics card. From then on `remake.mjs` scores against the record without its voice.
10. `node study/cut.mjs W cuts.mjs` cuts hits and notes out of those parts into sounds of the kind `sample`. They belong to whoever made the record: only `private_*`, never in git or in a game.
    `python3 study/words.py W drums 0 111 16` picks the few bars that stand in best for all others. What never repeats, such as a long pad, needs a cut for every bar.

All in one go, once `open` and `split.py` are done:

11. `python3 study/digest.py W` puts the tempo and the first beat right by the drums alone (a tempo 0.03 % off is 60 ms at the end of a song), says key, chords, drum pattern and sections, and keeps
    only the bars that are needed to say all of it. `node study/digest.mjs W <file> "<name>"` makes a song of them, `private_<file>`: voice, drums, bass and the rest as tracks that follow the BPM and can be cut up in
    Score, and a kit of the record's own hits for the keys. `python3 study/beside.py W` says how near it is: about 2 dB off per strip and bar is usual. Up to 90 MB a song.

What went wrong before, and is now built in or worth remembering:

- **Never let a search turn every knob.** It copied a riff that rang under a snare as a rising chirp, and hid a hiss of two seconds behind a kick, at 85 points of 100. `drum.mjs` only has the parts a drum has.
- **What nobody checks, drifts.** A part that sounds only in a strip not looked at is left out.
- **Line hits up in their own strip**, against the one most others agree with, not simply the first. Trust the quieter third: whatever else plays can only add.
- **Narrow strips in the low end.** One of 30 to 100 Hz cannot tell a kick that lands on 60 Hz from one on 82.
- **Look at what stops.** The drums falling silent for a bar before a hook matter more than any sound.
- **Hiss earns points, and must not be played.** A record's highs between the hits are voices and rooms. A bed of noise that fills them scores better and sounds like a fault. Leave the gaps clean.
- **Every track needs a level that was measured.** Two pads nobody had set played 11 dB too loud. `remake.mjs` now refuses that; a second voice of the same part says `like: 'id'`, and the first has that `id`.
- **Tune to the band, not to the record.** Samples on a record sit 10 to 30 cents apart. One part moved to where the record has it is out of tune with all the others.
- **Two voices a hair apart cancel.** On a plain tone that makes some notes 12 dB weaker than others. Look at the loudness of every note.
- **Look at one hit before naming it.** "A hand drum" was a tone diving from 3 kHz to 165 Hz in a twentieth of a second. Averaged over long windows that looks like three fixed tones and some noise, and no tuning of those will ever sound right. Draw single hits with short windows first.
- **Compare how a drum dies**, strip by strip and every 15 ms: held for a moment, or falling at once. Pure tones alone beep.
- **Ask a drum where it strikes** (`hit: true` in its probe). Over a whole beat one measures what plays around it.
- The score is lower wherever somebody sings, as the remake has no voice.

Sheets are somebody else's music: they are named `private_*` and kept out of the repository, as are the songs made from them and the instruments built for them. The tools are shared, what was studied is not.
