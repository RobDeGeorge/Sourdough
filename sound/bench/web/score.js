// Writing a song: which sound plays when (the bars), a grid for beats (the steps), and a roll for melodies. A song is the same file that the game plays.
import { faults, neatSong } from './song.js';
import { recorded } from './sample.js';
import { tempoOf } from './tempo.js';
import { toWav } from './wav.js';

const INK = ['#e09a45', '#4cc7c7', '#e6cf8b', '#dd7a5f', '#93c47d', '#b7a0e0', '#e58fb0', '#7fb2e5'], KEPT = 'sound-bench.score', ROW = 34, SIDE = 236, RULER = 24, KEYS = 46, LANE = 58;
const BLACK = [1, 3, 6, 8, 10], NAMES = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
const nameOf = n => NAMES[((n % 12) + 12) % 12] + (4 + Math.floor(n / 12));
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), copy = o => JSON.parse(JSON.stringify(o));
const typed = t => t?.matches?.('input:not([type=range]),textarea,select');

export class Score {
  on = false; playing = false; at = 0; cur = 0; view = 'roll'; snap = 1; span = 2; top = 19; last = 2; round = true; click = false; armed = false;
  feel = {}; mute = new Set(); solo = new Set(); picked = new Set(); past = []; future = []; held = new Map(); turn = 0; #dirty = true; #sent = null;
  /** `sel`: which bars are chosen, and on which tracks. */
  sel = { t0: 0, t1: 1, b0: 0, b1: 2 };

  constructor(o) {
    Object.assign(this, o);
    try { const k = JSON.parse(localStorage.getItem(KEPT)); if (k?.song?.tracks) { this.file = k.file; this.song = k.song; this.saved = k.saved; } } catch { /* Then a new one. */ }
    if (!this.song) { this.fresh(); this.view = 'steps'; }
    this.#build();
  }
  fresh() {
    const has = new Set(this.library().map(s => s.file)), t = (sound, level, more = {}) => ({ sound, level, under: 0, ...more, notes: [] });
    this.file = null; this.saved = null; this.cur = 0;
    this.song = { name: 'New song', bpm: 120, bars: 8, push: 1, tracks: [t('dub_kick', 0, { ducks: { long: 0.13 } }), t('dub_snare', 0), t('dub_hat', 0), t('calm_bass', 0, { under: 0.5 }), t('calm_keys', 0, { under: 0.2 })].filter(t => has.has(t.sound)) };
    if (!this.song.tracks.length && this.library().length) this.song.tracks.push(t(this.library()[0].file, 0));
  }

