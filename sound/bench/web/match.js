// Turns knobs by itself until a sound comes as near a reference as they can bring it.
// Evolution with a step of its own for every knob (separable CMA-ES): it needs no slope, only "nearer" or "farther".
import { render } from './engine.js';
import { apart, picture, level, portrait, score } from './measure.js';

const NEVER = new Set(['pan', 'spread', 'room', 'level', 'delay', 'drift']);

/** The knobs worth turning in this sound, if nobody says which. */
export function worth(core, sound) {
  const out = [], kinds = core.list.layer[0].choices;
  const on = n => core.value(sound, `${n}.kind`);
  const many = [1, 2, 3, 4, 5, 6].filter(on).length;
  for (const k of core.knobs) {
    if (!k.layer || !on(k.layer) || ['choice', 'whole'].includes(k.curve)) continue;
    const g = own => core.value(sound, `${k.layer}.${own}`), kind = kinds[on(k.layer)];
    if (k.for && !k.for.includes(kind)) continue;
    if (k.own === 'level' ? many < 2 : NEVER.has(k.own)) continue;
    if (k.group === 'filter' && !g('filter')) continue;
    if (k.own === 'pipe_at' && !g('pipe') || k.group === 'grit' && !['pipe', 'pipe_at', 'drive'].includes(k.own) && !g('robot')) continue;
    if (k.group === 'grit' && !g(k.own.replace('_at', ''))) continue;
    if (k.own === 'width' && g('shape') < 2.5 || k.own === 'detune' && g('voices') < 2 || k.own === 'release' && !g('sustain')) continue;
    out.push(k.id);
  }
  return out;
}

const gauss = () => Math.sqrt(-2 * Math.log(1 - Math.random())) * Math.cos(2 * Math.PI * Math.random());

/** Gives `{ knobs, before, after, tries }`. `told` hears of every step; it stops when that says false. */
export async function match(core, sound, reference, { knobs = worth(core, sound), seconds = 20, told = () => true } = {}) {
  if (!knobs.length) throw new Error('no knobs to turn: switch a layer on first');
  for (const id of knobs) if (!core.by[id] || ['choice', 'whole'].includes(core.by[id].curve)) throw new Error(`${id} is not a knob that can be turned smoothly`);
  const goal = portrait(reference), long = Math.min(4, goal.frames * goal.hop), rate = 24000, n = knobs.length;
  // Half the samples are enough to steer by, but both must have lost the same high notes.
  const target = picture(half(level(reference), rate), rate, { strips: 36, hop: 0.012, size: 512, high: 10000 });
  const dress = turns => ({ ...sound, knobs: { ...sound.knobs, ...Object.fromEntries(knobs.map((id, i) => [id, core.valued(id, turns[i])])) } });
  const far = s => {
    const a = render(core, s, { rate, longest: long + 1.5, held: Math.max(0.1, long * 0.8), seed: 7 });
    let peak = 0;
    for (const v of a.left) peak = Math.max(peak, Math.abs(v));
    if (peak < 1e-4) return 99;
    return apart(picture(level(a).left, rate, { strips: 36, hop: 0.012, size: 512, high: 10000 }), target);
  };
  const at = knobs.map(id => core.turned(id, core.value(sound, id)));
  let mean = [...at], best = { turns: [...at], d: far(sound) }, tries = 1;
  const before = best.d, pop = 8 + Math.floor(3 * Math.log(n)), keep = pop >> 1;
  const w = Array.from({ length: keep }, (_, i) => Math.log(keep + 0.5) - Math.log(i + 1)), sum = w.reduce((a, b) => a + b);
  w.forEach((v, i) => { w[i] = v / sum; });
  const eff = 1 / w.reduce((a, v) => a + v * v, 0), cs = (eff + 2) / (n + eff + 5), damp = 1 + cs;
  const cc = 4 / (n + 4), c1 = Math.min(0.5, (2 / ((n + 1.3) ** 2 + eff)) * (n + 2) / 3), cm = Math.min(0.5, (2 * (eff - 2 + 1 / eff) / ((n + 2) ** 2 + eff)) * (n + 2) / 3);
  const chi = Math.sqrt(n) * (1 - 1 / (4 * n) + 1 / (21 * n * n));
  let step = 0.13, c = at.map(() => 1), ps = at.map(() => 0), pc = at.map(() => 0);
  const till = Date.now() + seconds * 1000;
  let rested = Date.now(), go = true;
  while (go && Date.now() < till && best.d > 1) {
    const all = [];
    for (let p = 0; p < pop && Date.now() < till; p++) {
      const z = at.map(gauss), turns = mean.map((m, i) => Math.min(1, Math.max(0, m + step * Math.sqrt(c[i]) * z[i])));
      const d = far(dress(turns));
      tries++;
      all.push({ turns, d });
      if (d < best.d) best = { turns, d };
      if (Date.now() - rested > 40) { go = told({ score: score(best.d), before: score(before), tries, left: Math.max(0, till - Date.now()) / 1000 }) !== false; await new Promise(r => setTimeout(r)); rested = Date.now(); }
    }
    if (all.length < pop) break;
    all.sort((a, b) => a.d - b.d);
    const old = mean;
    mean = old.map((_, i) => all.slice(0, keep).reduce((s, o, j) => s + w[j] * o.turns[i], 0));
    const y = mean.map((m, i) => (m - old[i]) / step);
    ps = ps.map((v, i) => (1 - cs) * v + Math.sqrt(cs * (2 - cs) * eff) * y[i] / Math.sqrt(c[i]));
    const size = Math.hypot(...ps);
    pc = pc.map((v, i) => (1 - cc) * v + Math.sqrt(cc * (2 - cc) * eff) * y[i]);
    c = c.map((v, i) => Math.max(1e-4, (1 - c1 - cm) * v + c1 * pc[i] ** 2 + cm * all.slice(0, keep).reduce((s, o, j) => s + w[j] * ((o.turns[i] - old[i]) / step) ** 2, 0)));
    step = Math.min(0.4, step * Math.exp(cs / damp * (size / chi - 1)));
    if (step < 0.004) { step = 0.12; c = c.map(() => 1); ps.fill(0); pc.fill(0); mean = [...best.turns]; }
  }
  return { knobs: Object.fromEntries(knobs.map((id, i) => [id, +core.valued(id, best.turns[i]).toPrecision(4)])), before: score(before), after: score(best.d), tries };
}

/** Fewer samples a second, without the high notes folding back. */
function half(a, rate) {
  const by = a.rate / rate;
  if (by <= 1.001) return a.left;
  const n = 24, out = new Float32Array(Math.floor(a.left.length / by));
  for (let i = 0; i < out.length; i++) {
    const at = i * by;
    let v = 0;
    for (let j = Math.ceil(at - n * by); j <= at + n * by; j++) {
      const t = (j - at) / by, u = Math.PI * t * 0.92;
      v += (a.left[j] ?? 0) * (Math.abs(u) < 1e-6 ? 1 : Math.sin(u) / u) * (0.5 + 0.5 * Math.cos(Math.PI * t / n)) * 0.92 / by;
    }
    out[i] = v;
  }
  return out;
}
