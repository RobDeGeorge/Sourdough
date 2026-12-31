// What an agent can do at the bench, over MCP. It cannot hear, so everything that makes a sound answers with measurements and a picture.
import { render } from './web/engine.js';
import { compare, measure, printOf } from './web/measure.js';
import { said, takeOf } from './web/sample.js';
import { match, worth } from './web/match.js';
import { fileName, piled } from './web/bench.js';
import { KINDS as LUCK, invent } from './web/random.js';
import { tempoOf } from './web/tempo.js';
import { drawing } from './png.js';
import { heard } from './songs.js';
import { core } from './store.js';

export const INSTRUCTIONS = `The sound bench of the Sourdough game engine: a synthesizer that you and the owner turn the knobs of together. The owner has the same bench open in a browser and sees and hears every change; what they turn, you see with look_at_bench.

How a sound is built: up to 6 layers, mixed. Each layer has a source (N.kind: tone, noise, fm, struck, sparks, print, wave, plaits, sample; wave glides through a table (N.table, N.place) and warps it (N.warp, N.warp_by) with up to 16 voices (N.voices, N.detune, N.fan, N.spread): route something to N.place, and use the ladder filter with some N.heat; tone and wave wander out of tune by themselves with N.drift, and glide slides from note to note, as old synthesizers do; plaits has 24 engines of its own, chosen with N.engine and shaped with N.harmonics, N.timbre and N.morph), a note with a bend, a shape in time (attack, stay, decay, sustain, release), a filter that can slide, and grit (drive, ring mod, pipe). The whole then goes through eq, crush, swirl, phaser, chorus, echo, depth, room, bands (a compressor on three bands) and out. Up to 8 other whole sounds can lie on top of it, each with its own layers and effects: stack_sounds; on a sound that goes on they can come again and again by chance, from all round, which is how an ambience is made. Knobs are called "3.cutoff" or "room.size"; list_knobs explains them.
Routes let something move a knob by itself: lfo1-3 (draw_wobble gives them any shape), env1 and env2 (attack, decay, sustain, release), sweep (once per play), chance (different at each play), touch (how hard it is played, 0 to 1: open a filter with it), or an input. Inputs are what the game turns while it plays (power, charge, speed), 0 to 1. "by" is a share of the knob's whole turn.

Songs are notes for saved sounds: list_songs, read_song, save_song, listen_to_song. A step is a sixteenth, 16 to a bar; a note is [step, semitones from the sound's own note, loudness 0 to 1, steps it lasts, {knobs}]. A track with "ducks": {"long": 0.15} makes those with "under" 0 to 1 give way. For the game a song can have moods: "moods": [{"name": "danger", "at": 0, "rise": 2}], and a track "moods": {"danger": [0.3, 0.6]} is silent under 0.3 and all there from 0.6; [0.6, 0.3] leaves instead. All tracks run on in time, so whatever comes in is on the beat. "round": true runs the end into the beginning. Check each mood with listen_to_song.

Whole recordings (a voice, a loop, a song) go into songs: add_recording makes one follow a song's tempo at its own pitch. N.stretch makes any recorded take longer or shorter, for ambiences up to ten times.

How to work: start from the nearest sound there is (list_sounds, open_sound) or new_sound; change a few knobs at a time with turn_knobs; listen after each step and read the picture; play_for_owner when it is worth their ear, and ask what they think. You cannot hear: never say that something sounds good, say what you measured and let them judge. Save when they like it. Anything can be undone.

Rules of thumb. One-shots (loops "no"): give each layer sustain 0 and let decay set its length. Engines, beams, hums: loops "yes", sustain 1, with inputs and routes.
- Laser: fm or saw, bend -36 to -48 in 0.1-0.3 s, a click of bright noise (decay 0.05), a low thump.
- Thruster: dark noise through a low filter and a pipe, a band of brighter noise, a quiet detuned saw, lfo "wander" on the levels; the throttle opens levels and cutoffs.
- Portal: a round tone bending 12-19 semitones, noise through a sliding band filter with q 3-6, swirl, room.
- Ambience: a bed that goes on (loops "yes"; slow lfo "wander" on levels and cutoffs, much spread, depth and room), and one-shots saved on their own stacked on it with every 3-30 s, loose 0.6-1, roam 0.5-1, each quieter than you think. Give them vary_pitch and vary_level. Listen with held 20-40.
- Impact: struck (material 2 is metal), a tone bending down 20 in 0.1 s, a burst of noise, sparks for debris.
- Small? bands.mix 0.3-0.7 makes it huge; chorus.mix 0.2-0.5 wide.
- Flat? depth.mix 0.3-0.6 puts space round it, depth.weight body under it; spread layers, and let something drift.
- A layer each for low, middle and high; if all sit in one place it is mud. Vary pitch 0.5-2 and level 1-2 so that it never repeats exactly.
Things from the real world come out best from a reference: add_reference, compare_with_reference, then tune_to_reference and shape_from_reference. A reference is only measured. It is never played in the game, and its licence should allow even that: the owner wants free (CC0 or public domain) ones.`;

