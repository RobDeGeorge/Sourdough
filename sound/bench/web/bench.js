// What lies on the bench: one sound, who changed what, and the way back. The server keeps one of these for the page and the agents
// together; without a server the page keeps its own.

import { seconds } from './sample.js';

const clone = o => JSON.parse(JSON.stringify(o));
const tidy = v => Math.abs(v) >= 100 ? +v.toFixed(1) : +v.toPrecision(4);

/** A sound as it lies in a file: names first, and only knobs that were turned. */
export function neat(core, s) {
  const out = { name: String(s.name ?? 'New sound').slice(0, 60) };
  if (s.about) out.about = String(s.about).slice(0, 600);
  if (s.tags?.length) out.tags = s.tags.map(String).slice(0, 8);
  if (s.inputs?.length) out.inputs = s.inputs.map(i => ({ name: String(i.name), at: tidy(+i.at || 0), ...(i.about ? { about: String(i.about) } : {}) }));
  out.knobs = {};
  for (const k of core.knobs) {
    if (k.layer && core.value(s, `${k.layer}.kind`) === 0) continue;
    let v = s.knobs?.[k.id];
    if (v == null) continue;
    if (k.curve === 'choice') v = typeof v === 'number' ? k.choices[v] : v;
    else if (typeof v === 'number') v = k.curve === 'whole' ? Math.round(v) : k.own === 'from' ? +v.toFixed(4) : tidy(v);
    if (v !== (k.choices ? k.choices[k.default] : k.default)) out.knobs[k.id] = v;
  }
  // What the checker does not know must still reach it, or a slip would vanish without a word.
  for (const id of Object.keys(s.knobs ?? {})) if (!core.by[id]) out.knobs[id] = s.knobs[id];
  const routes = (s.routes ?? []).filter(r => r.by !== 0);
  if (routes.length) out.routes = routes.map(r => ({ from: r.from, to: r.to, by: +(+r.by).toFixed(3) }));
  const prints = Object.entries(s.prints ?? {}).filter(([n]) => core.value(s, `${n}.kind`) === 6 || !(n >= 1 && n <= 6));
  if (prints.length) out.prints = Object.fromEntries(prints);
  const samples = Object.entries(s.samples ?? {}).filter(([n]) => core.value(s, `${n}.kind`) === 9 || !(n >= 1 && n <= 6));
  if (samples.length) out.samples = Object.fromEntries(samples);
  const curves = Object.entries(s.curves ?? {}).filter(([id]) => !core.by[`${id}.shape`] || core.value(s, `${id}.shape`) >= 6);
  if (curves.length) out.curves = Object.fromEntries(curves.map(([id, points]) => [id, points.map(p => p.map(v => +(+v).toFixed(3)))]));
  if (s.stack?.length) out.stack = s.stack.map(o => ({ ...(o.from && { from: String(o.from) }), ...(o.level && { level: tidy(+o.level) }), ...(o.pitch && { pitch: tidy(+o.pitch) }), ...Object.fromEntries(['delay', 'every', 'loose', 'roam'].filter(k => o[k]).map(k => [k, tidy(+o[k])])), ...(o.when && { when: String(o.when) }), ...(o.off && { off: true }), sound: neat(core, o.sound) }));
  return out;
}

/** A saved sound as something to lay on another. What lay on it already comes along, each beside it. */
export function piled(file, sound, { level = 0, pitch = 0, delay = 0, ...again } = {}) {
  const { stack = [], ...alone } = clone(sound);
  return [{ from: file, level, pitch, delay, ...again, sound: alone }, ...stack.map(o => ({ ...o, level: Math.max(-60, Math.min(12, (o.level ?? 0) + level)), pitch: (o.pitch ?? 0) + pitch, delay: (o.delay ?? 0) + delay, ...(again.when && { when: again.when, every: 0 }) }))];
}

export const fileName = name => name.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '').slice(0, 48) || 'sound';

