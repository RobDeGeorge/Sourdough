// The synth core (core/, in Rust) as WebAssembly. The same file runs in the page, in its audio thread, and in Node.

/** One player with its own memory of what it plays. */
export class Desk {
  constructor(core, rate, seed = 1) { this.core = core; this.x = core.x; this.at = this.x.open(rate, seed); this.rate = rate; }
  /** Throws, in words, if the sound is not a proper one. */
  load(sound) { this.core.check(sound, this.at); this.loops = this.core.value(sound, 'loops') > 0; }
  turn(knob, value) { this.x.turn(this.at, knob, value); }
  input(i, value) { this.x.input(this.at, i, value); }
  start(semitones = 0, loud = 1) { this.x.start(this.at, semitones, loud); }
  /** The song it plays in: a recording that has a tempo follows. */
  tempo(bpm) { this.x.tempo(this.at, bpm); }
  /** Right after `start`: so many seconds of the recording are over already. */
  skip(seconds) { this.x.skip(this.at, seconds); }
  stop() { this.again = null; this.x.stop(this.at); }
  cut() { this.again = null; this.x.cut(this.at); }
  /** Plays it again and again, so many seconds apart. What goes on by itself is let go in between. */
  repeat(every, semitones = 0) {
    const first = !this.again;
    this.again = { every: Math.max(0.03, every), semitones, since: first ? 0 : this.again.since, held: first || this.again.held };
    if (first) this.start(semitones);
  }
  #tick(seconds) {
    const a = this.again;
    a.since += seconds;
    if (a.held && a.since >= a.every * 0.6) { a.held = false; if (this.loops) this.x.stop(this.at); }
    if (a.since >= a.every) { a.since %= a.every; a.held = true; this.start(a.semitones); }
  }
  /** Where every knob stands at this moment, and what moves them: the inputs, the sources, how far round each wobble is. */
  get seen() { return new Float32Array(this.x.memory.buffer, this.x.seen(this.at), this.core.knobs.length).slice(); }
  get movers() { return new Float32Array(this.x.memory.buffer, this.x.movers(this.at), this.core.list.inputs + this.core.list.sources.length + 3).slice(); }
  heard(layer) { return this.x.heard(this.at, layer); }
  get sounds() { return !!this.x.sounds(this.at); }
  /** At most 4096 samples. Copy them if you want to keep them. */
  render(many) {
    if (this.again) this.#tick(many / this.rate);
    const at = this.x.render(this.at, many);
    return [new Float32Array(this.x.memory.buffer, at, many), new Float32Array(this.x.memory.buffer, at + many * 4, many)];
  }
  close() { this.x.close(this.at); this.at = 0; }
}

export class Core {
  constructor(module) {
    this.x = new WebAssembly.Instance(module, {}).exports;
    const n = this.x.knobs();
    // TextDecoder is missing in the audio thread.
    this.list = JSON.parse(this.#read(n));
    this.knobs = [...this.list.whole];
    for (let i = 1; i <= this.list.layers; i++) for (const k of this.list.layer) this.knobs.push({ ...k, id: `${i}.${k.id}`, layer: i, own: k.id });
    this.knobs.forEach((k, i) => { k.at = i; });
    this.by = Object.fromEntries(this.knobs.map(k => [k.id, k]));
  }
  #read(n) {
    const b = new Uint8Array(this.x.memory.buffer, this.x.text_at(), n);
    let s = '';
    for (const c of b) s += String.fromCharCode(c);
    return decodeURIComponent(escape(s));
  }
  check(sound, desk = 0) {
    const s = unescape(encodeURIComponent(JSON.stringify(sound)));
    const at = this.x.text(s.length);
    const b = new Uint8Array(this.x.memory.buffer, at, s.length);
    for (let i = 0; i < s.length; i++) b[i] = s.charCodeAt(i);
    const wrong = this.x.load(desk);
    if (wrong) throw new Error(this.#read(wrong));
  }
  /** One round of a wave, 256 samples. */
  wave(table, place, warp, by) { const at = this.x.picture(table, place, warp, by); /* The memory may have grown just now: only then is it asked for. */ return new Float32Array(this.x.memory.buffer, at, 256).slice(); }
  /** The value of a knob in a sound, as a number. */
  value(sound, id) {
    const k = this.by[id], v = sound.knobs?.[id] ?? k.default;
    return typeof v === 'string' ? k.choices.indexOf(v) : v;
  }
  turned(id, value) { return this.x.turned(this.by[id].at, value); }
  valued(id, turn) { return this.x.valued(this.by[id].at, turn); }
}

/** A sound worked out to its end, faster than it is heard. What goes on until stopped is held for `held` seconds. */
export function render(core, sound, { rate = 48000, seed = 7, semitones = 0, held = 2.5, longest = 12, inputs = {} } = {}) {
  const desk = new Desk(core, rate, seed);
  try {
    desk.load(sound);
    (sound.inputs ?? []).forEach((o, i) => { if (inputs[o.name] != null) desk.input(i, inputs[o.name]); });
    const loops = core.value(sound, 'loops') > 0, most = Math.ceil(longest * rate), parts = [];
    let many = 0, let_go = false;
    desk.start(semitones, 1);
    while (many < most && (desk.sounds || !many)) {
      if (loops && !let_go && many >= held * rate) { desk.stop(); let_go = true; }
      const [l, r] = desk.render(1024);
      parts.push([l.slice(), r.slice()]);
      many += 1024;
    }
    const left = new Float32Array(many), right = new Float32Array(many);
    parts.forEach(([l, r], i) => { left.set(l, i * 1024); right.set(r, i * 1024); });
    return { rate, left, right };
  } finally { desk.close(); }
}