const obj = (properties, required = []) => ({ type: 'object', properties, required, additionalProperties: false });
const str = d => ({ type: 'string', description: d }), num = d => ({ type: 'number', description: d }), yes = d => ({ type: 'boolean', description: d });
const INPUTS = { type: 'object', description: 'Where the sound\'s inputs stand, 0 to 1, such as {"power": 0.8}', additionalProperties: { type: 'number' } };
const KNOBS = { type: 'object', description: 'Knob to value: {"1.pitch": 440, "2.kind": "noise", "room.size": 0.7}. null puts a knob back as at first.', additionalProperties: { type: ['number', 'string', 'null'] } };
const WHY = str('What this is for, in a few plain words; the owner reads it');

const text = v => ({ type: 'text', text: typeof v === 'string' ? v : JSON.stringify(v, null, 1) });
const image = (...m) => ({ type: 'image', mimeType: 'image/png', data: drawing(m).toString('base64') });
const brief = ({ env, picture, begins, ...m }) => ({ ...m, parts_db: m.parts, parts: undefined });

export function tools({ bench, store, tell, pages, near = false }) {
  const WHO = 'Claude';
  const hear = (o = {}, sound = bench.sound) => {
    for (const n of Object.keys(o.inputs ?? {})) if (!(sound.inputs ?? []).some(i => i.name === n)) throw new Error(`this sound has no input "${n}"; it has: ${(sound.inputs ?? []).map(i => i.name).join(', ') || 'none'}`);
    return render(core, sound, { inputs: o.inputs, semitones: o.semitones ?? 0, held: Math.min(60, Math.max(0.05, o.held ?? 2.5)), longest: Math.max(12, Math.min(60, o.held ?? 0) + 12) });
  };
  const report = (o, title) => { const a = hear(o), m = measure(a); return [text({ ...(title && { done: title }), sound: bench.sound.name, heard: brief(m) }), image(m)]; };
  const stay = () => { if (bench.state().changed && bench.file == null && Object.keys(bench.sound.knobs).length) return ' What was on the bench before was not saved: undo brings it back.'; return bench.state().changed ? ` "${bench.sound.name}" had changes that were not saved: undo brings them back.` : ''; };

  const song = file => { const s = store.songs().find(s => s.file === file); if (!s) throw new Error(`there is no song "${file}"`); return s.song; };

  return {
    look_at_bench: [obj({}), 'What is on the bench now: the whole sound, whether it is saved, and what was changed lately and by whom.', () => {
      const { log, takes, ...s } = bench.state();
      const sound = { ...said(s.sound), prints: s.sound.prints && Object.fromEntries(Object.entries(s.sound.prints).map(([n, p]) => [n, `measured from "${p.from}", ${(p.rows.length * p.hop).toFixed(2)} s`])) };
      return [text({ ...s, sound, takes_kept: Object.keys(takes), pages_open: pages(), lately: log.slice(-12).map(l => `${l.who}: ${l.what}`) })];
    }, true],
    list_knobs: [obj({ group: str('Only one group: play, lfo1, env1, sweep, eq, crush, swirl, phaser, chorus, echo, depth, room, bands, out; or of a layer: source, mix, pitch, shape, filter, grit'), kind: str('Only what a layer of this kind has: tone, noise, fm, struck, sparks, print, plaits, wave') }), 'Every knob: its least, most and first value, unit and what it does. Layer knobs are used with their layer\'s number in front: "2.cutoff".', ({ group, kind }) => {
      const pick = l => l.filter(k => (!group || k.group === group) && (!kind || !k.for || k.for.includes(kind))).map(k => `${k.id}: ${k.choices ? k.choices.join('|') : `${k.min}..${k.max}${k.unit && ' ' + k.unit}`} (${k.choices ? k.choices[k.default] : k.default})${k.for ? ` [${k.for.join(', ')}]` : ''} ${k.help}`).join('\n');
      return [text(`OF A LAYER (1. to 6.)\n${pick(core.list.layer)}\n\nOF THE WHOLE SOUND\n${kind ? '' : pick(core.list.whole)}\n\nWhat can move a knob: ${core.list.sources.join(', ')}, and the sound's own inputs.`)];
    }, true],
    list_sounds: [obj({}), 'All saved sounds, with what each is.', () => [text(store.list())], true],
    open_sound: [obj({ file: str('From list_sounds') }, ['file']), 'Puts a saved sound on the bench.', ({ file }) => { const note = stay(); bench.open(store.read(file), file, WHO); return [text(`On the bench: ${bench.sound.name}.${note}`), text(said(bench.sound))]; }],
    new_sound: [obj({ name: str('What it is called'), about: str('What it is, in a sentence'), loops: yes('Goes on until stopped: engines, hums'), knobs: KNOBS, routes: { type: 'array', items: { type: 'object' } }, inputs: { type: 'array', items: { type: 'object' } }, tags: { type: 'array', items: { type: 'string' } } }, ['name']), 'Begins a new sound, empty or with everything given at once. See turn_knobs, set_routes and set_inputs for the forms.', o => {
      const note = stay();
      bench.open({ name: o.name, about: o.about, tags: o.tags, inputs: o.inputs, routes: o.routes, knobs: { ...o.knobs, ...(o.loops && { loops: 'yes' }) } }, null, WHO);
      return Object.keys(bench.sound.knobs).some(k => k.endsWith('.kind')) ? [text(`Begun.${note}`), ...report({})] : [text(`Begun, and empty: turn "1.kind" to something first.${note}`)];
    }],
    turn_knobs: [obj({ knobs: KNOBS, why: WHY }, ['knobs']), 'Turns one or more knobs, then listens. All or nothing: a wrong name or value changes nothing and says why.', ({ knobs, why }) => { bench.knobs(knobs, WHO, why); return report({}, 'turned'); }],
    set_routes: [obj({ routes: { type: 'array', description: 'All routes of the sound: this list takes the place of the old one', items: obj({ from: str('lfo1, lfo2, lfo3, sweep, env1, env2, chance, touch or an input'), to: str('A knob, such as "1.cutoff"'), by: num('-1 to 1, a share of its whole turn') }, ['from', 'to', 'by']) }, why: WHY }, ['routes']), 'Says what moves which knob by itself.', ({ routes, why }) => { bench.routes(routes, WHO, why); return report({}, 'routed'); }],
    draw_wobble: [obj({ wobble: { type: 'string', enum: ['lfo1', 'lfo2', 'lfo3'] }, points: { type: 'array', description: '2 to 32 points [when, how high], from left to right: when 0 to 1, how high -1 to 1. Two at the same time make a jump', items: { type: 'array', items: { type: 'number' } } }, smooth: yes('Rounded between the points'), once: yes('Runs once a play and stays where it ended, instead of round and round'), why: WHY }, ['wobble', 'points']), 'Draws the shape of a wobble by hand. How fast it goes is its rate; what it moves, set_routes says.', ({ wobble, points, smooth, once, why }) => {
      const knobs = { [`${wobble}.shape`]: smooth ? 'drawn smooth' : 'drawn', ...(once != null && { [`${wobble}.once`]: once ? 'once' : 'round' }) };
      bench.whole({ ...bench.sound, knobs: { ...bench.sound.knobs, ...knobs }, curves: { ...bench.sound.curves, [wobble]: points } }, WHO, why ?? `drew ${wobble}`); return report({}, 'drawn');
    }],
    set_inputs: [obj({ inputs: { type: 'array', description: 'All inputs, at most 4', items: obj({ name: str('Such as power'), at: num('Where it stands at first, 0 to 1'), about: str('What the game does with it') }, ['name']) } }, ['inputs']), 'Says what the game can turn while the sound plays. An input does nothing until a route uses it.', ({ inputs }) => { bench.inputs(inputs, WHO); return [text(`Inputs: ${inputs.map(i => i.name).join(', ') || 'none'}`)]; }],
    stack_sounds: [obj({ sounds: { type: 'array', description: 'All that lies on top, at most 8: this list takes the place of the old one; an empty one takes all away', items: obj({ file: str('From list_sounds'), level: num('In dB, -60 to 12; 0 if not said'), pitch: num('In semitones, -48 to 48'), delay: num('Seconds later that it begins, 0 to 10'), every: num('Comes again about so many seconds apart, for as long as the sound under it goes on (it must loop); 0 to 120, 0 is only once'), loose: num('How much chance there is in when and how loud, 0 to 1'), roam: num('How far to the left or right it may turn up, 0 to 1'), when: str('Name of an input: it plays not at the start but each time that input is switched on (goes over a half), as a boost on an engine; one that loops lasts as long as it is on. Not together with every') }, ['file']) }, why: WHY }, ['sounds']), 'Lays other saved sounds, whole and with their own effects, on top of the one on the bench: a clang and a hiss on a shot, a hum under an engine. They are copied in, so a later change to their files does not change this sound; call it again to take them anew. Inputs of the same name move together.', ({ sounds, why }) => {
      bench.stack(sounds.flatMap(({ file, ...o }) => { if (file === bench.file) throw new Error('a sound cannot lie on itself'); return piled(file, store.read(file), o); }), WHO, why); return report({}, 'stacked');
    }],
    listen: [obj({ inputs: INPUTS, semitones: num('Played higher or lower'), held: num('Seconds that a sound that goes on is held; 2.5 if not said, at most 60') }), 'Works the sound out and measures it: length, attack, loudness, note, how much lies in each part of hearing, and a picture (time to the right, low notes at the foot, loudness beneath). The bench does not change.', o => report(o), true],
    play_for_owner: [obj({ inputs: INPUTS, held: num('Seconds') }), 'Plays it aloud in the owner\'s browser, if the bench is open there. They must have clicked in the page once.', ({ inputs, held }) => { const n = pages(); if (n) tell({ type: 'play', inputs, held: Math.min(10, held ?? 2.5) }); return [text(n ? `Playing in ${n} page${n > 1 ? 's' : ''}.` : 'The bench is not open in any browser, so nobody heard it.')]; }],
    undo: [obj({ steps: num('How many; 1 if not said') }), 'Goes back.', ({ steps = 1 }) => { for (let i = 0; i < Math.min(50, steps); i++) bench.undo(WHO); return report({}, 'gone back'); }],
    take: [obj({ slot: { type: 'string', enum: ['A', 'B', 'C', 'D'] }, how: { type: 'string', enum: ['keep', 'back'] } }, ['slot', 'how']), 'Keeps the sound as it is now as take A to D, or goes back to one: for trying two ways and letting the owner choose.', ({ slot, how }) => { bench.take(slot, how, WHO); return [text(how === 'keep' ? `Kept as ${slot}.` : `Back to ${slot}.`)]; }],
    invent_sound: [obj({ kind: { type: 'string', enum: Object.keys(LUCK), description: 'anything if not said' } }), 'Invents a whole new sound of a kind by chance, as the Random button does. A place to begin from; undo brings back what was there.', ({ kind }) => { bench.open(invent(core, kind), null, WHO); return report({}, 'invented'); }],
    shake: [obj({ much: num('0.05 a cousin, 0.5 a stranger; 0.2 if not said') }), 'Turns everything in use a little, by chance.', ({ much = 0.2 }) => { bench.shake(Math.min(1, Math.max(0.01, much)), WHO); return [text(bench.sound.knobs), ...report({})]; }],
    save_sound: [obj({ file: str('File name, small letters and _; made from the sound\'s name if not said'), over: yes('Yes to write over another sound of that name') }), 'Saves what is on the bench to sound/bench/sounds, where the game\'s own files are.', ({ file, over }) => {
      file = file || bench.file || fileName(bench.sound.name);
      if (store.has(file) && file !== bench.file && !over) throw new Error(`there is a sound "${file}" already: choose another name, or say over`);
      const at = store.write(file, bench.sound); bench.kept(file, WHO); return [text(`Saved: ${at}`)];
    }],
    export_wav: [obj({ inputs: INPUTS, held: num('Seconds') }), 'Writes it as a WAV file, for a place that cannot run the synthesizer.', o => [text(`Written: ${store.writeWav(bench.file || fileName(bench.sound.name), hear(o))}`)]],
    add_reference: [obj({ path: str('A sound file on this computer: WAV, or anything ffmpeg reads'), name: str('What to call it') }, ['path']), 'Takes a recording to measure against (its first 30 s). It stays on this computer, outside git, and is never part of a sound. If the bench is open to the network, only files that lie in its references folder already.', ({ path, name }) => { const n = store.addReferenceFile(near ? path : store.inReferences(path), name), m = measure(store.reference(n)); tell({ type: 'references' }); return [text({ reference: n, heard: brief(m) }), image(m)]; }],
    list_references: [obj({}), 'The recordings there are to measure against.', () => [text(store.referenceNames())], true],
    compare_with_reference: [obj({ reference: str('From list_references'), inputs: INPUTS, held: num('Seconds') }, ['reference']), 'Lays the sound beside a reference: a score (100 is the same; over 75 is close), what is different in words, and both pictures (A is ours, B the reference).', ({ reference, ...o }) => { const a = hear(o), b = store.reference(reference); return [text(compare(a, b)), image(measure(a), measure(b))]; }, true],
    tune_to_reference: [obj({ reference: str('From list_references'), knobs: { type: 'array', items: { type: 'string' }, description: 'Which to turn; if not said, all that matter in the layers in use' }, seconds: num('How long to try, 5 to 45; 20 if not said') }, ['reference']), 'Turns knobs by itself, hundreds of tries, until the sound is as near the reference as those knobs can bring it. Set up fitting layers first: it turns knobs, it does not choose sources. One step of undo takes it back.', async ({ reference, knobs, seconds = 20 }) => {
      const before = JSON.stringify(bench.sound);
      const r = await match(core, bench.sound, store.reference(reference), { knobs, seconds: Math.min(45, Math.max(2, seconds)), told: p => { tell({ type: 'tuning', ...p }); } });
      tell({ type: 'tuning', over: true });
      if (JSON.stringify(bench.sound) !== before) throw new Error('somebody changed the sound while it was being tuned, so nothing was turned. Look, and try again');
      if (r.after <= r.before) return [text(`No better than before (${r.before}) after ${r.tries} tries. Try other layers, or other knobs.`)];
      bench.knobs(r.knobs, WHO, `tuned to "${reference}": ${r.before} → ${r.after}`);
      const a = hear(), b = store.reference(reference);
      return [text({ score_before: r.before, score_after: r.after, tries: r.tries, turned: r.knobs, still: compare(a, b).say }), image(measure(a), measure(b))];
    }],
    shape_from_reference: [obj({ reference: str('From list_references'), layer: num('1 to 6; what is there is replaced') }, ['reference', 'layer']), 'Makes a layer "print": fresh noise shaped like the reference, 32 strips of it moment by moment. Best for what is noisy (air, fire, scrapes, debris); notes in it come out as breath, so add them with a tone, fm or struck layer.', ({ reference, layer }) => {
      if (!(Number.isInteger(layer) && layer >= 1 && layer <= 6)) throw new Error('a layer is 1 to 6');
      const b = store.reference(reference);
      bench.print(layer, printOf(b, core.list.bands, { from: reference }), WHO);
      const a = hear(); return [text(compare(a, b)), image(measure(a), measure(b))];
    }],
    sample_from_reference: [obj({ reference: str('From list_references'), layer: num('1 to 6'), licence: str('By what right it may be used: "CC0", "own recording". What nobody gave leave for is "study only", and such a sound stays out of the repository'), note: num('How many semitones over the sound\'s own note it was played; first 0'), more: yes('Beside the takes that are there: other notes, or more of the same for turns') }, ['reference', 'layer', 'licence']), 'Makes a layer "sample": it plays the recording itself, higher or lower with the note. For what synthesis does not reach: real drums, plucked strings, voices.', ({ reference, layer, licence, note = 0, more }) => {
      if (!(Number.isInteger(layer) && layer >= 1 && layer <= 6)) throw new Error('a layer is 1 to 6');
      bench.sample(layer, [takeOf(store.reference(reference), { from: reference, licence, note })], WHO, more);
      const a = hear(); return [text(brief(measure(a))), image(measure(a))];
    }],
    add_recording: [obj({ path: str('A sound file on this computer, at most ten minutes: WAV, or anything ffmpeg reads'), name: str('What to call it'), bpm: num('How fast it goes, beats a minute. If not said it is guessed, and the answer says how sure that is; a voice alone is often guessed wrong'), first: num('Where its first beat lies, in seconds; guessed if not said'), way: { type: 'string', enum: ['voice', 'drums', 'music'], description: 'voice: one voice or single notes; drums; music: chords, or a whole mix' } }, ['path', 'way']), 'Makes a sound out of a whole recording, for a track of a song, where it follows the song\'s tempo and keeps its pitch. Use it in a song with one long note, [step, 0, 1, steps it lasts, {"1.from": seconds}]; "1.from" is where in the recording that note begins, so several notes can play different parts of it. It stays on this computer, outside git. If the bench is open to the network, only files that lie in its references folder.', ({ path, name, bpm, first, way }) => {
      const a = store.recordingFile(near ? path : store.inReferences(path)), g = tempoOf(a), file = store.addRecording(a, { name: name || path.split(/[\\/]/).pop().replace(/\.[^.]*$/, ''), bpm: bpm ?? g.bpm, first: first ?? (bpm == null || Math.abs(bpm - g.bpm) < 0.1 ? g.first : 0), way });
      tell({ type: 'sounds' });
      return [text({ file, seconds: +(a.left.length / a.rate).toFixed(2), guessed: g, used: { bpm: bpm ?? g.bpm } })];
    }],
    list_songs: [obj({}), 'All songs, with what each is, its moods and its sounds.', () => [text(store.songs().map(({ file, song: s }) => ({ file, name: s.name, about: s.about, bpm: s.bpm, bars: s.bars, ...(s.moods && { moods: s.moods.map(m => m.name) }), sounds: s.tracks.map(t => t.sound) })))], true],
    read_song: [obj({ file: str('From list_songs') }, ['file']), 'A whole song, notes and all.', ({ file }) => [text(JSON.stringify(song(file)))], true],
    save_song: [obj({ song: { type: 'object', description: 'name, about, bpm, bars, tracks: [{sound, level (dB), under, ducks, moods, notes}], and if need be push, ride [[bar, how loud]], polish [lows, highs] in dB, round, moods' }, file: str('File name, small letters and _; made from the name if not said'), over: yes('Yes to write over another song of that name') }, ['song']), 'Writes a song to sound/bench/songs. The owner sees it in the list at once and can open it in Score.', ({ song: s, file, over }) => {
      file = file || fileName(s.name ?? '');
      if (!Array.isArray(s.tracks) || !s.tracks.every(t => Array.isArray(t?.notes))) throw new Error('a song has tracks, and each of them notes');
      if (store.hasSong(file) && !over) throw new Error(`there is a song "${file}" already: choose another name, or say over`);
      const at = store.writeSong(file, s); tell({ type: 'songs' }); return [text(`Saved: ${at}`)];
    }],
    listen_to_song: [obj({ file: str('From list_songs'), story: { type: 'array', description: 'How moods are turned while it plays: [[bar, {"danger": 0.8}], ...]; bars count from 0', items: { type: 'array' } }, from: num('First bar, from 0'), to: num('Up to this bar'), wav: yes('Writes a WAV file too') }, ['file']), 'Works a song out and measures it, four bars at a time: loudness, lows, highs, and the peak of every track, loudest first. A track that is missing there is not heard.', ({ file, story, from = 0, to, wav }) => {
      const s = song(file), first = Math.max(0, Math.min(s.bars - 1, Math.floor(from)));
      const { parts, ...a } = heard(core, s, Object.fromEntries(s.tracks.map(t => [t.sound, store.read(t.sound)])), { story: story ?? [], from: first, to: Math.max(first + 1, Math.floor(to ?? s.bars)), keep: !!wav });
      return [text({ song: s.name, parts, ...(wav && { written: store.writeWav(file, a) }) })];
    }],
    which_knobs_matter: [obj({}), 'The knobs that do something in this sound as it is, and where they stand.', () => [text(Object.fromEntries(worth(core, bench.sound).map(id => [id, core.value(bench.sound, id)])))], true],
  };
}

