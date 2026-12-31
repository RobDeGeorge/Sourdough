// Where the sound lies: at the bench's server, together with the agents, or, where there is none, in this browser alone.
import { Bench, fileName } from './bench.js';
import { neatSong } from './song.js';
import { match } from './match.js';
import { recordingOf, waveOf } from './sample.js';
import { fromWav, toWav } from './wav.js';

const page = Math.random().toString(36).slice(2);

class Shared {
  shared = true;
  constructor(told) {
    const events = new EventSource('api/events');
    events.onmessage = e => { const m = JSON.parse(e.data); if (m.type === 'state') m.mine = m.by === page; told(m); };
    events.onopen = () => told({ type: 'link', on: true });
    events.onerror = () => told({ type: 'link', on: false });
  }
  async do(o) {
    const r = await fetch('api/do', { method: 'POST', body: JSON.stringify({ ...o, page }) }), a = await r.json();
    if (!r.ok) throw Object.assign(new Error(a.error), a);
    return a;
  }
  #near = new Map();
  /** Recordings come without their data at first (`far`); what has been fetched stays as long as its file does. */
  async sounds() { return (await (await fetch('api/sounds')).json()).map(s => { const had = this.#near.get(s.file); return s.far && had?.stamp === s.far ? { file: s.file, sound: had.sound, wave: s.wave } : s; }); }
  /** Makes these entries of the list whole, before they are played. */
  async whole(entries) {
    await Promise.all(entries.filter(s => s?.far).map(async s => {
      const stamp = s.far, r = await fetch(`api/sound/${encodeURIComponent(s.file)}`), sound = await r.json();
      if (!r.ok) throw new Error(sound.error);
      this.#near.set(s.file, { stamp, sound }); s.sound = sound; delete s.far;
    }));
  }
  async songs() { return (await fetch('songs.json')).json(); }
  async references() { return (await fetch('api/references')).json(); }
  async reference(name) { return fromWav(new Uint8Array(await (await fetch(`api/reference/${name}`)).arrayBuffer())); }
  async addReference(name, audio) {
    const r = await fetch(`api/reference?name=${encodeURIComponent(name)}`, { method: 'POST', body: toWav(audio) }), a = await r.json();
    if (!r.ok) throw new Error(a.error);
    return a.name;
  }
  /** A recording for a song: new, with `audio`, or one that is there, by its `file`. */
  async recording({ audio, ...o }) {
    const r = await fetch(`api/recording?${new URLSearchParams(Object.entries(o).filter(([, v]) => v != null))}`, { method: 'POST', body: audio ? toWav(audio) : '' }), a = await r.json();
    if (!r.ok) throw new Error(a.error);
    return a.file;
  }
}

class Alone {
  shared = false;
  constructor(core, shipped, told) {
    this.core = core; this.shipped = shipped; this.told = told; this.kept = {}; this.refs = new Map();
    let on = null;
    try { this.kept = JSON.parse(localStorage.getItem('sound-bench.kept')) ?? {}; on = JSON.parse(localStorage.getItem('sound-bench.on')); } catch { /* a browser that keeps nothing */ }
    try { this.bench = new Bench(core, on.sound, on.file); } catch { const s = shipped.find(s => s.file === 'thruster') ?? shipped[0]; this.bench = new Bench(core, s.sound, s.file); }
    this.bench.heard = () => { this.#keep(); told({ type: 'state', state: this.bench.state(), mine: this.own }); };
    queueMicrotask(() => told({ type: 'state', state: this.bench.state() }));
  }
  #keep() { try { localStorage.setItem('sound-bench.on', JSON.stringify({ sound: this.bench.sound, file: this.bench.file })); localStorage.setItem('sound-bench.kept', JSON.stringify(this.kept)); } catch { /* then only for now */ } }
  async sounds() { const mine = Object.entries(this.kept).map(([file, sound]) => ({ file, sound, own: true, wave: waveOf(sound) })); return [...mine, ...this.shipped.filter(s => !this.kept[s.file])]; }
  async do(o) {
    const { bench } = this;
    this.own = true;
    try {
      if (o.act === 'open') bench.open((await this.sounds()).find(s => s.file === o.file).sound, o.file, 'You');
      else if (o.act === 'new') bench.open(o.sound ?? { name: 'New sound', knobs: { '1.kind': 'tone' } }, null, 'You');
      else if (o.act === 'save') {
        const file = o.file ? fileName(o.file) : bench.file ?? fileName(bench.sound.name);
        if ((await this.sounds()).some(s => s.file === file) && file !== bench.file && !o.over) throw Object.assign(new Error(`There is a sound “${file}” already.`), { exists: file });
        this.kept[file] = bench.sound; bench.kept(file, 'You'); this.told({ type: 'sounds' });
      } else if (o.act === 'song') {
        const file = fileName(o.file || o.song.name), kept = this.#tunes();
        if (kept.some(s => s.file === file) && !o.over) throw Object.assign(new Error(`There is a song “${file}” already.`), { exists: file });
        localStorage.setItem('sound-bench.songs', JSON.stringify([...kept.filter(s => s.file !== file), { file, song: neatSong(o.song) }])); this.told({ type: 'songs' });
        return { file };
      } else if (o.act === 'tune') {
        const before = JSON.stringify(bench.sound);
        const r = await match(this.core, bench.sound, this.refs.get(o.reference), { seconds: o.seconds ?? 20, told: p => this.told({ type: 'tuning', ...p }) });
        this.told({ type: 'tuning', over: true });
        if (JSON.stringify(bench.sound) !== before) throw new Error('The sound was changed meanwhile, so nothing was turned.');
        this.own = false;
        if (r.after > r.before) bench.knobs(r.knobs, 'You', `tuned to “${o.reference}”: ${r.before} → ${r.after}`);
        return r;
      } else { this.own = o.act === 'knobs'; bench.act(o, 'You'); }
    } finally { this.own = false; }
  }
  #tunes() { try { return JSON.parse(localStorage.getItem('sound-bench.songs')) ?? []; } catch { return []; } }
  async songs() { const mine = this.#tunes(), all = await fetch('songs.json').then(r => r.ok ? r.json() : [], () => []); return [...mine, ...all.filter(s => !mine.some(m => m.file === s.file))]; }
  async whole() { /* all of it is here */ }
  async recording({ audio, file, bpm, first, way, name }) {
    if (audio) { const sound = recordingOf(audio, { name, bpm, first, way }), base = `rec_${fileName(name)}`.slice(0, 44); this.core.check(sound); file = base; for (let n = 2; this.kept[file]; n++) file = `${base}_${n}`; this.kept[file] = sound; }
    else { const s = this.kept[file] = JSON.parse(JSON.stringify(this.kept[file])); if (bpm != null) s.samples[1][0].bpm = bpm; if (first != null) s.knobs['1.from'] = first; if (way) s.knobs['1.way'] = way; }
    this.#keep(); this.told({ type: 'sounds' }); return file;
  }
  async references() { return [...this.refs.keys()]; }
  async reference(name) { return this.refs.get(name); }
  async addReference(name, audio) { const n = fileName(name); this.refs.set(n, audio); return n; }
}

export async function link(core, told) {
  const there = await fetch('api/references').then(r => r.ok && r.headers.get('content-type')?.includes('json'), () => false);
  return there ? new Shared(told) : new Alone(core, await (await fetch('sounds.json')).json(), told);
}
