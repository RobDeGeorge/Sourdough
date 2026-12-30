// Invents a sound by chance, but with sense: each kind is put together from parts that suit it. Heard once in silence and set to a proper loudness.
import { render } from './engine.js';

export const KINDS = { anything: 'Anything', laser: 'Laser', impact: 'Impact', magic: 'Magic', engine: 'Engine', creature: 'Creature', metal: 'Metal', interface: 'Interface', ambience: 'Ambience' };
const FIRST = { laser: 'Wild Neon Tiny Angry Cold Twin Solar Bent'.split(' '), impact: 'Heavy Hollow Broken Far Sudden Deep Dusty Iron'.split(' '), magic: 'Silver Drowned Gentle Forgotten Burning Violet Moon Hidden'.split(' '), engine: 'Lazy Humming Star Rusty Glass Singing Night Restless'.split(' '), creature: 'Shy Hungry Giant Sleepy Swamp Curious Old Tin'.split(' '), metal: 'Bent Cracked Temple Cold Long Loose Copper Buried'.split(' '), interface: 'Small Bright Polite Round Quick Clear Soft Glassy'.split(' '), ambience: 'Lost Endless Quiet Sunken Alien Frozen Empty Dreaming'.split(' ') };
const LAST = { laser: 'bolt ray zap beam sting lance'.split(' '), impact: 'blast thud crash burst slam boom'.split(' '), magic: 'spell charm bloom hex wish spark'.split(' '), engine: 'drive engine motor thruster reactor sail'.split(' '), creature: 'beast critter howler crawler thing lurker'.split(' '), metal: 'bell plate gong pipe hull chain'.split(' '), interface: 'blip tick chime click ping note'.split(' '), ambience: 'cavern planet station deep field hall'.split(' ') };
// Major pentatonic and minor: what is tuned to these gets along.
const STEPS = [0, 2, 3, 5, 7, 9, 12];