  // What is what.
  get track() { return this.song.tracks[this.cur]; }
  soundOf(t) { return this.library().find(s => s.file === t?.sound)?.sound; }
  /** What the keys play while a song is written: the sound of the chosen track. */
  get sound() { return this.soundOf(this.track); }
  /** If the track is a recording: how fast it is, where it begins, what it is. */
  tape_(t) { return recorded(this.soundOf(t)); }
  loops(t) { const s = this.soundOf(t); return !!s && this.core.value(s, 'loops') > 0; }
  get step() { return 15 / this.song.bpm; }
  /** How many steps a note is held. A sound that ends by itself is held as long as its own knob says, unless the note says so. */
  long(t, n) { const s = this.soundOf(t); return this.loops(t) || !s ? n[3] ?? 1 : (n[4]?.hold ?? this.core.value(s, 'hold')) / this.step; }
  /** Whether it matters how long a note is: a drum is over by itself. */
  holds(t) { const s = this.soundOf(t); return !!s && [1, 2, 3, 4, 5, 6].some(l => this.core.value(s, `${l}.kind`) > 0 && this.core.value(s, `${l}.sustain`) > 0.01) || t.notes.some(n => n[4]?.hold != null); }
  setLong(t, n, long) {
    long = Math.max(0.05, long); n[3] = long;
    if (this.loops(t)) return;
    // A knob a note turns stays turned: so from now on each note says its own.
    for (const o of t.notes) if (o[4]?.hold == null) o[4] = { ...o[4], hold: +this.core.value(this.soundOf(t), 'hold').toFixed(4) };
    n[4] = { ...n[4], hold: +clamp(long * this.step, 0.01, 10).toFixed(4) };
  }
  /** Where a mood stands while you listen: only here, not in the file. */
  feels(m) { return this.feel[m.name] ?? m.at ?? 0; }
  /** Moods: what the game turns while the song plays. */
  addMood() {
    const all = this.song.moods ?? []; if (all.length >= 4) return this.toast('Four moods are as many as a song has.');
    const name = ['danger', 'speed', 'night', 'joy'].find(n => !all.some(m => m.name === n)) ?? `mood ${all.length + 1}`;
    this.edit(() => { this.song.moods = [...all, { name, at: 0 }]; }); this.panel();
    this.toast(`Now choose a track and say below when it comes in with “${name}”. The slider above plays it.`);
  }
  #moods() {
    const { el, song } = this, all = song.moods ?? [], b = (label, title, f) => { const x = el('button', { title }, label); x.addEventListener('click', f); return x; };
    this.moods_.hidden = !all.length;
    const round = b('Seamless', 'For the game: the end of the song runs into its beginning, without a fade', () => { this.edit(() => { if (song.round) delete song.round; else song.round = true; }); this.panel(); }); round.setAttribute('aria-pressed', !!song.round);
    this.moods_.replaceChildren(el('b', {}, 'Moods'), ...all.map(m => {
      const name = el('input', { type: 'text', value: m.name, maxLength: 24, ariaLabel: 'Name of the mood', title: 'What the game calls it' }), r = el('input', { type: 'range', min: 0, max: 1, step: 0.01, value: this.feels(m), ariaLabel: m.name }), o = el('output', {}, `${Math.round(this.feels(m) * 100)}%`);
      name.addEventListener('change', () => { const to = name.value.trim(); if (!to || all.some(x => x !== m && x.name === to)) { name.value = m.name; return; } this.edit(() => { for (const t of song.tracks) if (t.moods?.[m.name]) { t.moods[to] = t.moods[m.name]; delete t.moods[m.name]; } this.feel[to] = this.feels(m); m.name = to; }); this.panel(); });
      r.addEventListener('input', () => { this.feel[m.name] = +r.value; o.textContent = `${Math.round(r.value * 100)}%`; this.send(); });
      return el('span', { className: 'mood' }, name, r, o, b('Start here', 'The song begins with this mood where it is now', () => { this.edit(() => { m.at = this.feels(m); }); this.toast(`It starts with ${m.name} at ${Math.round(m.at * 100)}%.`); }),
        b('×', 'Takes this mood away', () => { this.edit(() => { song.moods = all.filter(x => x !== m); if (!song.moods.length) delete song.moods; for (const t of song.tracks) if (t.moods) { delete t.moods[m.name]; if (!Object.keys(t.moods).length) delete t.moods; } }); this.panel(); }));
    }), round);
  }
  /** For the chosen track: what it does as a mood grows. */
  #follows(t) {
    return (this.song.moods ?? []).map(m => {
      const now = t.moods?.[m.name], ways = [['', `${m.name}: always there`], ['0,0.35', `${m.name}: comes in early`], ['0.3,0.65', `${m.name}: comes in halfway`], ['0.65,1', `${m.name}: comes in late`], ['0.35,0', `${m.name}: leaves early`], ['0.65,0.3', `${m.name}: leaves halfway`], ['1,0.65', `${m.name}: leaves late`]];
      if (now && !ways.some(w => w[0] === now.join())) ways.push([now.join(), `${m.name}: ${now[0] < now[1] ? 'in' : 'out'}, ${now.map(v => Math.round(v * 100)).join(' to ')}%`]);
      const s = this.el('select', { title: `What this track does as ${m.name} grows` }, ...ways.map(([v, l]) => this.el('option', { value: v }, l))); s.value = now?.join() ?? '';
      s.addEventListener('change', () => this.edit(() => { const { [m.name]: _, ...rest } = t.moods ?? {}; if (s.value) rest[m.name] = s.value.split(',').map(Number); if (Object.keys(rest).length) t.moods = rest; else delete t.moods; }));
      return s;
    });
  }
  colour(i) { return INK[i % INK.length]; }
  silent(i) { return this.mute.has(i) || (this.solo.size > 0 && !this.solo.has(i)); }

  // Changing it. `before` is taken as the hand comes down, and kept once something came of it.
  snapshot() { return JSON.stringify({ file: this.file, saved: this.saved, song: this.song, cur: this.cur }); }
  changed(before) {
    if (before && before !== this.snapshot()) { this.past.push(before); if (this.past.length > 120) this.past.shift(); this.future = []; }
    this.#settle(); this.keep(); this.send(); this.redraw(); this.told();
  }
  edit(f) { const before = this.snapshot(); f(); this.changed(before); }
  keep() { clearTimeout(this.keeping); this.keeping = setTimeout(() => { try { localStorage.setItem(KEPT, JSON.stringify({ file: this.file, saved: this.saved, song: this.song })); } catch { /* Only for now, then. */ } }, 300); }
  #back(from, to) {
    if (!from.length) return;
    to.push(this.snapshot()); Object.assign(this, JSON.parse(from.pop()));
    this.picked.clear(); this.cur = clamp(this.cur, 0, this.song.tracks.length - 1); this.panel(); this.changed();
  }
  undo() { this.#back(this.past, this.future); }
  redo() { this.#back(this.future, this.past); }
  get unsaved() { return JSON.stringify(neatSong(this.song)) !== this.saved; }
  open(file, song) {
    this.stop(); this.feel = {};
    this.edit(() => { this.file = file; this.song = copy(song); this.song.tracks.forEach(t => { t.notes ??= []; t.level ??= 0; t.under ??= 0; }); this.saved = JSON.stringify(neatSong(this.song)); this.cur = 0; });
    this.mute.clear(); this.solo.clear(); this.picked.clear(); this.at = 0; this.sel = { t0: 0, t1: 1, b0: 0, b1: Math.min(4, song.bars) }; this.round = false; this.panel(); this.sound_();
  }
  /** The song lies here as it was when it was left. If nobody changed it here, and its file has changed since, the file is right.
   *  If somebody did, that stays; only a sound that is gone gets the name its file has for it now. */
  fresher(songs) {
    const its = !this.playing && (songs.find(s => s.file === this.file) ?? songs.find(s => s.song.name === this.song.name))?.song;
    if (!its) return;
    if (this.file && !this.unsaved) { if (JSON.stringify(neatSong(its)) !== this.saved) this.open(this.file, its); return; }
    const has = new Set(this.library().map(s => s.file)), gone = this.song.tracks.filter(t => !has.has(t.sound));
    if (!gone.length) return;
    const last = n => n.split('_').pop(), names = gone.map(t => its.tracks.find(o => last(o.sound) === last(t.sound) && has.has(o.sound))?.sound);
    if (names.some(Boolean)) { this.edit(() => gone.forEach((t, i) => { if (names[i]) t.sound = names[i]; })); this.panel(); }
  }
  renew() { this.stop(); this.feel = {}; this.edit(() => this.fresh()); this.mute.clear(); this.solo.clear(); this.at = 0; this.sel = { t0: 0, t1: 1, b0: 0, b1: 2 }; this.round = true; this.view = 'steps'; this.panel(); this.sound_(); }
  async save(over = false, file = this.file) {
    const wrong = this.fault(); if (wrong) return this.toast(`Not saved: ${wrong}`);
    try { const r = await this.desk.do({ act: 'song', song: neatSong(this.song), file, over: over || !!this.file && file === this.file }); this.file = r.file; this.saved = JSON.stringify(neatSong(this.song)); this.keep(); this.told(); this.toast('Saved. The game can play it as it is.'); }
    catch (e) { if (!e.exists) return this.toast(e.message); const b = this.el('button', {}, 'Write over it'); b.addEventListener('click', () => this.save(true, e.exists)); this.toast(e.message + ' Rename yours, or', b); }
  }
  fault() { return faults(this.song, Object.fromEntries(this.library().map(s => [s.file, s.sound]))); }
  addTrack(file) {
    if (this.song.tracks.length >= 48) return this.toast('48 tracks are all there is room for.');
    const it = this.library().find(s => s.file === file); if (recorded(it?.sound)) return this.lay(file, this.sel.b0 * 16, (it.wave?.length ?? 80) / 8);
    this.edit(() => { this.song.tracks.push({ sound: file, level: 0, under: 0, notes: [] }); this.cur = this.song.tracks.length - 1; });
    this.sel = { ...this.sel, t0: this.cur, t1: this.cur + 1 }; this.picked.clear(); this.panel(); this.sound_();
    this.list.scrollTop = 1e6;
  }

  // Playing.
  async #wake() {
    await this.out.wake();
    if (this.worker) return;
    const { ctx } = this.out;
    if (!ctx.audioWorklet) throw new Error('open the bench as localhost: elsewhere browsers do not let a page play songs that change');
    await ctx.audioWorklet.addModule(new URL('./tape.js', import.meta.url));
    const node = this.tape = new AudioWorkletNode(ctx, 'tape', { numberOfInputs: 0, outputChannelCount: [2] }), way = new MessageChannel();
    node.port.onmessage = ({ data: m }) => {
      if (m.end != null) { if (m.end === this.turn) this.stop(); return; }
      if (m.turn !== this.turn || !this.playing) return;
      this.mark = { at: m.at, when: performance.now(), per: m.per / ctx.sampleRate * 1000 }; this.peaks = m.peaks;
      // When, by the clock of the sound, the bar was played that is being sung to.
      if (this.ear) this.ear.zero ??= m.time - (m.at - this.ear.at) * m.per / ctx.sampleRate;
    };
    node.port.postMessage({ from: way.port1 }, [way.port1]); node.connect(this.out.look);
    this.worker = new Worker(new URL('./score-worker.js', import.meta.url), { type: 'module' });
    this.worker.onmessage = ({ data }) => { this.stop(); this.toast(`The song stopped: ${data.wrong}`); };
    this.worker.onerror = e => { this.stop(); this.toast(`The song stopped: ${e.message}`); };
    this.worker.postMessage({ bytes: this.out.bytes, rate: ctx.sampleRate, tape: way.port2 }, [way.port2]);
    this.#sent = null; this.send();
  }
  bars() { return this.round ? [this.sel.b0 * 16, Math.min(this.sel.b1, this.song.bars) * 16] : null; }
  #used() { const of = new Set(this.song.tracks.map(t => t.sound)); return this.library().filter(s => of.has(s.file)); }
  /** Fetches the recordings that this song needs and that are not here yet. */
  async near() { const far = this.#used().filter(s => s.far); if (far.length) { this.toast('Fetching the recordings…'); await this.desk.whole(far); } }
  /** The player hears of every change; a sound goes along only when it changed. */
  send() {
    if (!this.worker || this.fault()) return;
    const used = this.#used();
    if (used.some(s => s.far)) { this.near().then(() => this.send(), e => this.toast(`Not here: ${e.message}`)); return; }
    const next = used.filter(s => this.#sent?.get(s.file) !== s.sound), sounds = next.length ? Object.fromEntries(next.map(s => [s.file, s.sound])) : undefined;
    this.#sent ??= new Map(); next.forEach(s => this.#sent.set(s.file, s.sound));
    this.worker.postMessage({ song: neatSong(this.song), ...(sounds && { sounds }), round: this.bars(), click: this.click, quiet: this.song.tracks.map((_, i) => i).filter(i => this.silent(i)), moods: Object.fromEntries((this.song.moods ?? []).map(m => [m.name, this.feels(m)])) });
  }
  async play() {
    const wrong = this.fault(); if (wrong) return this.toast(wrong);
    try { await this.near(); await this.#wake(); } catch (e) { return this.toast(`No sound: ${e.message}`); }
    const r = this.bars();
    if (r && !(this.at >= r[0] && this.at < r[1])) this.at = r[0];
    if (!r && this.at >= this.song.bars * 16 - 0.1) this.at = 0;
    this.playing = true; this.turn++; this.from = this.at; this.mark = null;
    this.send(); this.tape.port.postMessage({ turn: this.turn }); this.worker.postMessage({ play: this.at, turn: this.turn }); this.told();
  }
  stop() {
    if (!this.playing) return;
    this.playing = false; this.turn++; this.tape.port.postMessage({ turn: this.turn }); this.worker.postMessage({ stop: true, turn: this.turn });
    for (const code of [...this.held.keys()]) this.noteOff(code);
    this.at = this.from ?? 0; this.peaks = null; this.told(); this.#sung();
  }
  seek(step) { if (this.ear) return; this.at = clamp(step, 0, this.song.bars * 16); this.from = this.at; if (this.playing) this.play(); }
  /** Where it is heard to be, just now. */
  now() { if (!this.playing || !this.mark) return this.at; let s = this.mark.at + Math.min(120, performance.now() - this.mark.when) / this.mark.per; const r = this.bars(); if (r && s >= r[1]) s -= r[1] - r[0]; return s; }
  hear(semitones, loud = 0.8) { if (this.tape_(this.track)) return; clearTimeout(this.hushing); this.out.start(semitones, loud).then(() => { if (this.loops(this.track)) this.hushing = setTimeout(() => this.out.stop(), 260); }).catch(() => {}); }
  sound_() {
    if (!this.on || !this.sound) return;
    // The keys do not play a recording, and it would be long in coming.
    if (this.tape_(this.track)) return this.out.load({ name: 'Nothing', knobs: {} });
    const it = this.library().find(s => s.file === this.track.sound);
    if (it.far) this.desk.whole([it]).then(() => this.sound_(), e => this.toast(`Not here: ${e.message}`)); else this.out.load(it.sound);
  }

  // Written down as it is played.
  noteOn(code, semitones, loud) {
    if (!this.armed || !this.playing || !this.track || this.tape_(this.track)) return;
    const len = this.song.bars * 16, r = this.bars() ?? [0, len]; let at = this.snap ? Math.round(this.now() / this.snap) * this.snap : +this.now().toFixed(3);
    if (at >= r[1]) at = this.round ? r[0] : r[1] - 1;
    this.held.set(code, { t: this.track, at, semitones, loud: +Math.min(1.2, loud).toFixed(2), began: performance.now() });
  }
  noteOff(code) {
    const h = this.held.get(code); if (!h) return;
    this.held.delete(code);
    const steps = (performance.now() - h.began) / 1000 / this.step, long = this.snap ? Math.max(this.snap, Math.round(steps / this.snap) * this.snap) : Math.max(0.1, steps);
    this.edit(() => { h.t.notes = h.t.notes.filter(n => !(Math.abs(n[0] - h.at) < 0.01 && n[1] === h.semitones)); const n = [h.at, h.semitones, h.loud, long]; h.t.notes.push(n); if (this.holds(h.t)) this.setLong(h.t, n, long); });
  }

  // Recordings: long ones, that follow the tempo of the song.
  /** Each piece says where in the recording it begins, and ends where the next one does. */
  #settle() {
    for (const t of this.song.tracks) {
      const r = this.tape_(t); if (!r) continue;
      t.notes.sort((a, b) => a[0] - b[0]);
      t.notes.forEach((n, i) => { n[3] ??= 1; n[4] = { ...n[4], '1.from': n[4]?.['1.from'] ?? r.from }; const next = t.notes[i + 1]; if (next && next[0] > n[0]) n[3] = Math.min(n[3], +(next[0] - n[0]).toFixed(4)); });
    }
  }
  /** In two, at a step: what follows goes on where the first ends. */
  #split(t, at) {
    const r = this.tape_(t); if (!r) return;
    for (const n of [...t.notes]) {
      const long = n[3] ?? 1, before = at - n[0]; if (before < 0.02 || long - before < 0.02) continue;
      const from = n[4]?.['1.from'] ?? r.from, rest = copy(n);
      rest[0] = at; rest[3] = +(long - before).toFixed(4); rest[4] = { ...n[4], '1.from': +(from + before * 15 / r.bpm).toFixed(5) }; n[3] = before; n[4] = { ...n[4], '1.from': from };
      t.notes.push(rest);
    }
  }
  /** Onto a track of its own, from a bar on. */
  lay(file, at, seconds) {
    const r = recorded(this.library().find(s => s.file === file)?.sound); if (!r) return;
    this.edit(() => {
      // In a song that is still empty the recording says how fast it goes.
      if (!this.song.tracks.some(t => t.notes.length)) this.song.bpm = r.bpm;
      const long = Math.min(6400 - at, Math.max(1, Math.ceil((seconds - r.from) * r.bpm / 15)));
      this.song.bars = clamp(Math.ceil((at + long) / 16), this.song.bars, 400);
      this.song.tracks.push({ sound: file, level: -6, under: 0, notes: [[at, 0, 1, long, { '1.from': r.from }]] }); this.cur = this.song.tracks.length - 1;
    });
    this.sel = { ...this.sel, t0: this.cur, t1: this.cur + 1 }; this.picked.clear(); this.view = 'roll'; this.panel(); this.sound_(); this.follow(); this.list.scrollTop = 1e6;
  }
  /** A file from this computer: how fast it goes is guessed, and asked. */
  async bring(file) {
    if (!file) return;
    if (!this.desk.recording) return this.toast('Not here.');
    let audio;
    try { this.toast('Listening to it…'); await this.out.wake(); const a = await this.out.ctx.decodeAudioData(await file.arrayBuffer()); audio = { rate: a.sampleRate, left: a.getChannelData(0), ...(a.numberOfChannels > 1 && { right: a.getChannelData(1) }) }; }
    catch (e) { return this.toast(`That could not be read as sound: ${e.message}`); }
    const { el } = this, g = tempoOf(audio), long = audio.left.length / audio.rate, field = (words, x, help) => el('label', {}, el('b', {}, words), x, el('small', {}, help));
    const name = el('input', { type: 'text', value: file.name.replace(/\.[^.]*$/, '').slice(0, 60) }), bpm = el('input', { type: 'text', inputMode: 'decimal', value: String(g.sure < 0.25 ? this.song.bpm : g.bpm) }), first = el('input', { type: 'text', inputMode: 'decimal', value: String(g.sure < 0.25 ? 0 : g.first) });
    const way = el('select', {}, el('option', { value: 'voice' }, 'A voice, or one instrument'), el('option', { value: 'drums' }, 'Drums'), el('option', { value: 'music' }, 'Chords, or a whole song'));
    const number = (x, least, most) => { const v = +x.value.replace(',', '.'); if (x.value.trim() && v >= least && v <= most) return v; x.focus(); x.select(); this.toast(`That has to be ${least} to ${most}.`); return null; };
    const add = el('button', { className: 'main' }, 'Add to the song'), no = el('button', {}, 'Cancel');
    const box = el('dialog', { className: 'bring' }, el('h2', {}, 'Add a recording'),
      field('Name', name, `${Math.floor(long / 60)}:${String(Math.floor(long % 60)).padStart(2, '0')} long. It stays on this computer.`), field('BPM', bpm, g.sure < 0.25 ? 'This could not be heard for sure, so it is the tempo of your song. Type its own if you know it.' : 'As it sounds to the bench. Correct it if you know better; twice or half as fast is a common slip.'),
      field('First beat, seconds', first, 'What lies before it is left out. This beat lands on the bar you have chosen.'), field('What it is', way, 'So that it stays clean when it is made faster or slower.'), el('div', { className: 'row' }, add, no));
    const shut = () => { box.close(); box.remove(); };
    box.addEventListener('cancel', () => setTimeout(shut)); no.addEventListener('click', shut);
    add.addEventListener('click', async () => {
      const b = number(bpm, 20, 400), f = b == null ? null : number(first, 0, long); if (f == null) return;
      add.disabled = true; add.textContent = 'Adding…';
      try { const made = await this.desk.recording({ audio, name: name.value.trim() || 'Recording', bpm: b, first: f, way: way.value }); await this.again(); shut(); this.lay(made, this.sel.b0 * 16, long); this.toast('It follows the BPM of the song now. Its bars can be copied, moved and cleared like any others.'); }
      catch (e) { add.disabled = false; add.textContent = 'Add to the song'; this.toast(e.message); }
    });
    document.body.append(box); box.showModal();
  }
  /** Says anew how fast a recording is, or what. */
  async retape(t, o) {
    const was = this.tape_(t), file = t.sound;
    try { await this.desk.recording({ file, ...o }); await this.again(); } catch (e) { return this.toast(e.message); }
    // As much of it as before is heard.
    if (o.bpm) this.edit(() => { for (const x of this.song.tracks) if (x.sound === file) for (const n of x.notes) n[3] = +Math.max(0.05, n[3] * o.bpm / was.bpm).toFixed(4); }); else this.send();
    this.panel();
  }
  /** Writes down what is sung while the song plays, from the chosen bar on. */
  async sing() {
    if (this.ear) return this.playing ? this.stop() : this.#sung();
    if (this.fault()) return this.toast(this.fault());
    this.stop();
    let stream;
    try { stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 1 } }); }
    catch (e) { return this.toast(e.name === 'NotAllowedError' ? 'The browser may not use the microphone: allow it at the left of the address bar.' : `No microphone: ${e.message}`); }
    try {
      await this.#wake(); const { ctx } = this.out;
      await ctx.audioWorklet.addModule(new URL('./ear.js', import.meta.url));
      const node = new AudioWorkletNode(ctx, 'ear', { numberOfInputs: 1, numberOfOutputs: 0, channelCount: 1, channelCountMode: 'explicit' }), at = this.sel.b0 * 16, ear = { node, stream, at, parts: [], from: ctx.createMediaStreamSource(stream) };
      ear.over = new Promise(yes => { node.port.onmessage = ({ data: m }) => { if (m.data.length) ear.parts.push(m.data); ear.began ??= m.began; if (m.over) yes(); }; });
      ear.from.connect(node); this.ear = ear; this.round = false; this.at = Math.max(0, at - 16);
      this.toast(at ? 'Recording. It begins a bar early, so that you can come in. Stop when you are done.' : 'Recording. Stop when you are done. Wear headphones, or the song is recorded too.');
      await this.play(); if (!this.playing) this.#sung(false);
    } catch (e) { stream.getTracks().forEach(t => t.stop()); this.ear = null; this.toast(`No recording: ${e.message}`); }
    this.told();
  }
  async #sung(keep = true) {
    const ear = this.ear; if (!ear) return; this.ear = null; this.told();
    ear.node.port.postMessage(0); await Promise.race([ear.over, new Promise(yes => setTimeout(yes, 1000))]);
    const { ctx } = this.out, heard = ear.stream.getAudioTracks()[0]?.getSettings?.().latency ?? 0.01;
    ear.from.disconnect(); ear.stream.getTracks().forEach(t => t.stop());
    if (!keep) return;
    const n = ear.parts.reduce((s, p) => s + p.length, 0), left = new Float32Array(n); let i = 0; for (const p of ear.parts) { left.set(p, i); i += p.length; }
    if (ear.zero == null || !(left.reduce((m, v) => Math.max(m, Math.abs(v)), 0) > 0.003)) return this.toast('The microphone heard nothing, so nothing was kept.');
    // The song is heard a little after it is played, and the voice arrives a little after it was sung.
    const first = ear.zero + (ctx.outputLatency || ctx.baseLatency || 0) + heard - ear.began, long = n / ctx.sampleRate;
    if (first >= long - 0.1) return this.toast('Stopped before the chosen bar began, so nothing was kept.');
    try { const file = await this.desk.recording({ audio: { rate: ctx.sampleRate, left }, name: `Voice ${this.library().filter(s => /^rec_voice_\d/.test(s.file)).length + 1}`, bpm: this.song.bpm, first: Math.max(0, first), way: 'voice' }); await this.again(); this.lay(file, ear.at, long); this.toast('Your voice has a track of its own now. Undo takes it away.'); }
    catch (e) { this.toast(`Not kept: ${e.message}`); }
  }

  // Whole bars: copied, laid down, repeated.
  #cut({ t0, t1, b0, b1 }) { for (const t of this.song.tracks.slice(t0, t1)) { this.#split(t, b0 * 16); this.#split(t, b1 * 16); } for (const t of this.song.tracks.slice(t0, t1)) t.notes = t.notes.filter(n => n[0] < b0 * 16 || n[0] >= b1 * 16); }
  #take({ t0, t1, b0, b1 }) { return { bars: b1 - b0, tracks: copy(this.song.tracks.slice(t0, t1)).map(t => { this.#split(t, b0 * 16); this.#split(t, b1 * 16); return t; }).map(t => t.notes.filter(n => n[0] >= b0 * 16 && n[0] < b1 * 16).map(n => { const c = copy(n); c[0] -= b0 * 16; return c; })) }; }
  #lay(clip, t0, b0) {
    const end = Math.min(400, b0 + clip.bars); this.song.bars = Math.max(this.song.bars, end);
    this.#cut({ t0, t1: t0 + clip.tracks.length, b0, b1: end });
    clip.tracks.forEach((notes, i) => this.song.tracks[t0 + i]?.notes.push(...notes.filter(n => n[0] < (end - b0) * 16).map(n => { const c = copy(n); c[0] += b0 * 16; if (this.tape_(this.song.tracks[t0 + i])) c[3] = Math.min(c[3], end * 16 - c[0]); return c; })));
  }
  bars_(what) {
    const s = this.sel, long = s.b1 - s.b0;
    if (what === 'copy' || what === 'cut') this.clip = this.#take(s);
    if (what === 'copy') return this.toast(`${long} bar${long > 1 ? 's' : ''} copied. Click where they are to go, and paste.`);
    if (what === 'paste' && !this.clip) return this.toast('Nothing is copied yet.');
    this.edit(() => {
      if (what === 'cut' || what === 'clear') this.#cut(s);
      if (what === 'paste') { this.#lay(this.clip, s.t0, s.b0); this.sel = { t0: s.t0, t1: Math.min(this.song.tracks.length, s.t0 + this.clip.tracks.length), b0: s.b0, b1: Math.min(this.song.bars, s.b0 + this.clip.bars) }; }
      if (what === 'again') { this.#lay(this.#take(s), s.t0, s.b1); this.sel = { ...s, b0: s.b1, b1: Math.min(this.song.bars, s.b1 + long) }; }
      if (what === 'fill') { const c = this.#take(s); for (let b = s.b1; b < this.song.bars; b += long) { const left = this.song.bars - b; this.#lay(left < long ? { bars: left, tracks: c.tracks.map(n => n.filter(x => x[0] < left * 16)) } : c, s.t0, b); } }
    });
    this.picked.clear(); this.follow();
  }
  choose(i) { if (i === this.cur) return; this.cur = clamp(i, 0, this.song.tracks.length - 1); this.picked.clear(); this.sound_(); this.see(); this.panel(); this.redraw(); }
  /** The roll shows where the notes of this track are. */
  see() { const [a, b] = [this.sel.b0 * 16, (this.sel.b0 + this.span) * 16], near = this.track?.notes.filter(n => n[0] >= a && n[0] < b) ?? [], n = near.length ? near : this.track?.notes ?? []; if (!n.length) { this.top = Math.min(19, (this.rows ?? 24) - 3); return; } const hi = Math.max(...n.map(x => x[1])), lo = Math.min(...n.map(x => x[1])), rows = this.rows ?? 24; if (hi > this.top || lo <= this.top - rows) this.top = Math.round((hi + lo + rows) / 2); }
  follow() { this.from_ = this.sel.b0; this.see(); this.redraw(); }

  // The panel.
  #build() {
    const { el } = this, b = (label, title, f, more = {}) => { const x = el('button', { title, ...more }, label); x.addEventListener('click', f); return x; };
    const reads = { bpm_: s => s.bpm, len_: s => s.bars, lows: s => s.polish?.[0] ?? 0, highs: s => s.polish?.[1] ?? 0 }, polish = (i, v) => this.edit(() => { const p = [...this.song.polish ?? [0, 0]]; p[i] = v; if (p.some(x => x)) this.song.polish = p; else delete this.song.polish; });
    this.shows = () => { for (const [k, f] of Object.entries(reads)) if (document.activeElement !== this[k]) this[k].value = f(this.song); };
    const number = (label, key, min, max, set) => { const i = el('input', { type: 'text', inputMode: 'numeric', ariaLabel: label }); this[key] = i; const put = v => { if (isFinite(v)) set(clamp(v, min, max)); i.value = reads[key](this.song); }; i.addEventListener('change', () => put(+i.value.replace(',', '.'))); i.addEventListener('keydown', e => { if (e.key === 'Enter') i.blur(); if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); put(+i.value + (e.key === 'ArrowUp' ? 1 : -1)); } }); return el('div', { className: 'num' }, el('span', {}, label), b('−', `${label} less`, () => put(+i.value - 1)), i, b('+', `${label} more`, () => put(+i.value + 1))); };
    const flip = (label, title, key, f) => this[key] = b(label, title, f);
    this.clock = el('output', { className: 'clock' }, '1.1');
    this.bars__ = el('div', { className: 'row acts' }, ...[['Copy', 'copy', 'Ctrl+C'], ['Paste', 'paste', 'Ctrl+V'], ['Repeat', 'again', 'Lays the chosen bars down once more, right after them (Ctrl+D)'], ['Fill', 'fill', 'Repeats the chosen bars to the end of the song'], ['Clear', 'clear', 'Delete']].map(([l, w, t]) => b(l, t, () => this.bars_(w))));
    const bar = el('div', { className: 'transport' }, this.clock,
      flip('● Rec', 'Writes down what you play on the keys while the song runs, on the chosen track', 'rec', () => { this.armed = !this.armed; this.told(); if (this.armed && !this.playing) this.play(); }), flip('Loop bars', 'Goes round and round in the chosen bars; off, it plays the whole song (L)', 'loop', () => this.setRound(!this.round)), flip('Click', 'A click on every beat', 'tick', () => { this.click = !this.click; this.send(); this.told(); }),
      b('+ Recording', 'A voice, a loop or a song from this computer, on a track of its own; it follows the BPM. Or drop the file here', () => this.file_.click()), flip('● Mic', 'Records your voice while the song plays, from the chosen bar on', 'mic', () => this.sing()),
      b('+ Mood', 'Something the game turns while the song plays, such as danger: tracks come and go by it', () => this.addMood()),
      number('BPM', 'bpm_', 20, 400, v => this.edit(() => { const by = this.song.bpm / v; this.song.bpm = v; for (const t of this.song.tracks) for (const n of t.notes) if (n[4]?.hold != null) n[4].hold = +clamp(n[4].hold * by, 0.01, 10).toFixed(4); })), number('Bars', 'len_', 1, 400, v => this.edit(() => { this.song.bars = Math.round(v); this.sel.b1 = clamp(this.sel.b1, 1, this.song.bars); this.sel.b0 = clamp(this.sel.b0, 0, this.sel.b1 - 1); })), number('Lows', 'lows', -12, 12, v => polish(0, v)), number('Highs', 'highs', -12, 12, v => polish(1, v)), this.bars__,
      this.wav_ = b('WAV', 'The whole song as a sound file', () => this.wav()));
    this.file_ = el('input', { type: 'file', accept: 'audio/*,.wav,.mp3,.ogg,.flac,.m4a', hidden: true }); this.file_.addEventListener('change', () => { this.bring(this.file_.files[0]); this.file_.value = ''; });
    this.box.addEventListener('dragover', e => { if (e.dataTransfer.types.includes('Files')) e.preventDefault(); }); this.box.addEventListener('drop', e => { e.preventDefault(); this.bring(e.dataTransfer.files[0]); });
    this.ruler = el('canvas', { className: 'ruler' }); this.map = el('canvas', { className: 'map' }); this.names = el('div', { className: 'names' }); this.head = el('div', { className: 'playhead' });
    this.list = el('div', { className: 'arr' }, el('div', { className: 'corner' }, 'Bars'), this.ruler, this.names, el('div', { className: 'lane' }, this.map, this.head));
    this.tabs = el('div', { className: 'views' }, ...[['steps', 'Steps'], ['roll', 'Piano roll']].map(([v, l]) => { const x = b(l, v === 'steps' ? 'A grid for beats: click a box to play the sound there' : 'Every pitch and length: for melodies and chords', () => { this.view = v; this.panel(); this.redraw(); }); x.dataset.v = v; return x; }));
    this.about = el('div', { className: 'about' });
    this.paper = el('canvas', { className: 'paper', tabindex: 0 }); this.paper.setAttribute('aria-label', 'Notes: click to write one, right-click to take it away'); this.line = el('div', { className: 'playhead' });
    this.moods_ = el('div', { className: 'moods', hidden: true });
    this.box.replaceChildren(bar, this.moods_, this.list, el('div', { className: 'under' }, this.tabs, this.about), this.sheet = el('div', { className: 'sheet' }, this.paper, this.line), el('p', { className: 'tips' }));
    this.#mapHand(); this.#paperHand();
    new ResizeObserver(() => this.redraw()).observe(this.box);
    this.panel();
  }
  setRound(on) { this.round = on; this.send(); this.redraw(); this.told(); }
  /** All that is not a drawing: names, numbers, sliders. */
  panel() {
    const { el, song } = this, t = this.track, b = (label, title, f, on) => { const x = el('button', { title }, label); if (on != null) x.setAttribute('aria-pressed', on); x.addEventListener('click', e => { e.stopPropagation(); f(); }); return x; };
    const flip = (set, i) => { set.has(i) ? set.delete(i) : set.add(i); this.send(); this.panel(); this.redraw(); };
    this.names.replaceChildren(...song.tracks.map((x, i) => { const r = el('div', { className: `tr${i === this.cur ? ' sel' : ''}${this.silent(i) ? ' off' : ''}` }, el('i'), el('button', { className: 'nm', title: x.sound }, this.soundOf(x)?.name ?? x.sound), b('M', 'Mute: only while you listen', () => flip(this.mute, i), this.mute.has(i)), b('S', 'Solo: only while you listen', () => flip(this.solo, i), this.solo.has(i))); r.style.setProperty('--ink', this.colour(i)); r.addEventListener('click', () => { this.choose(i); this.hear(0); }); return r; }), el('div', { className: 'tr add' }, 'Click a sound at the left to add it'));
    this.#moods();
    for (const x of this.tabs.children) x.setAttribute('aria-selected', x.dataset.v === this.view);
    const slide = (label, min, max, step, value, say, set) => { const o = el('output', {}, say(value)), r = el('input', { type: 'range', min, max, step, value, ariaLabel: label }); let before; r.addEventListener('pointerdown', () => { before = this.snapshot(); }); r.addEventListener('input', () => { before ??= this.snapshot(); set(+r.value); o.textContent = say(+r.value); this.send(); }); r.addEventListener('change', () => { this.changed(before); before = null; }); return el('label', {}, label, o, r); };
    if (!t) this.about.replaceChildren(el('p', {}, 'Click a sound at the left: it becomes a track.'));
    else {
      const swap = el('select', { title: 'The sound of this track' }, ...[...this.library()].sort((a, b) => a.sound.name.localeCompare(b.sound.name)).map(s => el('option', { value: s.file }, s.sound.name))); swap.value = t.sound;
      swap.addEventListener('change', () => { this.edit(() => { t.sound = swap.value; }); this.panel(); this.sound_(); this.hear(0); });
      const snap = el('select', { title: 'What notes hold on to' }, ...[[4, '1 beat'], [2, '1/8'], [1, '1/16'], [0.5, '1/32'], [4 / 3, '1/8 triplet'], [2 / 3, '1/16 triplet'], [0, 'free']].map(([v, l]) => el('option', { value: v }, l))); snap.value = this.snap; snap.addEventListener('change', () => { this.snap = +snap.value; this.redraw(); });
      const r = this.tape_(t), own = [];
      if (r) {
        const bpm = el('input', { type: 'text', inputMode: 'decimal', value: String(r.bpm) }), way = el('select', { title: 'What the recording is, so that it stays clean when it is made faster or slower' }, ...[['voice', 'Voice'], ['drums', 'Drums'], ['music', 'Music']].map(([v, l]) => el('option', { value: v }, l))); way.value = r.way;
        bpm.addEventListener('change', () => { const v = +bpm.value.replace(',', '.'); if (v >= 20 && v <= 400) this.retape(t, { bpm: v }); else bpm.value = r.bpm; }); way.addEventListener('change', () => this.retape(t, { way: way.value }));
        own.push(el('span', { className: 'num', title: 'How fast the recording itself is' }, 'Its BPM ', bpm), way);
      }
      const zoom = el('select', { title: 'How many bars you see' }, ...[1, 2, 4, 8].map(v => el('option', { value: v }, `${v} bar${v > 1 ? 's' : ''}`))); zoom.value = this.span; zoom.addEventListener('change', () => { this.span = +zoom.value; this.redraw(); });
      this.about.replaceChildren(swap, slide('Level', -36, 18, 0.5, t.level, v => `${v > 0 ? '+' : ''}${v} dB`, v => { t.level = v; }), slide('Gives way', 0, 1, 0.01, t.under, v => `${Math.round(v * 100)}%`, v => { t.under = v; }), b('Pumps', 'The others make room when this one strikes: for a kick. How much is their “Gives way”', () => { this.edit(() => { if (t.ducks) delete t.ducks; else t.ducks = { long: 0.13 }; }); this.panel(); }, !!t.ducks), ...this.#follows(t), ...own, el('span', { className: 'gap' }), snap, zoom,
        b('Up', 'This track further up', () => this.shift(-1)), b('Down', 'This track further down', () => this.shift(1)), b('Remove', 'Takes this track away', () => { this.edit(() => { song.tracks.splice(this.cur, 1); this.cur = clamp(this.cur, 0, Math.max(0, song.tracks.length - 1)); }); this.mute.clear(); this.solo.clear(); this.panel(); this.sound_(); }));
    }
    this.box.querySelector('.tips').textContent = this.view === 'steps' ? 'Click a box to put the sound there, again to take it away. Drag up or down on one for louder or softer. Repeat and Fill carry your bars on.' : 'Click to write a note, drag to move it, drag its right end to make it longer, right-click to take it away. Drag with Shift to choose several. The bars at the foot are loudness.';
    this.told();
  }
  shift(by) { const to = this.cur + by, a = this.song.tracks; if (to < 0 || to >= a.length) return; this.edit(() => { [a[this.cur], a[to]] = [a[to], a[this.cur]]; this.cur = to; }); this.mute.clear(); this.solo.clear(); this.panel(); }
  told() {
    this.rec.setAttribute('aria-pressed', this.armed); this.loop.setAttribute('aria-pressed', this.round); this.tick.setAttribute('aria-pressed', this.click); this.mic.setAttribute('aria-pressed', !!this.ear);
    this.shows();
    this.heard?.();
  }

  // Drawing. Only when something changed; the lines that move are not drawn but pushed.
  redraw() { this.#dirty = true; }
  #canvas(c, w, h) { const d = Math.min(2, devicePixelRatio || 1, 16000 / w), W = Math.round(w * d), H = Math.round(h * d); if (c.width !== W || c.height !== H) { c.width = W; c.height = H; c.style.width = `${w}px`; c.style.height = `${h}px`; } const x = c.getContext('2d'); x.setTransform(d, 0, 0, d, 0, 0); x.clearRect(0, 0, w, h); return x; }
  get wide() { return Math.max(18, (this.list.clientWidth - SIDE) / Math.max(8, this.song.bars)); }
  #drawMap() {
    const { song, sel } = this, bw = this.wide, w = Math.ceil(bw * song.bars), h = ROW * song.tracks.length, every = bw < 26 ? 4 : bw < 40 ? 2 : 1;
    this.list.style.setProperty('--wide', `${w}px`);
    let x = this.#canvas(this.ruler, w, RULER); x.font = '12px Outfit,sans-serif';
    x.fillStyle = this.round ? '#4cc7c733' : '#efe3cb14'; x.fillRect(sel.b0 * bw, 0, (sel.b1 - sel.b0) * bw, RULER);
    for (let b = 0; b < song.bars; b++) { x.fillStyle = b % 4 ? '#efe3cb30' : '#efe3cb70'; x.fillRect(b * bw, b % 4 ? 16 : 8, 1, RULER); if (b % every === 0) { x.fillStyle = '#bfab8d'; x.fillText(b + 1, b * bw + 4, 15); } }
    x = this.#canvas(this.map, w, Math.max(1, h));
    song.tracks.forEach((t, i) => {
      const y = i * ROW; x.fillStyle = i === this.cur ? '#2d221b' : i % 2 ? '#1b1410' : '#1f1713'; x.fillRect(0, y, w, ROW - 1);
      const full = new Set(t.notes.map(n => Math.floor(n[0] / 16))); x.globalAlpha = this.silent(i) ? 0.35 : 1;
      x.fillStyle = this.colour(i) + '2b'; for (const b of full) if (b < song.bars) { x.beginPath(); x.roundRect(b * bw + 1, y + 2, bw - 2, ROW - 5, 4); x.fill(); }
      const r = this.tape_(t), wave = r && this.library().find(s => s.file === t.sound)?.wave;
      if (wave) {
        x.fillStyle = this.colour(i);
        for (const n of t.notes) {
          const from = n[4]?.['1.from'] ?? r.from, X = n[0] / 16 * bw, W = Math.min(n[3] ?? 1, song.bars * 16 - n[0]) / 16 * bw;
          for (let p = 1; p < W - 1; p += 2) { const v = +(wave[Math.floor((from + p / bw * 240 / r.bpm) * 8)] ?? 0), h = 1 + v / 9 * (ROW - 9); x.fillRect(X + p, y + (ROW - 1 - h) / 2, 1.5, h); }
          x.fillRect(X, y + 3, 1.5, ROW - 7);
        }
        x.globalAlpha = 1; return;
      }
      const all = t.notes.map(n => n[1]), hi = Math.max(...all), lo = Math.min(...all), tall = Math.max(6, hi - lo); x.fillStyle = this.colour(i);
      for (const n of t.notes) if (n[0] < song.bars * 16) x.fillRect(n[0] / 16 * bw + 1, y + 6 + (ROW - 16) * (hi === lo ? 0.5 : (hi - n[1]) / tall), Math.max(2, Math.min(this.long(t, n), song.bars * 16 - n[0]) / 16 * bw - 1), 3);
      x.globalAlpha = 1;
    });
    for (let b = 0; b <= song.bars; b++) { x.fillStyle = b % 4 ? '#efe3cb0d' : '#efe3cb24'; x.fillRect(b * bw, 0, 1, h); }
    x.strokeStyle = '#4cc7c7'; x.lineWidth = 1.5; x.beginPath(); x.roundRect(sel.b0 * bw + 1, sel.t0 * ROW + 1, (sel.b1 - sel.b0) * bw - 2, (sel.t1 - sel.t0) * ROW - 3, 4); x.stroke();
  }
  #drawSteps() {
    const { song } = this, h = 32, side = 150, w = this.sheet.clientWidth, bars = Math.min(this.span, 2), n = bars * 16, cell = (w - side - 8) / n, x = this.#canvas(this.paper, w, Math.max(this.sheet.clientHeight - 2, h * song.tracks.length + 8)), a = this.from_ * 16;
    this.geo = { side, cell, h, n, a }; x.font = '14px Outfit,sans-serif'; x.textBaseline = 'middle';
    song.tracks.forEach((t, i) => {
      const y = 4 + i * h; if (i === this.cur) { x.fillStyle = '#2d221b'; x.fillRect(0, y, w, h); }
      x.fillStyle = this.colour(i); x.fillRect(4, y + 8, 4, h - 16); x.fillStyle = i === this.cur ? '#efe3cb' : '#bfab8d'; x.fillText(this.soundOf(t)?.name ?? t.sound, 16, y + h / 2, side - 24);
      const on = new Map(); for (const o of t.notes) if (o[0] >= a && o[0] < a + n) { const s = Math.floor(o[0] - a + 1e-6); on.set(s, Math.max(on.get(s) ?? 0, o[2])); }
      x.globalAlpha = this.silent(i) ? 0.4 : 1;
      for (let s = 0; s < n; s++) { const v = on.get(s), X = side + s * cell + (s % 4 ? 1 : 2); x.fillStyle = Math.floor(s / 4) % 2 ? '#2a1f18' : '#3a2c23'; x.beginPath(); x.roundRect(X, y + 3, cell - 3, h - 6, 4); x.fill(); if (v) { x.fillStyle = this.colour(i); const g = clamp(v, 0.15, 1) * (h - 6); x.beginPath(); x.roundRect(X, y + h - 3 - g, cell - 3, g, 4); x.fill(); } }
      x.globalAlpha = 1;
    });
  }
  #drawRoll() {
    const t = this.track, w = this.sheet.clientWidth, H = this.sheet.clientHeight - 2, h = 15, rows = Math.max(6, Math.floor((H - LANE) / h)), n = this.span * 16, cell = (w - KEYS) / n, a = this.from_ * 16, x = this.#canvas(this.paper, w, H), foot = rows * h;
    if (rows !== this.rows) { this.rows = rows; this.see(); }
    this.geo = { side: KEYS, cell, h, n, a, foot, H }; x.font = '12px Outfit,sans-serif'; x.textBaseline = 'middle';
    for (let r = 0; r < rows; r++) { const s = this.top - r, dark = BLACK.includes(((s % 12) + 12) % 12), y = r * h; x.fillStyle = dark ? '#17110e' : '#211813'; x.fillRect(KEYS, y, w, h - 1); x.fillStyle = dark ? '#1a120e' : '#d9ccb2'; x.fillRect(0, y, KEYS - 4, h - 1); if (s % 12 === 0) { x.fillStyle = s ? '#efe3cb30' : '#4cc7c780'; x.fillRect(KEYS, y + h - 1, w, 1); x.fillStyle = '#4a382d'; x.fillText(nameOf(s), 6, y + h / 2); } }
    const grid = this.snap && this.snap * cell > 7 ? this.snap : 1; for (let s = 0; s <= n + 1e-6; s += grid) { const q = Math.abs(s % 16) < 1e-6 ? '60' : Math.abs(s % 4) < 1e-6 ? '2c' : '10'; x.fillStyle = `#efe3cb${q}`; x.fillRect(KEYS + s * cell, 0, 1, H); }
    if (a + n > this.song.bars * 16) { x.fillStyle = '#110c09c0'; const X = KEYS + Math.max(0, this.song.bars * 16 - a) * cell; x.fillRect(X, 0, w, H); }
    x.fillStyle = '#110c09'; x.fillRect(0, foot, w, 1); x.fillStyle = '#bfab8d'; x.fillText('Loud', 6, foot + 14);
    if (!t) return;
    x.save(); x.beginPath(); x.rect(KEYS, 0, w - KEYS, H); x.clip();
    const ink = this.colour(this.cur);
    // The others faintly behind, to play along with.
    this.song.tracks.forEach((o, i) => { if (i === this.cur || this.silent(i) || !new Set(o.notes.map(n => n[1])).size || new Set(o.notes.map(n => n[1])).size < 3) return; x.fillStyle = this.colour(i) + '26'; for (const q of o.notes) if (q[0] < a + n && q[0] + this.long(o, q) > a && this.top - q[1] < rows) x.fillRect(KEYS + (q[0] - a) * cell, (this.top - q[1]) * h + 2, Math.max(3, this.long(o, q) * cell), h - 5); });
    for (const q of t.notes) {
      const long = this.long(t, q); if (q[0] >= a + n || q[0] + long <= a) continue;
      const X = KEYS + (q[0] - a) * cell, y = (this.top - q[1]) * h, W = Math.max(6, long * cell - 1), on = this.picked.has(q);
      if (y > -h && y < foot - 1) { x.globalAlpha = 0.45 + 0.55 * clamp(q[2], 0, 1); x.fillStyle = on ? '#fff3dc' : ink; x.beginPath(); x.roundRect(X, y + 1, W, h - 3, 3); x.fill(); x.globalAlpha = 1; x.fillStyle = '#110c0966'; x.fillRect(X + W - 4, y + 4, 1.5, h - 9); }
      const v = clamp(q[2] / 1.2, 0, 1) * (LANE - 12); x.fillStyle = on ? '#fff3dc' : ink; x.fillRect(X, H - v, 4, v); x.beginPath(); x.arc(X + 2, H - v, 4, 0, 7); x.fill();
    }
    if (this.lasso) { const l = this.lasso; x.strokeStyle = '#4cc7c7'; x.fillStyle = '#4cc7c722'; x.fillRect(l.x, l.y, l.w, l.h); x.strokeRect(l.x, l.y, l.w, l.h); }
    x.restore();
  }
  /** Every picture of the screen. */
  frame() {
    if (!this.on) return;
    if (this.#dirty) { this.#dirty = false; this.from_ = clamp(this.from_ ?? 0, 0, Math.max(0, this.song.bars - 1)); this.#drawMap(); this.view === 'steps' ? this.#drawSteps() : this.#drawRoll(); }
    const now = this.now(), bw = this.wide;
    this.head.style.transform = `translateX(${now / 16 * bw}px)`;
    const g = this.geo, X = (now - g.a) * g.cell; this.line.style.display = X >= 0 && X <= g.n * g.cell ? '' : 'none'; this.line.style.transform = `translateX(${g.side + X}px)`;
    const says = `${Math.floor(now / 16) + 1}.${Math.floor(now % 16 / 4) + 1}`; if (this.clock.textContent !== says) this.clock.textContent = says;
    if (this.playing) {
      // Without a loop the page turns with the song.
      const b = Math.floor(now / 16); if (!this.round && !this.hand && (b < this.from_ || b >= this.from_ + g.n / 16)) { this.from_ = b; this.redraw(); }
      if (!this.round) { const x = now / 16 * bw, l = this.list, see = l.clientWidth - SIDE; if (x < l.scrollLeft || x > l.scrollLeft + see - 20) l.scrollLeft = x - 40; }
    }
    if (this.peaks || this.lit) { [...this.names.children].forEach((r, i) => { const p = this.peaks?.[i] ?? 0, v = p > 0.001 ? clamp((20 * Math.log10(p) + 40) / 40, 0, 1).toFixed(2) : '0'; if (r.v !== v) r.style.setProperty('--v', r.v = v); }); this.lit = !!this.peaks; }
  }

  // The hand on the bars.
  #mapHand() {
    const at = e => { const r = this.map.getBoundingClientRect(); return [clamp(Math.floor((e.clientX - r.left) / this.wide), 0, this.song.bars - 1), clamp(Math.floor((e.clientY - r.top) / ROW), 0, this.song.tracks.length - 1)]; };
    let from = null;
    const drag = (c, whole) => {
      c.addEventListener('pointerdown', e => {
        if (e.button || !this.song.tracks.length) return; this.focus = 'bars'; c.setPointerCapture(e.pointerId); const [b, t] = at(e);
        from = e.shiftKey && !whole ? [this.sel.b0, this.sel.t0] : [b, whole ? 0 : t];
        if (whole) { const r = c.getBoundingClientRect(); this.sel = { ...this.sel, b0: b, b1: b + 1 }; if (!this.round) this.seek((e.clientX - r.left) / this.wide * 16); } else this.#mark(from, [b, t]);
        if (!whole) this.choose(t); this.follow();
      });
      c.addEventListener('pointermove', e => { if (!from) return; const [b, t] = at(e); if (whole) this.sel = { ...this.sel, b0: Math.min(from[0], b), b1: Math.max(from[0], b) + 1 }; else this.#mark(from, [b, t]); this.redraw(); });
      for (const w of ['pointerup', 'pointercancel']) c.addEventListener(w, () => { if (!from) return; from = null; this.follow(); if (!this.playing && this.round) this.at = this.sel.b0 * 16; this.send(); });
    };
    drag(this.map, false); drag(this.ruler, true);
    this.map.addEventListener('dblclick', () => { this.view = this.loops(this.track) || new Set(this.track?.notes.map(n => n[1])).size > 1 ? 'roll' : this.view; this.panel(); this.follow(); });
  }
  #mark([b, t], [c, u]) { this.sel = { b0: Math.min(b, c), b1: Math.max(b, c) + 1, t0: Math.min(t, u), t1: Math.max(t, u) + 1 }; }

  // The hand on the notes.
  #paperHand() {
    const c = this.paper, spot = e => { const r = c.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top, g = this.geo; return { x, y, step: g.a + (x - g.side) / g.cell, semi: this.top - Math.floor(y / g.h), row: Math.floor((y - 4) / g.h) }; };
    const hold = v => this.snap ? Math.floor(v / this.snap + 1e-6) * this.snap : v, near = v => this.snap ? Math.round(v / this.snap) * this.snap : v;
    const under = p => [...this.track.notes].reverse().find(n => n[1] === p.semi && p.step >= n[0] && p.step <= n[0] + Math.max(6 / this.geo.cell, this.long(this.track, n)));
    const end = n => n[0] + Math.max(6 / this.geo.cell, this.long(this.track, n));
    let h = null;
    c.addEventListener('contextmenu', e => e.preventDefault());
    c.addEventListener('pointerdown', e => {
      if (!this.track) return; c.focus({ preventScroll: true }); c.setPointerCapture(e.pointerId); this.focus = 'notes';
      const p = spot(e), g = this.geo, before = this.snapshot(), wipe = e.button === 2;
      if (this.view === 'steps') {
        if (p.row < 0 || p.row >= this.song.tracks.length) return;
        this.choose(p.row); if (p.x < g.side) return this.hear(0);
        const s = Math.floor((p.x - g.side) / g.cell); if (s < 0 || s >= g.n || g.a + s >= this.song.bars * 16) return;
        const here = this.track.notes.filter(n => Math.floor(n[0] - g.a + 1e-6) === s);
        h = { how: 'step', before, y: p.y, here, was: here.map(n => n[2]), had: here.length > 0, put: !here.length && !wipe, done: new Set([s]) };
        if (h.put) { const n = [g.a + s, 0, 0.9, 1]; if (this.track.notes.some(o => o[4]?.hold != null)) this.setLong(this.track, n, this.long(this.track, [0, 0, 1])); this.track.notes.push(n); h.here = [n]; h.was = [0.9]; this.hear(0, 0.9); }
        else if (wipe) { this.track.notes = this.track.notes.filter(n => !here.includes(n)); h.gone = true; }
        this.redraw(); return;
      }
      if (p.x < g.side) { h = { how: 'keys' }; return this.hear(p.semi); }
      if (p.y > g.foot) { h = { how: 'loud', before }; return louder(p); }
      const n = under(p);
      if (wipe) { h = { how: 'wipe', before }; if (n) this.track.notes = this.track.notes.filter(o => o !== n); return this.redraw(); }
      if (e.shiftKey && !n) { h = { how: 'lasso', x: p.x, y: p.y }; return; }
      if (n) {
        if (e.shiftKey) { this.picked.has(n) ? this.picked.delete(n) : this.picked.add(n); return this.redraw(); }
        if (!this.picked.has(n)) this.picked = new Set([n]);
        const stretch = (end(n) - p.step) * g.cell < Math.min(8, this.long(this.track, n) * g.cell / 3);
        h = { how: stretch ? 'stretch' : 'move', before, p, n, was: [...this.picked].map(o => [o, o[0], o[1], this.long(this.track, o)]), semi: n[1] }; this.hear(n[1], n[2]);
      } else {
        if (p.step >= this.song.bars * 16 || p.step < 0) return;
        const o = [+hold(p.step).toFixed(4), p.semi, 0.8, this.last]; this.track.notes.push(o); if (this.holds(this.track)) this.setLong(this.track, o, this.last);
        this.picked = new Set([o]); h = { how: 'move', before, p, n: o, was: [[o, o[0], o[1], this.long(this.track, o)]], semi: p.semi }; this.hear(p.semi);
      }
      this.redraw();
    });
    const louder = p => { const g = this.geo, v = +clamp((g.H - p.y) / (LANE - 12) * 1.2, 0.05, 1.2).toFixed(2), all = this.track.notes.filter(n => Math.abs(n[0] - p.step) * g.cell < 6 && (!this.picked.size || this.picked.has(n) || !this.track.notes.some(o => this.picked.has(o) && Math.abs(o[0] - p.step) * g.cell < 6))); for (const n of all) n[2] = v; this.redraw(); };
    c.addEventListener('pointermove', e => {
      const p = spot(e), g = this.geo;
      if (!h) { const n = this.view === 'roll' && this.track && p.x > g.side && p.y < g.foot ? under(p) : null; c.style.cursor = this.view === 'steps' || p.x < g.side ? 'pointer' : p.y > g.foot ? 'ns-resize' : !n ? 'crosshair' : (end(n) - p.step) * g.cell < Math.min(8, this.long(this.track, n) * g.cell / 3) ? 'ew-resize' : 'grab'; return; }
      this.hand = true;
      if (h.how === 'step' && !h.gone) { const d = (h.y - p.y) / 60; if (Math.abs(d) > 0.08 || h.turned) { h.turned = true; h.here.forEach((n, i) => { n[2] = +clamp(h.was[i] + d, 0.05, 1.2).toFixed(2); }); } }
      if (h.how === 'wipe') { const n = under(p); if (n) this.track.notes = this.track.notes.filter(o => o !== n); }
      if (h.how === 'loud') louder(p);
      if (h.how === 'lasso') { const l = this.lasso = { x: Math.min(h.x, p.x), y: Math.min(h.y, p.y), w: Math.abs(p.x - h.x), h: Math.abs(p.y - h.y) }; this.picked = new Set(this.track.notes.filter(n => { const x = g.side + (n[0] - g.a) * g.cell, y = (this.top - n[1]) * g.h; return x < l.x + l.w && x + this.long(this.track, n) * g.cell > l.x && y < l.y + l.h && y + g.h > l.y; })); }
      if (h.how === 'move') { const ds = near(p.step - h.p.step), dy = p.semi - h.p.semi, least = Math.min(...h.was.map(w => w[1])); for (const [n, s, y] of h.was) { n[0] = +clamp(s + Math.max(ds, -least), 0, this.song.bars * 16 - 0.05).toFixed(4); n[1] = clamp(y + dy, -60, 60); } if (h.n[1] !== h.semi) { h.semi = h.n[1]; this.hear(h.semi, h.n[2]); } }
      if (h.how === 'stretch') { const d = near(p.step - h.p.step); for (const [n, , , l] of h.was) this.setLong(this.track, n, Math.max(this.snap || 0.1, l + d)); this.last = Math.max(this.snap || 0.1, this.long(this.track, h.n)); }
      this.redraw();
    });
    const up = () => {
      if (!h) return; const o = h; h = null; this.hand = false; this.lasso = null;
      // A click on a full box empties it; a drag has only changed how loud it is.
      if (o.how === 'step' && o.had && !o.turned && !o.gone) this.track.notes = this.track.notes.filter(n => !o.here.includes(n));
      if (o.before) this.changed(o.before); else this.redraw();
    };
    c.addEventListener('pointerup', up); c.addEventListener('pointercancel', up);
    c.addEventListener('wheel', e => {
      const side = e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY), d = Math.sign(e.deltaX || e.deltaY);
      if (this.view === 'steps' && !side && !e.ctrlKey) return;
      e.preventDefault();
      if (e.ctrlKey) { const all = [1, 2, 4, 8]; this.span = all[clamp(all.indexOf(this.span) + d, 0, 3)]; this.panel(); } else if (side) this.from_ = clamp(this.from_ + d, 0, this.song.bars - 1); else this.top = clamp(this.top - d * 2, -30, 66);
      this.redraw();
    }, { passive: false });
  }
  /** True if the key was for the song. */
  key(e) {
    if (typed(e.target)) return false;
    const k = e.key.toLowerCase(), t = this.track, notes = this.focus === 'notes' && this.view === 'roll', ctrl = e.ctrlKey || e.metaKey;
    const some = [...this.picked].filter(n => t?.notes.includes(n));
    if (k === ' ') { if (!e.repeat) this.playing ? this.stop() : this.play(); }
    else if (k === 'home') this.seek(this.bars()?.[0] ?? 0);
    else if (!ctrl && k === 'l') this.setRound(!this.round);
    else if (k === 'delete' || k === 'backspace') { if (notes && some.length) this.edit(() => { t.notes = t.notes.filter(n => !this.picked.has(n)); this.picked.clear(); }); else if (!notes) this.bars_('clear'); }
    else if (ctrl && k === 'a' && notes) { this.picked = new Set(t.notes); this.redraw(); }
    else if (ctrl && k === 'd') { if (notes && some.length) this.edit(() => { const a = Math.min(...some.map(n => n[0])), b = Math.max(...some.map(n => n[0] + this.long(t, n))), by = Math.max(1, Math.ceil((b - a) / 4 - 0.01) * 4), more = some.filter(n => n[0] + by < this.song.bars * 16).map(n => { const c = copy(n); c[0] += by; return c; }); t.notes.push(...more); this.picked = new Set(more); }); else this.bars_('again'); }
    else if (ctrl && (k === 'c' || k === 'x')) { if (notes && some.length) { const a = Math.floor(Math.min(...some.map(n => n[0])) / 16) * 16; this.few = some.map(n => { const c = copy(n); c[0] -= a; return c; }); if (k === 'x') this.edit(() => { t.notes = t.notes.filter(n => !this.picked.has(n)); }); this.toast(`${some.length} notes copied. They are laid into the first bar you see.`); } else this.bars_(k === 'c' ? 'copy' : 'cut'); }
    else if (ctrl && k === 'v') { if (notes && this.few) this.edit(() => { const more = this.few.map(n => { const c = copy(n); c[0] += this.from_ * 16; return c; }).filter(n => n[0] < this.song.bars * 16); t.notes.push(...more); this.picked = new Set(more); }); else this.bars_('paste'); }
    else if (notes && some.length && k.startsWith('arrow')) { const up = { arrowup: 1, arrowdown: -1 }[k], by = { arrowright: 1, arrowleft: -1 }[k]; this.edit(() => { for (const n of some) { if (up) n[1] = clamp(n[1] + up * (e.shiftKey ? 12 : 1), -60, 60); if (by) n[0] = clamp(+(n[0] + by * (this.snap || 0.25)).toFixed(4), 0, this.song.bars * 16 - 0.05); } }); if (up) this.hear(some[0][1]); }
    else return false;
    e.preventDefault(); return true;
  }
  /** The whole song as a file, worked out beside the page. */
  wav() {
    const wrong = this.fault(); if (wrong) return this.toast(wrong);
    if (this.mixing) return; this.mixing = true;
    const w = new Worker(new URL('./song-worker.js', import.meta.url), { type: 'module' }), parts = [], done = () => { w.terminate(); this.mixing = false; this.wav_.textContent = 'WAV'; };
    w.onerror = e => { done(); this.toast(`Not made: ${e.message}`); };
    w.onmessage = ({ data: p }) => {
      if (p.wrong) { done(); return this.toast(`Not made: ${p.wrong}`); }
      if (!p.over) { parts.push(p); this.wav_.textContent = `${Math.round(p.at / p.of * 100)}%`; return; }
      done(); const n = parts.reduce((s, p) => s + p.left.length, 0), left = new Float32Array(n), right = new Float32Array(n); let i = 0; for (const p of parts) { left.set(p.left, i); right.set(p.right, i); i += p.left.length; }
      this.give(`${this.file ?? 'song'}.wav`, new Blob([toWav({ rate: 48000, left, right })], { type: 'audio/wav' }));
    };
    this.near().then(() => w.postMessage({ bytes: this.out.bytes, song: { ...neatSong(this.song), ...(this.song.moods && { moods: this.song.moods.map(m => ({ ...m, at: this.feels(m) })) }) }, sounds: Object.fromEntries(this.#used().map(s => [s.file, s.sound])), rate: 48000 }), e => { done(); this.toast(`Not made: ${e.message}`); });
  }
}