export class Bench {
  constructor(core, sound, file = null) {
    this.core = core;
    this.sound = neat(core, sound);
    core.check(this.sound);
    this.home = { file, saved: JSON.stringify(this.sound) };
    this.past = []; this.future = []; this.log = []; this.takes = {};
    this.rev = 1; this.heard = () => {};
  }
  state() {
    return { rev: this.rev, sound: this.sound, file: this.file, changed: JSON.stringify(this.sound) !== this.home.saved, undo: this.past.length, redo: this.future.length, log: this.log.slice(-40), takes: this.takes };
  }
  // A step back over an opened sound goes back to that sound's own file too, or it would be saved over another.
  #now() { return { sound: this.sound, home: this.home }; }
  #back({ sound, home }) { this.sound = sound; this.home = home; }
  get file() { return this.home.file; }
  /** Every change comes through here: checked first, so that what is wrong changes nothing. */
  #put(next, who, what, key = null) {
    next = neat(this.core, next);
    this.core.check(next);
    if (JSON.stringify(next) === JSON.stringify(this.sound)) return;
    const now = Date.now(), last = this.log.at(-1);
    // One long twist of a knob is one step back, not a hundred.
    const same = key && last?.key === key && last.who === who && now - last.when < 1500 && !this.future.length;
    if (!same) { this.past.push(this.#now()); if (this.past.length > 200) this.past.shift(); }
    else this.log.pop();
    this.future = [];
    this.sound = next;
    this.#say(who, what, key);
  }
  #say(who, what, key = null) {
    this.log.push({ who, what: String(what).slice(0, 300), when: Date.now(), key });
    if (this.log.length > 100) this.log.shift();
    this.rev++;
    this.heard();
  }
  #show(id, v) {
    const k = this.core.by[id];
    return `${id} ${v == null ? 'as at first' : typeof v === 'number' ? tidy(v) + (k?.unit ? ` ${k.unit}` : '') : v}`;
  }
  /** `{ "1.pitch": 440, "2.kind": "noise" }`; null puts a knob back. */
  knobs(all, who, why = '') {
    const next = clone(this.sound), ids = Object.keys(all);
    for (const id of ids) if (all[id] == null) delete next.knobs[id]; else next.knobs[id] = all[id];
    // A layer that is new has no knobs of an old one lying about: those went when it was switched off.
    this.#put(next, who, why || ids.slice(0, 6).map(id => this.#show(id, all[id])).join(', ') + (ids.length > 6 ? ` and ${ids.length - 6} more` : ''), ids.join());
  }
  routes(list, who, why) { this.#put({ ...clone(this.sound), routes: list }, who, why || (list.length ? 'what moves what: ' + list.map(r => `${r.from} → ${r.to}`).join(', ') : 'nothing moves by itself'), 'routes'); }
  inputs(list, who) {
    const names = list.map(i => i.name), next = clone(this.sound), old = (next.inputs ?? []).map(i => i.name);
    // Renamed in its place: its routes go along. Gone: they go too.
    const now = n => { const i = old.indexOf(n); return i < 0 || names.includes(n) ? n : list.length === old.length ? names[i] : null; };
    next.inputs = list;
    next.routes = (next.routes ?? []).map(r => ({ ...r, from: now(r.from) })).filter(r => r.from);
    // What waited for an input that is gone would now come at the start: it falls silent instead.
    if (next.stack) next.stack = next.stack.map(({ when, ...o }) => !when ? o : now(when) && names.includes(now(when)) ? { ...o, when: now(when) } : { ...o, off: true });
    this.#put(next, who, 'inputs: ' + (names.join(', ') || 'none'), 'inputs');
  }
  /** A wobble as it is drawn: points [when, how high], 0 to 1 and -1 to 1. */
  curve(id, points, who, why) {
    const next = clone(this.sound);
    if (!(this.core.value(next, `${id}.shape`) >= 6)) next.knobs[`${id}.shape`] = 'drawn';
    (next.curves ??= {})[id] = points;
    this.#put(next, who, why || `drew ${id}`, `curve ${id}`);
  }
  /** The sounds that lie on this one: a new list for the old. */
  stack(list, who, why) {
    const next = { ...clone(this.sound), stack: list }, had = (next.inputs ?? []).map(i => i.name);
    // What the game can turn in them, it turns by this sound's inputs of the same name, so those must be here.
    const old = new Set((this.sound.stack ?? []).map(o => o.sound.name));
    for (const o of list) if (!old.has(o.sound.name)) for (const i of o.sound.inputs ?? []) if (!had.includes(i.name) && had.length < this.core.list.inputs) { (next.inputs ??= []).push(clone(i)); had.push(i.name); }
    for (const { when } of list) if (when && !had.includes(when) && had.length < this.core.list.inputs) { (next.inputs ??= []).push({ name: when, at: 0 }); had.push(when); }
    this.#put(next, who, why || (list.length ? 'on top: ' + list.map(o => o.sound.name).join(', ') : 'nothing on top'), 'stack');
  }
  words({ name, about, tags }, who) { this.#put({ ...clone(this.sound), ...(name != null && { name }), ...(about != null && { about }), ...(tags && { tags }) }, who, `called "${name ?? this.sound.name}"`, 'words'); }
  print(layer, print, who) {
    const next = clone(this.sound);
    next.knobs[`${layer}.kind`] = 'print';
    (next.prints ??= {})[layer] = print;
    this.#put(next, who, `layer ${layer} is shaped by "${print.from}"`);
  }
  /** A layer plays recordings: `takes` as web/sample.js makes them. It rings to its end; with a sustain under 1 it falls as the decay says. */
  sample(layer, takes, who, more = false) {
    const next = clone(this.sound), was = this.core.value(next, `${layer}.kind`) === 9;
    if (!was) Object.assign(next.knobs, { [`${layer}.kind`]: 'sample', [`${layer}.attack`]: 0.0003, [`${layer}.sustain`]: 1, hold: Math.min(10, Math.max(this.core.value(next, 'hold'), ...takes.map(seconds))) });
    (next.samples ??= {})[layer] = [...(more && was ? next.samples[layer] ?? [] : []), ...takes];
    this.#put(next, who, `layer ${layer} plays "${takes[0]?.from}"${takes.length > 1 ? ` and ${takes.length - 1} more` : ''}`);
  }
  open(sound, file, who) {
    const next = neat(this.core, sound);
    this.core.check(next);
    this.past.push(this.#now()); this.future = [];
    this.sound = next; this.home = { file, saved: JSON.stringify(next) }; this.takes = {};
    this.#say(who, `opened "${next.name}"`);
  }
  whole(sound, who, why = 'the whole sound at once') { this.#put(clone(sound), who, why); }
  kept(file, who) { this.home.file = file; this.home.saved = JSON.stringify(this.sound); this.#say(who, `saved as ${file}`); }
  undo(who) { if (this.past.length) { this.future.push(this.#now()); this.#back(this.past.pop()); this.#say(who, 'one step back'); } }
  redo(who) { if (this.future.length) { this.past.push(this.#now()); this.#back(this.future.pop()); this.#say(who, 'one step forward'); } }
  take(slot, how, who) {
    if (!/^[A-D]$/.test(slot)) throw new Error('takes are called A, B, C and D');
    if (how === 'keep') { this.takes[slot] = clone(this.sound); this.#say(who, `kept as take ${slot}`); }
    else if (this.takes[slot]) this.#put(clone(this.takes[slot]), who, `back to take ${slot}`);
    else throw new Error(`nothing is kept as take ${slot}`);
  }
  /** Turns everything that is in use a little, by chance: a cousin of this sound. */
  shake(much, who) {
    const next = clone(this.sound), { core } = this;
    for (const k of core.knobs) {
      if (['choice', 'whole'].includes(k.curve) || k.id === 'level' || k.own === 'level' || k.id === 'out.low_cut') continue;
      if (k.layer) {
        const kind = core.list.layer[0].choices[core.value(next, `${k.layer}.kind`)];
        if (kind === 'off' || (k.for && !k.for.includes(kind))) continue;
      }
      // Only what was turned already, and the note: the rest is off for a reason.
      if (next.knobs[k.id] == null) continue;
      const by = (Math.random() + Math.random() - 1) * much * 0.5;
      next.knobs[k.id] = tidy(core.valued(k.id, core.turned(k.id, next.knobs[k.id]) + by));
    }
    this.#put(next, who, `shaken by ${Math.round(much * 100)}%`);
  }
  /** What comes from the page, by name. */
  act(o, who) {
    switch (o.act) {
      case 'knobs': return this.knobs(o.knobs, who, o.why);
      case 'routes': return this.routes(o.routes, who);
      case 'inputs': return this.inputs(o.inputs, who);
      case 'curve': return this.curve(o.id, o.points, who);
      case 'stack': return this.stack(o.stack, who, o.why);
      case 'words': return this.words(o, who);
      case 'print': return this.print(o.layer, o.print, who);
      case 'sample': return this.sample(o.layer, o.takes, who, o.more);
      case 'whole': return this.whole(o.sound, who, o.why);
      case 'take': return this.take(o.slot, o.how, who);
      case 'shake': return this.shake(Math.min(1, Math.max(0, +o.much || 0.2)), who);
      case 'undo': return this.undo(who);
      case 'redo': return this.redo(who);
      default: throw new Error(`nobody knows how to ${o.act}`);
    }
  }
}