const VERSIONS = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
/** Answers one JSON-RPC message, or gives null where none is due. */
export async function answer(all, m) {
  const ok = result => ({ jsonrpc: '2.0', id: m.id, result }), no = (code, message) => ({ jsonrpc: '2.0', id: m?.id ?? null, error: { code, message } });
  if (!m || typeof m !== 'object' || m.jsonrpc !== '2.0' || typeof m.method !== 'string') return no(-32600, 'not a JSON-RPC message');
  if (m.id === undefined) return null;
  switch (m.method) {
    case 'initialize': return ok({ protocolVersion: VERSIONS.includes(m.params?.protocolVersion) ? m.params.protocolVersion : VERSIONS[0], capabilities: { tools: {} }, serverInfo: { name: 'sound-bench', version: '0.1.0' }, instructions: INSTRUCTIONS });
    case 'ping': return ok({});
    case 'tools/list': return ok({ tools: Object.entries(all).map(([name, [inputSchema, description, , readOnlyHint = false]]) => ({ name, description, inputSchema, annotations: { readOnlyHint, destructiveHint: false, openWorldHint: false } })) });
    case 'tools/call': {
      const tool = Object.hasOwn(all, m.params?.name) && all[m.params.name];
      if (!tool) return no(-32602, `there is no tool "${m.params?.name}"`);
      const o = m.params.arguments ?? {}, { properties, required } = tool[0];
      try {
        for (const k of required) if (o[k] == null) throw new Error(`"${k}" is missing`);
        for (const [k, v] of Object.entries(o)) {
          if (!properties[k]) throw new Error(`"${k}" is not known here; there are: ${Object.keys(properties).join(', ') || 'none'}`);
          const t = properties[k].type, is = Array.isArray(v) ? 'array' : typeof v;
          if (t && t !== is) throw new Error(`"${k}" should be ${t}, not ${is}`);
        }
        return ok({ content: await tool[2](o) });
      } catch (e) { return ok({ content: [text(`Not done: ${e.message}`)], isError: true }); }
    }
    default: return no(-32601, `${m.method} is not known here`);
  }
}
