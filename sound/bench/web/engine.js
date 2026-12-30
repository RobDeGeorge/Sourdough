// The synth core (core/, in Rust) as WebAssembly. The same file runs in the page, in its audio thread, and in Node.

/** One player with its own memory of what it plays. */
export class Desk {
  constructor(core, rate, seed = 1) { this.core = core; this.x = core.x; this.at = this.x.open(rate, seed); this.rate = rate; }
  /** Throws, in words, if the sound is not a proper one. */
  load(sound) { this.core.check(sound, this.at); }
  turn(knob, value) { this.x.turn(this.at, knob, value); }
  input(i, value) { this.x.input(this.at, i, value); }
  start(semitones = 0, loud = 1) { this.x.start(this.at, semitones, loud); }
  stop() { this.x.stop(this.at); }
  cut() { this.x.cut(this.at); }
  heard(layer) { return this.x.heard(this.at, layer); }
  get sounds() { return !!this.x.sounds(this.at); }
  /** At most 4096 samples. Copy them if you want to keep them. */
  render(many) {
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
  wave(table, place, warp, by) { return new Float32Array(this.x.memory.buffer, this.x.picture(table, place, warp, by), 256).slice(); }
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
