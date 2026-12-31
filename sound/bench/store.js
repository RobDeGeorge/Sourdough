// The files: sounds, which go into git, and references, which never do (each has its owner, and only what is measured is used).
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { Core } from './web/engine.js';
import { fileName, neat } from './web/bench.js';
import { faults, neatSong } from './web/song.js';
import { recordingOf, waveOf } from './web/sample.js';
import { fromWav, toWav } from './web/wav.js';

export const HERE = import.meta.dirname ?? path.dirname(new URL(import.meta.url).pathname);
export const core = new Core(new WebAssembly.Module(fs.readFileSync(path.join(HERE, 'web/bench.wasm'))));

export class Store {
  constructor(dir = HERE) {
    this.sounds = path.join(dir, 'sounds'); this.references = path.join(dir, 'references'); this.exports = path.join(dir, 'exports'); this.tunes = path.join(dir, 'songs');
    fs.mkdirSync(this.sounds, { recursive: true });
    this.loaded = new Map();
  }
  #in(dir, name, end) {
    if (!/^[a-z0-9_]{1,48}$/.test(name)) throw new Error(`"${name}" is no name here: small letters, digits and _ only`);
    return path.join(dir, name + end);
  }
  #names(dir, end) { return fs.existsSync(dir) ? fs.readdirSync(dir).filter(f => f.endsWith(end)).map(f => f.slice(0, -end.length)).sort() : []; }
  /** All of them; one that is broken says so and spoils no other. */
  list() {
    return this.#names(this.sounds, '.json').map(file => {
      try { const { name, about = '', tags = [] } = this.read(file); return { file, name, about, tags }; }
      catch (e) { return { file, name: file, about: `broken: ${e.message}`, tags: ['broken'] }; }
    });
  }
  all() { return this.list().filter(s => !s.tags.includes('broken')).map(s => ({ file: s.file, sound: this.read(s.file) })); }
  /** All, but recordings without their data: a page fetches those of a sound when it is to play. `far` changes with the file. */
  light() {
    const old = this.lit ?? new Map(), now = this.lit = new Map();
    for (const file of this.#names(this.sounds, '.json')) {
      const { mtimeMs, size } = fs.statSync(path.join(this.sounds, file + '.json')), stamp = `${mtimeMs} ${size}`;
      let it = old.get(file);
      if (it?.stamp !== stamp) {
        it = { stamp };
        try { const sound = this.read(file), far = JSON.stringify(sound).includes('"samples"'), thin = s => ({ ...s, ...(s.samples && { samples: Object.fromEntries(Object.entries(s.samples).map(([n, all]) => [n, all.map(t => ({ ...t, data: '' }))])) }), ...(s.stack && { stack: s.stack.map(o => ({ ...o, ...(o.sound && { sound: thin(o.sound) }) })) }) }); const wave = far && waveOf(sound); it.entry = { file, sound: far ? thin(sound) : sound, ...(far && { far: stamp }), ...(wave && { wave }) }; } catch { /* broken: not shown */ }
      }
      now.set(file, it);
    }
    return [...now.values()].flatMap(i => i.entry ?? []);
  }
  read(file) {
    const at = this.#in(this.sounds, file, '.json');
    if (!fs.existsSync(at)) throw new Error(`there is no sound "${file}"`);
    const s = JSON.parse(fs.readFileSync(at, 'utf8'));
    core.check(s);
    return s;
  }
  write(file, sound) {
    const s = neat(core, sound), at = this.#in(this.sounds, file, '.json');
    core.check(s);
    // Written beside it and then moved, so that nobody ever reads half a file.
    fs.writeFileSync(at + '.new', dress(s));
    fs.renameSync(at + '.new', at);
    return at;
  }
  /** A recording for a track of a song. It stays out of git, whatever it is: `rec_` says so. */
  addRecording(audio, o) {
    const sound = recordingOf(audio, o), base = `rec_${fileName(o.name)}`.slice(0, 44); let file = base;
    for (let n = 2; this.has(file); n++) file = `${base}_${n}`;
    this.write(file, sound);
    return file;
  }
  /** Says anew how fast it goes, where it begins, or what it is. */
  changeRecording(file, { bpm, first, way }) {
    const s = this.read(file), t = s.samples?.[1]?.[0];
    if (!t?.bpm) throw new Error(`"${file}" is no recording`);
    if (bpm != null) { s.about = s.about?.replace(`${t.bpm} BPM`, `${bpm} BPM`); t.bpm = bpm; }
    if (first != null) s.knobs['1.from'] = first;
    if (way != null) s.knobs['1.way'] = way;
    this.write(file, s);
  }
  has(file) { return fs.existsSync(this.#in(this.sounds, file, '.json')); }
  /** Songs: notes for the sounds here. One that cannot be played is left out, and says why where the bench was started. */
  songs() {
    return this.#names(this.tunes, '.json').flatMap(file => {
      try {
        const song = JSON.parse(fs.readFileSync(path.join(this.tunes, file + '.json'), 'utf8')), wrong = faults(song, Object.fromEntries((song.tracks ?? []).map(t => [t.sound, this.has(t.sound)])));
        if (wrong) throw new Error(wrong);
        return [{ file, song }];
      } catch (e) { console.error(`song ${file}: ${e.message}`); return []; }
    });
  }
  hasSong(file) { return fs.existsSync(this.#in(this.tunes, file, '.json')); }
  writeSong(file, song) {
    const s = neatSong(song), at = this.#in(this.tunes, file, '.json'), wrong = faults(s, Object.fromEntries(s.tracks.map(t => [t.sound, this.has(t.sound)])));
    if (wrong) throw new Error(wrong);
    fs.mkdirSync(this.tunes, { recursive: true });
    fs.writeFileSync(at + '.new', dressSong(s));
    fs.renameSync(at + '.new', at);
    return at;
  }
  referenceNames() { return this.#names(this.references, '.wav'); }
  reference(name) {
    if (!this.loaded.has(name)) {
      const at = this.#in(this.references, name, '.wav');
      if (!fs.existsSync(at)) throw new Error(`there is no reference "${name}"; there are: ${this.referenceNames().join(', ') || 'none'}`);
      this.loaded.set(name, fromWav(fs.readFileSync(at)));
    }
    return this.loaded.get(name);
  }
  addReference(name, bytes) {
    const a = fromWav(bytes), file = fileName(name), most = 30 * a.rate;
    if (!a.left.length) throw new Error('there is no sound in it');
    const cut = { rate: a.rate, left: a.left.slice(0, most), right: a.right?.slice(0, most) };
    fs.mkdirSync(this.references, { recursive: true });
    fs.writeFileSync(this.#in(this.references, file, '.wav'), toWav(cut));
    this.loaded.set(file, cut);
    return file;
  }
  /** The same path if it lies in the references folder, wherever links in it lead. For when others than this computer can ask. */
  inReferences(at) {
    let real = null;
    try { real = fs.realpathSync(path.resolve(this.references, at)); } catch { /* not there: the same answer, so that nobody learns what is */ }
    if (!real || !real.startsWith(fs.realpathSync(this.references) + path.sep)) throw new Error('this bench is open to the network, so it only reads files that lie in its references folder');
    return real;
  }
  /** Any sound file, as WAV. */
  #wav(at, most) {
    if (!fs.existsSync(at)) throw new Error(`there is no file ${at}`);
    let bytes = fs.readFileSync(at);
    if (bytes.toString('latin1', 0, 4) !== 'RIFF') {
      try { bytes = execFileSync('ffmpeg', ['-v', 'error', '-i', path.resolve(at), '-t', String(most), '-f', 'wav', '-c:a', 'pcm_s16le', '-ar', '48000', '-'], { maxBuffer: 1 << 29, stdio: ['ignore', 'pipe', 'pipe'] }); }
      catch (e) { throw new Error(e.code === 'ENOENT' ? 'only WAV files can be read without ffmpeg' : `ffmpeg cannot read it: ${String(e.stderr ?? e.message).trim().slice(0, 200)}`); }
    }
    return bytes;
  }
  addReferenceFile(at, name) { return this.addReference(name || path.basename(at).replace(/\.[^.]*$/, ''), this.#wav(at, 30)); }
  recordingFile(at) { return fromWav(this.#wav(at, 601)); }
  writeWav(file, audio) {
    fs.mkdirSync(this.exports, { recursive: true });
    const at = this.#in(this.exports, file, '.wav');
    fs.writeFileSync(at, toWav(audio));
    return at;
  }
}

/** One track after the other, eight notes a line. */
export function dressSong({ tracks, ...rest }) {
  const lines = Object.entries(rest).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`);
  const all = tracks.map(({ notes, ...t }) => { const n = []; for (let i = 0; i < notes.length; i += 8) n.push('      ' + notes.slice(i, i + 8).map(x => JSON.stringify(x)).join(', ')); return `    ${JSON.stringify(t).slice(0, -1)},"notes":[${n.length ? `\n${n.join(',\n')}\n    ` : ''}]}`; });
  const text = `{\n${lines.join('\n')}\n  "tracks": [\n${all.join(',\n')}\n  ]\n}\n`;
  JSON.parse(text);
  return text;
}

/** One knob or route a line: easy to read, and to compare in git. */
export function dress(s) {
  const one = o => JSON.stringify(o).replace(/":/g, '": ').replace(/,"/g, ', "').replace(/^\{/, '{ ').replace(/\}$/, ' }');
  const lines = Object.entries(s).map(([k, v]) => {
    if (k === 'knobs') return `  "knobs": {\n${Object.entries(v).map(([i, x]) => `    ${JSON.stringify(i)}: ${JSON.stringify(x)}`).join(',\n')}\n  }`;
    if (k === 'samples') return `  "samples": {\n${Object.entries(v).map(([n, all]) => `    ${JSON.stringify(n)}: [\n${all.map(t => '      ' + one(t)).join(',\n')}\n    ]`).join(',\n')}\n  }`;
    if (k === 'routes' || k === 'inputs') return `  "${k}": [\n${v.map(r => '    ' + one(r)).join(',\n')}\n  ]`;
    if (k === 'stack') return `  "stack": [\n${v.map(({ sound, ...o }) => `    { ${Object.entries(o).map(([i, x]) => `${JSON.stringify(i)}: ${JSON.stringify(x)}, `).join('')}"sound": ${dress(sound).trim().replace(/\n/g, '\n    ')} }`).join(',\n')}\n  ]`;
    return `  ${JSON.stringify(k)}: ${JSON.stringify(v)}`;
  });
  const text = `{\n${lines.join(',\n')}\n}\n`;
  JSON.parse(text);
  return text;
}