/** A sound of one kind, not yet weighed. `roll` gives numbers from 0 to 1. */
function dream(core, kind, roll) {
  const between = (a, b) => a + (b - a) * roll(), log = (a, b) => a * (b / a) ** roll(), one = list => list[Math.floor(roll() * list.length)], maybe = p => roll() < p;
  const knobs = {}, routes = [];
  let layers = 0;
  const layer = o => { if (layers === core.list.layers) return 0; layers++; for (const [k, v] of Object.entries(o)) if (v !== undefined) knobs[`${layers}.${k}`] = v; return layers; };
  const route = (from, to, by) => routes.push({ from, to, by: +by.toFixed(3) });
  const tables = core.by['1.table'].choices, warps = core.by['1.warp'].choices;
  const wave = (pitch, o) => layer({ kind: 'wave', table: one(tables), place: between(0.05, 0.8), warp: maybe(0.45) ? one(warps) : undefined, warp_by: between(0.05, 0.5), voices: 1 + Math.floor(roll() * 9), detune: between(4, 30), fan: between(0, 0.4), spread: between(0.4, 1), pitch, filter: 'ladder', cutoff: log(500, 6000), q: log(0.7, 3), heat: between(0, 0.5), ...o });
  const tone = (pitch, o) => layer({ kind: 'tone', shape: between(0, 1.2), pitch, ...o });
  const fm = (pitch, o) => layer({ kind: 'fm', ratio: maybe(0.5) ? one([0.5, 1, 2, 3, 4]) : between(0.6, 6), index: between(1, 9), index_fall: log(0.05, 0.8), index_rest: between(0, 0.5), pitch, ...o });
  const noise = (o) => layer({ kind: 'noise', color: between(0.2, 0.95), spread: between(0.6, 1), filter: one(['low', 'band', 'band', 'high', 'comb']), cutoff: log(250, 5000), q: log(0.6, 4), ...o });
  const sparks = (o) => layer({ kind: 'sparks', pitch: log(500, 5000), color: between(0, 1), rate: log(8, 300), spark: log(0.002, 0.1), scatter: between(3, 28), spread: 1, ...o });
  const struck = (pitch, o) => layer({ kind: 'struck', material: between(0, 3), ring: log(0.15, 3), bright: between(0.3, 1), pitch, ...o });
  const space = (much, size) => Object.assign(knobs, { 'depth.mix': between(0.15, 0.45) * much, 'depth.size': size * between(0.6, 1), 'room.size': size, 'room.decay': log(0.4, 1.2) * (1 + 4 * size * much) });
  const extra = p => { if (maybe(p)) Object.assign(knobs, { 'chorus.mix': between(0.15, 0.45), 'chorus.rate': log(0.15, 1.5) }); if (maybe(p)) Object.assign(knobs, { 'phaser.mix': between(0.2, 0.6), 'phaser.rate': log(0.06, 2), 'phaser.at': log(300, 2500) }); if (maybe(p)) Object.assign(knobs, { 'echo.mix': between(0.1, 0.35), 'echo.time': log(0.06, 0.4), 'echo.feedback': between(0.2, 0.55) }); if (maybe(p * 0.4)) Object.assign(knobs, { 'swirl.mix': between(0.2, 0.6), 'swirl.rate': log(0.05, 3) }); if (maybe(p * 0.25)) knobs['crush.bits'] = between(5, 10); };
  const drift = () => { for (const n of [1, 2, 3]) Object.assign(knobs, { [`lfo${n}.shape`]: maybe(0.65) ? 'wander' : one(['sine', 'triangle', 'saw', 'steps']), [`lfo${n}.rate`]: [log(0.05, 0.4), log(0.4, 3), log(3, 24)][n - 1] }); };
  const root = 440 * 2 ** ((Math.floor(roll() * 12) - 33) / 12), note = (octave = 0) => root * 2 ** (octave + one(STEPS) / 12);
  const vary = (p, l) => Object.assign(knobs, { vary_pitch: between(0.2, p), vary_level: between(0, l) });
  let inputs;

  if (kind === 'laser') {
    const time = log(0.08, 0.5), fall = -between(12, 50) * (maybe(0.12) ? -0.5 : 1), from = log(700, 4500), o = { bend: fall, bend_time: time * between(0.5, 1.2), attack: 0.001, decay: time * between(1.2, 2.5), level: -5, drive: between(0, 0.4) };
    maybe(0.5) ? fm(from, o) : wave(from, o);
    if (maybe(0.6)) wave(from * one([0.5, 0.75, 1.5, 2]), { ...o, level: -13, decay: o.decay * 1.3, room: 0.3 });
    noise({ color: 1, filter: 'high', cutoff: log(1500, 5000), attack: 0.0004, decay: log(0.02, 0.09), level: between(-16, -9) });
    if (maybe(0.7)) tone(log(90, 170), { bend: -between(10, 22), bend_time: 0.08, attack: 0.001, decay: between(0.12, 0.35), level: -8 });
    if (maybe(0.4)) sparks({ attack: 0.02, decay: time * 2, level: -20, room: 0.4 });
    space(0.7, between(0.2, 0.7)); extra(0.25); vary(1.5, 1.5);
  } else if (kind === 'impact') {
    const long = log(0.3, 2.4);
    tone(log(70, 170), { bend: -between(10, 26), bend_time: log(0.04, 0.2), attack: 0.001, decay: long * 0.6, drive: between(0.1, 0.6), level: -5 });
    noise({ filter: 'low', cutoff: log(1800, 9000), cutoff_bend: -between(1.5, 5), cutoff_time: long * 0.4, attack: 0.001, decay: long, drive: between(0, 0.6), level: -4, room: 0.3 });
    if (maybe(0.7)) struck(log(80, 900), { level: between(-15, -7), room: 0.4 });
    if (maybe(0.7)) sparks({ color: between(0.5, 1), spark: log(0.002, 0.02), delay: between(0, 0.1), attack: 0.01, decay: long * 1.2, level: between(-20, -11), room: 0.3 });
    if (maybe(0.4)) noise({ color: 1, filter: 'high', cutoff: 2500, attack: 0.0004, decay: 0.04, level: -9 });
    space(1, between(0.4, 1)); extra(0.12); vary(3, 2);
    Object.assign(knobs, { 'depth.weight': between(0.1, 0.6), 'bands.mix': between(0, 0.5) });
  } else if (kind === 'magic') {
    const many = 2 + Math.floor(roll() * 3), gap = log(0.05, 0.2), up = maybe(0.7), notes = Array.from({ length: many }, () => note(1)).sort((a, b) => up ? a - b : b - a);
    notes.forEach((p, i) => { const o = { delay: i * gap, attack: 0.008, decay: between(0.6, 1.8), level: -9, room: 0.5 }; maybe(0.6) ? wave(p, { table: one(['glass', 'choir', 'hollow', 'basics']), ...o }) : maybe(0.5) ? struck(p, { ...o, material: between(0.8, 3), decay: undefined, attack: undefined }) : fm(p, o); });
    wave(note(0), { table: one(['choir', 'voices', 'hollow']), attack: between(0.1, 0.6), decay: between(1, 2.4), bend: maybe(0.4) ? between(-12, 12) : 0, bend_time: 0.8, level: -13, room: 0.6 });
    sparks({ color: between(0, 0.2), pitch: note(4), spark: log(0.04, 0.15), rate: log(15, 90), scatter: 12, attack: between(0.02, 0.4), decay: between(1, 2.6), level: between(-24, -17), room: 0.8 });
    space(1, between(0.7, 1)); extra(0.5); vary(0.5, 1); knobs['out.low_cut'] = 70;
  } else if (kind === 'engine' || kind === 'ambience') {
    const engine = kind === 'engine', slow = engine ? 0.6 : 2, on = (o = {}) => ({ sustain: 1, attack: slow * between(0.6, 1.6), release: slow * between(0.8, 1.8), ...o }), deep = root / one([1, 2]);
    knobs.loops = 'yes'; knobs.ease = between(0.2, 0.6); drift();
    const parts = [wave(deep, on({ cutoff: log(200, 700), level: -9 })), wave(note(engine ? 0 : 1), on({ level: engine ? -16 : -22, cutoff: log(500, 2500), voices: 4 + Math.floor(roll() * 7), room: engine ? 0.2 : 0.5 }))];
    const air = noise(on({ level: between(-26, -14), filter: one(['low', 'band', 'band', 'comb']), room: 0.2 }));
    if (maybe(0.7)) parts.push(maybe(0.5) ? tone(deep, on({ level: -13 })) : fm(note(1), on({ level: -26, index: between(0.5, 3), index_rest: 1, room: 0.3 })));
    const bits = maybe(engine ? 0.5 : 0.85) ? sparks(on({ rate: log(1.5, 25), level: between(-32, -22), room: 0.6 })) : 0;
    route('lfo1', '1.place', between(0.08, 0.3)); route('lfo1', '2.cutoff', between(0.05, 0.16)); route('lfo2', '2.place', between(0.08, 0.3)); route('lfo2', `${air}.level`, between(0.03, 0.1)); route('lfo1', `${air}.cutoff`, between(0.05, 0.18)); route('lfo3', '1.level', between(0.01, 0.05));
    if (engine) {
      inputs = [{ name: 'power', at: 0.5, about: 'the throttle' }];
      const up = between(0.03, 0.12);
      for (const n of parts) route('power', `${n}.pitch`, up);
      route('power', 'level', 0.15); route('power', '1.cutoff', between(0.15, 0.3)); route('power', '2.cutoff', between(0.12, 0.28)); route('power', '2.level', between(0.05, 0.15)); route('power', `${air}.level`, between(0.05, 0.2)); route('power', `${air}.cutoff`, between(0.05, 0.2)); if (bits) route('power', `${bits}.rate`, 0.2);
      Object.assign(knobs, { 'depth.weight': between(0.1, 0.5), 'bands.mix': between(0, 0.4) });
    }
    space(1, engine ? between(0.4, 0.8) : between(0.75, 1)); extra(0.45);
  } else if (kind === 'creature') {
    const size = roll(), low = 900 * (55 / 900) ** size, long = log(0.15, 0.5) * (1 + 3 * size), o = { attack: 0.02 + 0.1 * size, sustain: between(0.6, 1), release: 0.08 + 0.7 * size };
    knobs.hold = long; drift(); Object.assign(knobs, { 'lfo1.shape': 'wander', 'lfo1.rate': between(1, 4) / long, 'lfo3.rate': log(12, 32) });
    wave(low, { ...o, table: one(['voices', 'voices', 'growl', 'choir']), filter: 'vowel', cutoff: log(120, 6000), q: between(1.5, 3), voices: 1 + Math.floor(1 + size * 4), bend: between(-9, 7), bend_time: long, warp: size > 0.5 ? 'fm' : undefined, level: -4, drive: 0.4 * size, room: 0.2 });
    if (size > 0.45) wave(low * one([0.5, 0.67, 1]), { ...o, table: 'growl', level: -9, bend: between(-8, 2), bend_time: long }); else tone(low * 2, { ...o, level: -16 });
    if (maybe(0.7)) noise({ ...o, filter: 'band', cutoff: Math.min(6000, low * between(3, 9)), level: between(-20, -11), room: 0.2 });
    route('lfo1', '1.pitch', between(0.01, 0.09)); route('lfo1', '1.cutoff', between(0.1, 0.35)); route('lfo2', '1.place', between(0.1, 0.4)); route('lfo3', '1.level', between(0.02, 0.12)); if (size > 0.45) route('lfo3', '2.level', between(0.03, 0.12));
    space(0.8, 0.3 + 0.6 * size); extra(0.15); vary(4, 2); knobs.vary_time = 0.2;
  } else if (kind === 'metal') {
    const p = log(90, 1300), ring = log(0.4, 5);
    struck(p, { material: between(1.6, 3), ring, level: -5, room: 0.4 }); struck(p * between(1.3, 2.9), { material: between(1.6, 3), ring: ring * 0.7, delay: between(0, 0.02), level: -10, room: 0.4 });
    if (maybe(0.6)) fm(p * 2, { ratio: between(1.2, 5.5), attack: 0.001, decay: ring * 0.5, level: -16, room: 0.4 });
    if (maybe(0.5)) wave(p / 2, { table: 'metal', attack: 0.004, decay: ring * 0.7, filter: 'comb', cutoff: p, level: -14, room: 0.3 });
    noise({ color: 0.95, filter: 'high', cutoff: 2500, attack: 0.0004, decay: 0.03, level: -13 });
    space(1, between(0.4, 1)); extra(0.2); vary(3, 2.5);
  } else {
    const many = 1 + Math.floor(roll() * 3), gap = between(0.05, 0.12), short = log(0.04, 0.3), p = [note(2), note(2), note(2)].sort((a, b) => a - b);
    if (maybe(0.35)) p.reverse();
    for (let i = 0; i < many; i++) { const o = { delay: i * gap, attack: 0.002, decay: short * (i === many - 1 ? 2 : 1), level: -7, room: 0.2 }; maybe(0.4) ? tone(p[i], o) : maybe(0.5) ? fm(p[i], { ...o, index: between(0.3, 2.5), ratio: one([1, 2, 3, 4]) }) : wave(p[i], { ...o, voices: 1 + Math.floor(roll() * 3), warp: undefined }); }
    if (maybe(0.5)) noise({ color: 1, filter: 'high', cutoff: 4000, attack: 0.0005, decay: 0.012, level: -20 });
    space(0.5, between(0.1, 0.5)); extra(0.15); knobs['out.low_cut'] = 150;
  }
  const word = l => l[kind][Math.floor(roll() * l[kind].length)];
  return { name: `${word(FIRST)} ${word(LAST)}`, tags: [kind, ...(knobs.loops ? ['loop'] : [])], knobs, ...(routes.length && { routes }), ...(inputs && { inputs }) };
}

/** Invents until one can be heard: neither silent nor over at once. */
export function invent(core, kind = 'anything', roll = Math.random) {
  if (!Object.hasOwn(KINDS, kind)) throw new Error(`no such kind: ${kind}; there are ${Object.keys(KINDS).join(', ')}`);
  const all = Object.keys(KINDS).slice(1), pick = kind === 'anything' ? all[Math.floor(roll() * all.length)] : kind;
  let best = null;
  for (let i = 0; i < 6; i++) {
    const sound = dream(core, pick, roll), loops = !!sound.knobs.loops;
    for (const [id, v] of Object.entries(sound.knobs)) if (typeof v === 'number') { const k = core.by[id]; sound.knobs[id] = +Math.min(k.max, Math.max(k.min, v)).toPrecision(4); }
    // At full throttle, where it is loudest.
    const a = render(core, sound, { held: 1.5, longest: 3, inputs: { power: 1 } });
    let peak = 0, sum = 0, loud = 0;
    for (let j = 0; j < a.left.length; j++) { const v = Math.max(Math.abs(a.left[j]), Math.abs(a.right[j])); peak = Math.max(peak, v); sum += v * v; if (v > 0.03) loud++; }
    if (!(peak > 0)) continue;
    const rms = Math.sqrt(sum / a.left.length), by = Math.min(-2.5 - 20 * Math.log10(peak), loops ? -15 - 20 * Math.log10(rms) : 99);
    sound.knobs.level = +Math.min(12, Math.max(-40, by)).toFixed(1);
    best = sound;
    if (by < 12 && loud > 0.03 * a.rate) break;
  }
  return best;
}
