// The page: knobs drawn from the engine's own list, and one sound that it shares with the agents.
import { KINDS as LUCK, invent } from './random.js';
import { Core, render } from './engine.js';
import { portraitOf, work } from './look.js';
import { Out } from './audio.js';
import { link } from './link.js';
import { piled } from './bench.js';
import { note, printOf } from './measure.js';
import { recorded, takeOf } from './sample.js';
import { toWav } from './wav.js';
import { Sparks } from './sparks.js';
import { Midi, spoken } from './midi.js';
import { Score } from './score.js';

const $ = id => document.getElementById(id);
const el = (tag, o = {}, ...kids) => { const e = document.createElement(tag); for (const [k, v] of Object.entries(o)) if (k in e && k !== 'list') e[k] = v; else e.setAttribute(k, v); e.append(...kids); return e; };
const svg = (tag, o, ...kids) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const [k, v] of Object.entries(o)) e.setAttribute(k, v); e.append(...kids); return e; };

const bytes = await (await fetch('bench.wasm')).arrayBuffer();
const core = new Core(await WebAssembly.compile(bytes)), out = new Out(core, bytes), KINDS = core.list.layer[0].choices;
let score = null, S = null, sound = null, layer = 1, desk, playing = false, refName = null, refSound = null, library = [];
const lives = new Map();
let armed = null;
const mute = new Set(), solo = new Set(), told = {}, faces = new Map();

let hush;
function toast(words, button) {
  const t = $('toast');
  t.replaceChildren(words, ...(button ? [button] : []));
  t.classList.add('on');
  clearTimeout(hush);
  hush = setTimeout(() => t.classList.remove('on'), button ? 9000 : 4000);
}
const doing = o => desk.do(o).catch(e => { toast(e.message); throw e; }).catch(() => {});

// Turning.
const val = id => core.value(sound, id);
const shown = (k, v) => { const a = Math.abs(v); return a >= 1000 && k.unit === 'Hz' ? +(v / 1000).toFixed(2) + 'k' : a >= 100 ? v.toFixed(0) : a >= 10 ? v.toFixed(1) : a >= 1 || !a ? v.toFixed(2).replace(/\.?0+$/, '') : +v.toPrecision(2) + ''; };
let waiting = {}, sending = null;
function turn(id, v) {
  const k = core.by[id];
  v = Math.min(k.max, Math.max(k.min, v));
  if (k.curve === 'whole') v = Math.round(v);
  sound.knobs[id] = v;
  waiting[id] = v;
  hear(id);
  faces.get(id)?.();
  if (k.own === 'level') strips();
  if (id.endsWith('.mix') && !k.layer) { const b = faces.has(id) && $(`k-${id.replace('.', '-')}`)?.closest('.rack')?.querySelector('.flip'); if (b && (b.textContent === 'On') !== (v > 0.001)) b.replaceWith(onOff(id.slice(0, -4))); }
  if (/^\d\.(attack|stay|decay|sustain|release|delay)$/.test(id)) drawShape();
  if (k.own === 'pitch') tune();
  if (['place', 'warp_by', 'fan'].includes(k.own)) drawTable();
  sending ??= setTimeout(send, 60);
  later();
}
async function send() {
  clearTimeout(sending); sending = null;
  const knobs = waiting; waiting = {};
  if (Object.keys(knobs).length) await doing({ act: 'knobs', knobs });
}
/** Other changes go after the knobs that are still on their way. */
const act = async o => { await send(); return doing(o); };
const quietly = n => mute.has(n) || (solo.size && !solo.has(n));
const hear = id => { if (score?.on) return; const k = core.by[id]; out.turn(k.at, k.own === 'level' && quietly(k.layer) ? k.min : val(id)); };
const mutes = () => { for (let n = 1; n <= 6; n++) hear(`${n}.level`); strips(); };

function dial(id, label) {
  const k = core.by[id], arc = (a, b, rad = 25) => { const p = t => { const w = (-225 + 270 * t) * Math.PI / 180; return `${32 + rad * Math.cos(w)} ${32 + rad * Math.sin(w)}`; }; return `M${p(a)}A${rad} ${rad} 0 ${Math.abs(b - a) * 270 > 180 ? 1 : 0} 1 ${p(b)}`; };
  const track = svg('path', { d: arc(0, 1), fill: 'none', stroke: '#150f0c', 'stroke-width': 5, 'stroke-linecap': 'round' }), lit = svg('path', { fill: 'none', stroke: '#e09a45', 'stroke-width': 5, 'stroke-linecap': 'round' });
  const ring = svg('path', { fill: 'none', stroke: '#4cc7c7', 'stroke-width': 2.5, 'stroke-linecap': 'round' }), dot = svg('circle', { r: 3.6, fill: '#4cc7c7', stroke: '#150f0c', 'stroke-width': 1, visibility: 'hidden' });
  const mark = svg('line', { x1: 32, y1: 15, x2: 32, y2: 24, stroke: '#efe3cb', 'stroke-width': 3.5, 'stroke-linecap': 'round' });
  const face = svg('svg', { viewBox: '0 0 64 64', tabindex: 0, role: 'slider', 'aria-label': `${k.layer ? `Layer ${k.layer} ` : ''}${k.label}`, 'aria-valuemin': k.min, 'aria-valuemax': k.max }, track, lit,
    svg('circle', { cx: 32, cy: 32, r: 18, fill: '#3a2c23', stroke: '#57443a', 'stroke-width': 1 }), mark, ring, dot);
  const box = el('input', { type: 'text', inputMode: 'decimal', id: `k-${id.replace('.', '-')}`, autocomplete: 'off' });
  box.setAttribute('aria-label', `${k.label}, as a number`);
  const zero = k.min < 0 && k.max > 0 ? core.turned(id, 0) : 0;
  const draw = () => {
    const v = val(id), t = core.turned(id, v), lo = Math.min(t, zero), hi = Math.max(t, zero);
    lit.setAttribute('d', hi - lo > 0.004 ? arc(lo, hi) : '');
    mark.setAttribute('transform', `rotate(${-135 + 270 * t} 32 32)`);
    // How far it is moved, either way.
    let up = 0, down = 0;
    for (const r of sound.routes ?? []) if (r.to === id && (!armed || r.from === armed)) { const both = /^lfo|^chance/.test(r.from) ? Math.abs(r.by) : 0; up += both || Math.max(0, r.by); down += both || Math.max(0, -r.by); }
    const a = Math.max(0, t - down), b = Math.min(1, t + up);
    ring.setAttribute('d', b - a > 0.004 ? arc(a, b, 30.5) : '');
    face.setAttribute('aria-valuenow', +v.toPrecision(4)); face.setAttribute('aria-valuetext', `${shown(k, v)} ${k.unit}`);
    if (document.activeElement !== box) box.value = `${shown(k, v)}${k.unit ? ' ' + k.unit : ''}`;
  };
  const by = d => turn(id, k.curve === 'whole' ? val(id) + Math.sign(d) : core.valued(id, core.turned(id, val(id)) + d));
  let from = null, by0 = null;
  face.addEventListener('pointerdown', e => {
    if (armed && core.by[id].curve !== 'whole') { by0 = { y: e.clientY, x: e.clientX, by: reach(id) ?? 0, was: reach(id) }; face.setPointerCapture(e.pointerId); face.focus(); return; } face.setPointerCapture(e.pointerId); from = { y: e.clientY, x: e.clientX, t: core.turned(id, val(id)) }; face.focus(); });
  face.addEventListener('pointermove', e => {
    if (by0) { reachTo(id, by0.by + ((by0.y - e.clientY) + (e.clientX - by0.x)) / (e.shiftKey ? 900 : 160)); return; }
    if (!from) return;
    from.t = Math.min(1, Math.max(0, from.t + ((from.y - e.clientY) + (e.clientX - from.x)) / (e.shiftKey ? 1200 : 190)));
    [from.x, from.y] = [e.clientX, e.clientY];
    turn(id, core.valued(id, from.t));
  });
  for (const w of ['pointerup', 'pointercancel']) face.addEventListener(w, () => {
    from = null;
    if (!by0) return;
    // A mere click on a knob that it does not move yet: begin with a quarter.
    if (by0.was == null && reach(id) == null) reachTo(id, 0.25);
    by0 = null; keepRoutes();
  });
  face.addEventListener('dblclick', () => turn(id, k.default));
  face.addEventListener('wheel', e => { if (document.activeElement === face) { e.preventDefault(); by(-Math.sign(e.deltaY) * (e.shiftKey ? 0.004 : 0.02)); } }, { passive: false });
  face.addEventListener('keydown', e => { const d = { ArrowUp: 0.01, ArrowRight: 0.01, ArrowDown: -0.01, ArrowLeft: -0.01, PageUp: 0.1, PageDown: -0.1 }[e.key]; if (d) { e.preventDefault(); by(d); } if (e.key === 'Home') { e.preventDefault(); turn(id, k.default); } });
  box.addEventListener('focus', () => { box.value = +val(id).toPrecision(4); box.select(); });
  box.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === 'Escape') { if (e.key === 'Escape') box.value = ''; box.blur(); } });
  box.addEventListener('blur', () => { const m = /^\s*(-?[\d.]+)\s*(k)?/i.exec(box.value.replace(',', '.')); if (m && isFinite(+m[1])) { const v = +m[1] * (m[2] ? 1000 : 1); if (Math.abs(v - val(id)) > 1e-3 * Math.abs(v)) turn(id, v); } draw(); });
  draw();
  faces.set(id, draw);
  lives.set(id, v => { if (v == null) return dot.setAttribute('visibility', 'hidden'); const w = (-225 + 270 * core.turned(id, v)) * Math.PI / 180; dot.setAttribute('cx', 32 + 30.5 * Math.cos(w)); dot.setAttribute('cy', 32 + 30.5 * Math.sin(w)); dot.setAttribute('visibility', 'visible'); });
  const moved = (sound.routes ?? []).filter(r => r.to === id).map(r => r.from);
  return el('div', { className: `k${moved.length ? ' moved' : ''}${armed && k.curve !== 'whole' ? ' can' : ''}`, 'data-id': id, title: `${k.help}${moved.length ? `\nMoved by ${moved.join(', ')}` : ''}\nDrag up or down; Shift for finer, double-click for the first value` }, el('span', { className: 'n' }, label ?? k.label), face, box);
}
function pick(id) {
  const k = core.by[id], s = el('select', { id: `k-${id.replace('.', '-')}`, title: k.help }, ...k.choices.map(c => el('option', { value: c }, c)));
  s.value = k.choices[val(id)];
  s.addEventListener('change', () => act({ act: 'knobs', knobs: { [id]: s.value } }));
  return el('label', { className: 'pick' }, k.label, s);
}
/** How far the lit chip moves a knob, or nothing; and to change that while it is heard. */
const reach = (id, from = armed) => (sound.routes ?? []).find(r => r.to === id && r.from === from)?.by;
function reachTo(id, by, from = armed) {
  by = Math.round(Math.max(-1, Math.min(1, by)) * 100) / 100;
  const list = sound.routes ??= [], r = list.find(r => r.to === id && r.from === from);
  if (r) r.by = by; else if (by) { if (list.length >= core.list.routes) return toast(`${core.list.routes} movements are all there is room for.`); list.push({ from, to: id, by }); }
  hearAll(); faces.get(id)?.();
  toast(`${title(from)} moves ${called(id)} by ${by > 0 ? '+' : ''}${Math.round(by * 100)}%`);
}
const keepRoutes = () => { sound.routes = (sound.routes ?? []).filter(r => r.by); build(); return act({ act: 'routes', routes: sound.routes }); };
const hearAll = () => { out.load(sound); for (let n = 1; n <= 6; n++) hear(`${n}.level`); later(300); };
const WORDS = { lfo1: 'Wobble 1', lfo2: 'Wobble 2', lfo3: 'Wobble 3', env1: 'Envelope 1', env2: 'Envelope 2', sweep: 'Sweep', chance: 'Chance', touch: 'Touch' };
const title = from => WORDS[from] ?? from;
const sources = () => [...(sound.inputs ?? []).map(i => i.name), ...core.list.sources];
/** The bar of chips: each can be dragged onto a knob, or lit. */
function movebar() {
  if (armed && !sources().includes(armed)) armed = null;
  $('movebar').replaceChildren(el('p', {}, armed ? `Turn any knob to set how far ${title(armed)} moves it:` : 'Drag onto a knob'), ...sources().map(name => {
    const many = (sound.routes ?? []).filter(r => r.from === name).length, b = el('button', { 'data-from': name, title: many ? `Moves ${many} knob${many > 1 ? 's' : ''}` : 'Moves nothing yet' }, el('i'), title(name));
    b.setAttribute('aria-pressed', armed === name);
    const light = () => { armed = armed === name ? null : name; build(); };
    let ghost = null, from = null, over = null;
    b.addEventListener('pointerdown', e => { b.setPointerCapture(e.pointerId); from = [e.clientX, e.clientY]; });
    b.addEventListener('pointermove', e => {
      if (!from || (!ghost && Math.hypot(e.clientX - from[0], e.clientY - from[1]) < 6)) return;
      if (!ghost) document.body.append(ghost = el('div', { className: 'ghost' }, title(name)));
      ghost.style.left = `${e.clientX}px`; ghost.style.top = `${e.clientY}px`;
      // Near an edge the page comes along.
      const w = $('work').getBoundingClientRect(), by = e.clientY < w.top + 30 ? -18 : e.clientY > w.bottom - 24 ? 18 : 0;
      if (by) { $('work').scrollBy(0, by); if (e.clientY < 70 || e.clientY > innerHeight - 30) scrollBy(0, by); }
      // Held over a tab, it opens.
      document.elementFromPoint(e.clientX, e.clientY)?.closest('#tabs button[aria-selected=false]')?.click();
      const k = document.elementFromPoint(e.clientX, e.clientY)?.closest('.k'), can = k && core.by[k.dataset.id].curve !== 'whole' ? k : null;
      if (can !== over) { over?.classList.remove('over'); can?.classList.add('over'); over = can; }
    });
    const end = drop => () => {
      const to = over?.dataset.id, dragged = !!ghost;
      ghost?.remove(); over?.classList.remove('over'); ghost = from = over = null;
      if (!drop) return;
      if (!dragged) return light();
      if (to) { if (reach(to, name) == null) reachTo(to, 0.25, name); armed = name; keepRoutes(); }
    };
    b.addEventListener('pointerup', end(true)); b.addEventListener('pointercancel', end(false));
    b.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); light(); } });
    return b;
  }));
}
/** The shape of a wobble, to look at and to draw in: click for a point, drag it, double-click takes it away. */
const SHAPES = [t => Math.sin(2 * Math.PI * t), t => 1 - 4 * Math.abs((t + 0.25) % 1 - 0.5), t => 1 - 2 * t, t => t < 0.5 ? 1 : -1, t => [0.3, -0.7, 0.9, -0.2, 0.5, -0.9, 0.1, 0.7][Math.floor(t * 8) % 8], t => Math.sin(6.3 * t) * 0.6 + Math.sin(12.6 * t + 1) * 0.35];
const BEGIN = [[[0, 0], [0.25, 1], [0.75, -1], [1, 0]], [[0, 0], [0.25, 1], [0.75, -1], [1, 0]], [[0, 1], [1, -1]], [[0, 1], [0.5, 1], [0.5, -1], [1, -1]], null, null];
const spots = new Map();
function wobble(id) {
  const W = 300, H = 110, X = x => 8 + x * (W - 16), Y = y => H / 2 - y * (H / 2 - 9), shape = val(`${id}.shape`), own = shape >= 6;
  let points = own ? (sound.curves?.[id] ?? [[0, -1], [0.5, 1], [1, -1]]).map(p => [...p]) : null;
  const line = svg('path', { fill: 'none', stroke: '#e09a45', 'stroke-width': 2.5, 'stroke-linejoin': 'round' }), spot = svg('circle', { r: 5, fill: '#4cc7c7', visibility: 'hidden' }), dots = svg('g', {});
  const box = svg('svg', { class: 'wob', viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: 'none', role: 'img', 'aria-label': `Shape of ${title(id)}` }, ...[0.25, 0.5, 0.75].map(x => svg('line', { x1: X(x), x2: X(x), y1: 0, y2: H, stroke: '#2c211b' })), svg('line', { x1: 0, x2: W, y1: H / 2, y2: H / 2, stroke: '#3a2c23' }), line, dots, spot);
  const at = t => {
    if (!points) return SHAPES[shape](t);
    const i = points.findIndex(p => p[0] > t);
    if (i === 0) return points[0][1];
    if (i < 0) return points.at(-1)[1];
    const [[x0, y0], [x1, y1]] = [points[i - 1], points[i]], u = (t - x0) / Math.max(1e-6, x1 - x0);
    return y0 + (y1 - y0) * (shape === 7 ? u * u * (3 - 2 * u) : u);
  };
  const draw = () => {
    line.setAttribute('d', 'M' + Array.from({ length: 241 }, (_, i) => `${X(i / 240).toFixed(1)} ${Y(at(Math.min(i / 240, 0.9999))).toFixed(1)}`).join('L'));
    dots.replaceChildren(...(points ?? []).map(p => svg('circle', { class: 'p', cx: X(p[0]), cy: Y(p[1]), r: 6, fill: '#efe3cb', stroke: '#150f0c', 'stroke-width': 2 })));
  };
  const where = e => { const r = box.getBoundingClientRect(), x = ((e.clientX - r.left) / r.width * W - 8) / (W - 16), y = (H / 2 - (e.clientY - r.top) / r.height * H) / (H / 2 - 9), c = (v, a, b) => Math.min(b, Math.max(a, v)); return [c(e.shiftKey ? Math.round(x * 16) / 16 : x, 0, 1), c(e.shiftKey ? Math.round(y * 4) / 4 : y, -1, 1)]; };
  const tell = () => { (sound.curves ??= {})[id] = points; if (!(val(`${id}.shape`) >= 6)) sound.knobs[`${id}.shape`] = 'drawn'; hearAll(); };
  let held = -1;
  const near = e => { const r = box.getBoundingClientRect(); return (points ?? []).findIndex(p => Math.hypot(X(p[0]) / W * r.width - (e.clientX - r.left), Y(p[1]) / H * r.height - (e.clientY - r.top)) < 14); };
  box.addEventListener('pointerdown', e => {
    e.preventDefault(); box.setPointerCapture(e.pointerId);
    points ??= (BEGIN[shape] ?? Array.from({ length: 9 }, (_, i) => [i / 8, SHAPES[shape](Math.min(i / 8, 0.999))])).map(p => [...p]);
    held = near(e);
    if (held < 0) {
      if (points.length >= 32) return toast('32 points are all there is room for.');
      const p = where(e); held = points.findIndex(q => q[0] > p[0]); if (held < 0) held = points.length - 1; if (held === 0) held = 1;
      points.splice(held, 0, p);
    }
    draw(); tell();
  });
  box.addEventListener('pointermove', e => {
    if (held < 0) return;
    const [x, y] = where(e), last = points.length - 1;
    points[held] = [held === 0 ? 0 : held === last ? 1 : Math.min(points[held + 1][0], Math.max(points[held - 1][0], x)), y];
    draw(); tell();
  });
  const done = () => { if (held < 0) return; held = -1; act({ act: 'curve', id, points }); };
  box.addEventListener('pointerup', done); box.addEventListener('pointercancel', done);
  box.addEventListener('dblclick', e => { const i = near(e); if (i > 0 && i < points.length - 1) { points.splice(i, 1); draw(); tell(); act({ act: 'curve', id, points }); } });
  draw();
  spots.set(id, t => { if (t == null) return spot.setAttribute('visibility', 'hidden'); spot.setAttribute('cx', X(t)); spot.setAttribute('cy', Y(at(Math.min(t, 0.9999)))); spot.setAttribute('visibility', 'visible'); });
  return box;
}
/** What moves is seen to move. */
let still = true;
function live() {
  const on = out.sounds && out.seen;
  if (!on && still) return;
  still = !on;
  const routed = new Set((sound.routes ?? []).map(r => r.to)), first = core.list.inputs, list = core.list.sources;
  for (const [id, f] of lives) f(on && routed.has(id) ? out.seen[core.by[id].at] : null);
  ['lfo1', 'lfo2', 'lfo3'].forEach((id, i) => spots.get(id)?.(on ? out.movers[first + list.length + i] : null));
  for (const b of $('movebar').querySelectorAll('button')) {
    const n = b.dataset.from, i = list.indexOf(n), v = !on ? 0 : i < 0 ? out.movers[(sound.inputs ?? []).findIndex(x => x.name === n)] : /^lfo|^chance/.test(n) ? out.movers[first + i] * 0.5 + 0.5 : out.movers[first + i];
    b.style.setProperty('--v', Math.max(0, Math.min(1, v || 0)));
  }
  if (routed.has(`${layer}.place`) || routed.has(`${layer}.warp_by`)) drawTable(on ? out.seen : null);
}
const control = k => k.choices ? pick(k.id) : dial(k.id);
/** An effect is switched by how much of it is mixed in; switched on again it is as it was. */
const mixed = new Map(), MIXES = ['swirl', 'phaser', 'chorus', 'echo', 'depth', 'bands'];
function onOff(g) {
  const id = `${g}.mix`, on = val(id) > 0.001, b = el('button', { className: 'flip', title: `${on ? 'Leaves out' : 'Adds'} the ${NAMES[g].toLowerCase()}` }, on ? 'On' : 'Off');
  b.setAttribute('aria-pressed', on); b.setAttribute('aria-label', NAMES[g]);
  b.addEventListener('click', () => { if (on) mixed.set(id, val(id)); act({ act: 'knobs', knobs: { [id]: on ? 0 : mixed.get(id) ?? 0.3 } }); });
  return b;
}
const rack = (title, kids, top = []) => el('div', { className: 'rack' }, el('h3', {}, title), ...top, el('div', { className: 'ks' }, ...kids));

// Drawing the desk.
const NAMES = { source: 'Source', mix: 'To the mixer', pitch: 'Note', shape: 'Shape in time', filter: 'Filter', grit: 'Grit', lfo1: 'Wobble 1', lfo2: 'Wobble 2', lfo3: 'Wobble 3', sweep: 'Sweep, once a play', env1: 'Envelope 1', env2: 'Envelope 2', play: 'Playing', eq: 'Equalizer', crush: 'Crush', swirl: 'Swirl', echo: 'Echo', room: 'Room', phaser: 'Phaser', chorus: 'Chorus', bands: 'Three-band squeeze', out: 'Out', depth: 'Depth' };
function strips() {
  const now = [...$('mixer').children];
  for (let n = 1; n <= 7; n++) {
    let s = now[n - 1];
    const id = n < 7 ? `${n}.level` : 'level';
    if (!s) {
      const f = el('input', { type: 'range', step: 0.1, min: core.by[id].min, max: core.by[id].max, id: `f-${n}` });
      f.setAttribute('aria-label', n < 7 ? `Layer ${n} level` : 'Whole level');
      f.addEventListener('input', () => turn(id, +f.value));
      f.addEventListener('dblclick', () => turn(id, core.by[id].default));
      const b = el('button', {}), o = el('output', {});
      s = el('div', { className: 'strip' }, b, el('div', { className: 'fader' }, f, el('div', { className: 'meter' }, el('i'))), o);
      if (n < 7) {
        b.addEventListener('click', () => { layer = n; build(); });
        const flip = (set, label, title) => { const x = el('button', { title }, label); x.addEventListener('click', () => { set.has(n) ? set.delete(n) : set.add(n); mutes(); }); return x; };
        s.append(el('div', { className: 'ms' }, flip(mute, 'Mute', 'Silent while you listen; the saved sound keeps it'), flip(solo, 'Solo', 'Only this one while you listen')));
      } else b.disabled = true, b.style.opacity = 1;
      $('mixer').append(s);
    }
    const kind = n < 7 ? KINDS[val(`${n}.kind`)] : null, v = val(id), f = s.querySelector('input');
    s.className = `strip${n === layer && n < 7 ? ' sel' : ''}${kind === 'off' || (n < 7 && quietly(n)) ? ' off' : ''}`;
    s.firstChild.replaceChildren(n < 7 ? `Layer ${n}` : 'Whole', el('small', {}, n < 7 ? kind : 'sound'));
    if (document.activeElement !== f || +f.value !== v) f.value = v;
    s.querySelector('output').textContent = v <= -60 ? 'silent' : `${v.toFixed(1)} dB`;
    s.querySelectorAll('.ms button').forEach((x, i) => x.setAttribute('aria-pressed', [mute, solo][i].has(n)));
  }
}
function drawShape() {
  const g = o => val(`${layer}.${o}`), box = document.querySelector('.shape path');
  if (!box) return;
  const loops = val('loops') > 0, sus = g('sustain'), held = loops ? 1 : val('hold'), d = g('delay'), a = g('attack'), s = g('stay');
  const at = t => { t -= d; if (t < 0) return 0; if (t < a) return t / a; if (t < a + s) return 1; return sus + (1 - sus) * Math.exp(-6.9 * (t - a - s) / g('decay')); };
  const off = Math.max(held, d + a + s), end = Math.max(sus > 0 ? off + g('release') * 0.6 : d + a + s + g('decay') * 0.7, 0.03), p = [];
  for (let i = 0; i <= 160; i++) { const t = end * i / 160; const v = sus > 0 && t > off ? at(off) * Math.exp(-6.9 * (t - off) / g('release')) : at(t); p.push(`${(i / 160 * 300).toFixed(1)} ${(50 - v * 46).toFixed(1)}`); }
  box.setAttribute('d', `M0 54L${p.join('L')}L300 54Z`);
}
/** The whole table, wave behind wave, and where the voices stand in it. */
function drawTable(seen = null) {
  const c = document.querySelector('.table');
  if (!c) return;
  const g = o => seen && (o === 'place' || o === 'warp_by') ? seen[core.by[`${layer}.${o}`].at] : val(`${layer}.${o}`), d = Math.min(2, devicePixelRatio || 1), w = c.width = Math.round(c.clientWidth * d), h = c.height = Math.round(c.clientHeight * d), x = c.getContext('2d');
  const line = (place, colour, wide) => {
    const v = core.wave(g('table'), place, g('warp'), g('warp_by')), left = w * (0.04 + 0.2 * place), y = h * (0.76 - 0.5 * place), wd = w * 0.72;
    x.beginPath();
    for (let i = 0; i < 256; i++) x.lineTo(left + i / 255 * wd, y - v[i] * h * 0.13);
    x.strokeStyle = colour; x.lineWidth = wide * d; x.stroke();
  };
  for (let i = 23; i >= 0; i--) line(i / 23, `rgba(201,181,150,${0.16 + 0.2 * (1 - i / 23)})`, 1);
  const fan = g('voices') > 1 ? g('fan') * 0.5 : 0, at = p => Math.min(1, Math.max(0, p));
  if (fan > 0.005) for (const s of [1, -1]) line(at(g('place') + s * fan), 'rgba(224,154,69,.75)', 1.5);
  line(at(g('place')), '#4cc7c7', 3);
}
function tune() {
  const t = document.querySelector('.tuner');
  if (!t) return;
  const hz = val(`${layer}.pitch`), n = note(hz);
  t.querySelector('b').textContent = n.name;
  t.querySelector('.c').textContent = `${n.cents > 0 ? '+' : ''}${n.cents} cents, ${hz.toFixed(1)} Hz`;
  t.querySelector('i').style.left = `${50 + n.cents}%`;
}
function tuner() {
  const id = `${layer}.pitch`, step = by => () => turn(id, val(id) * 2 ** (by / 12));
  const b = (label, title, f) => { const x = el('button', { title }, label); x.addEventListener('click', f); return x; };
  return el('div', { className: 'rack' }, el('h3', {}, 'Tuner'), el('div', { className: 'tuner' }, el('b'), el('div', { className: 'needle' }, el('i')), el('span', { className: 'c soft' }),
    el('div', { className: 'row' }, b('−1', 'A semitone lower', step(-1)), b('To note', 'Exactly onto the nearest note', () => turn(id, note(val(id)).hz)), b('+1', 'A semitone higher', step(1)))));
}
function build() {
  faces.clear(); lives.clear(); spots.clear(); still = false;
  strips();
  const kind = KINDS[val(`${layer}.kind`)];
  $('which').textContent = `Layer ${layer}`;
  $('kinds').replaceChildren(...KINDS.filter(k => !['print', 'sample'].includes(k) || kind === k || sound[`${k}s`]?.[layer]).map(k => { const b = el('button', {}, k); b.setAttribute('aria-pressed', k === kind); b.addEventListener('click', () => act({ act: 'knobs', knobs: { [`${layer}.kind`]: k } })); return b; }));
  const groups = Object.groupBy ? Object.groupBy(core.knobs, k => (k.layer ? 'L' : '') + k.group) : core.knobs.reduce((o, k) => { (o[(k.layer ? 'L' : '') + k.group] ??= []).push(k); return o; }, {});
  if (kind === 'off') $('layer').replaceChildren(el('p', {}, 'This layer is off. Choose a source above: tone, noise, fm (metallic, alien), struck (things that ring), sparks (crackle, debris) wave (glides through a table of waves) or plaits (24 engines of a well-known synthesizer).'));
  else {
    const racks = [];
    for (const g of ['source', 'pitch', 'shape', 'filter', 'grit', 'mix']) {
      const ks = groups['L' + g].filter(k => k.layer === layer && k.own !== 'kind' && (g !== 'mix' || k.own !== 'level') && (!k.for || k.for.includes(kind)));
      if (!ks.length || (g === 'pitch' && ks.length < 2)) continue;
      const top = g === 'source' && kind === 'wave' ? [el('canvas', { className: 'table', role: 'img', ariaLabel: 'The waves of this table, one behind the other; the bright one is played' })] : g === 'shape' && ks.length > 1 ? [svg('svg', { class: 'shape', viewBox: '0 0 300 54', preserveAspectRatio: 'none', 'aria-hidden': 'true' }, svg('path', { fill: '#4cc7c7' }))] : [];
      racks.push(rack(NAMES[g], ks.map(control), top));
      if (g === 'pitch') racks.push(tuner());
    }
    $('layer').replaceChildren(...racks);
    drawShape(); tune(); drawTable();
  }
  $('movers').replaceChildren(...['lfo1', 'lfo2', 'lfo3', 'env1', 'env2', 'sweep'].map(g => rack(NAMES[g], groups[g].map(control), g.startsWith('lfo') ? [wobble(g)] : [])));
  $('whole').replaceChildren(...['play', 'eq', 'crush', 'swirl', 'phaser', 'chorus', 'echo', 'depth', 'room', 'bands', 'out'].map(g => rack(NAMES[g], groups[g].filter(k => k.id !== 'level').map(control), MIXES.includes(g) ? [onOff(g)] : [])));
  moves(); inputs(); stack(); palette(); movebar();
}
const called = id => { const k = core.by[id]; return `${k.layer ? `Layer ${k.layer}` : NAMES[k.group]}: ${k.label}`; };
function moves() {
  const routes = sound.routes ?? [], put = list => act({ act: 'routes', routes: list });
  const names = sources(), words = WORDS;
  const can = core.knobs.filter(k => !['choice', 'whole'].includes(k.curve) && (!k.layer || (val(`${k.layer}.kind`) && (!k.for || k.for.includes(KINDS[val(`${k.layer}.kind`)])))));
  $('routes').replaceChildren(...routes.map((r, i) => {
    const change = o => put(routes.map((x, j) => j === i ? { ...x, ...o } : x));
    const from = el('select', { ariaLabel: 'What moves it' }, ...names.map(n => el('option', { value: n }, words[n] ?? n))); from.value = r.from;
    const ids = can.map(k => k.id); if (!ids.includes(r.to)) ids.push(r.to);
    const to = el('select', { ariaLabel: 'Which knob' }, ...ids.map(id => el('option', { value: id }, called(id)))); to.value = r.to;
    const o = el('span', {}, `${r.by > 0 ? '+' : ''}${Math.round(r.by * 100)}%`), by = el('input', { type: 'range', min: -1, max: 1, step: 0.01, value: r.by, ariaLabel: 'How far' }), x = el('button', { title: 'Take it away' }, '×');
    from.addEventListener('change', () => change({ from: from.value })); to.addEventListener('change', () => change({ to: to.value }));
    by.addEventListener('input', () => { o.textContent = `${by.value > 0 ? '+' : ''}${Math.round(by.value * 100)}%`; }); by.addEventListener('change', () => change({ by: +by.value || 0.01 }));
    x.addEventListener('click', () => put(routes.filter((_, j) => j !== i)));
    return el('div', { className: 'r' }, from, to, el('label', {}, o, by), x);
  }));
  $('route').disabled = routes.length >= core.list.routes;
  const ins = sound.inputs ?? [], set = list => act({ act: 'inputs', inputs: list });
  $('game').replaceChildren(...ins.map((n, i) => {
    const change = o => set(ins.map((x, j) => j === i ? { ...x, ...o } : x));
    const name = el('input', { type: 'text', value: n.name, ariaLabel: 'Name', maxLength: 20 }), about = el('input', { type: 'text', value: n.about ?? '', placeholder: 'What it means in the game', ariaLabel: 'What it means' }), x = el('button', { title: 'Take it away' }, '×');
    name.addEventListener('change', () => change({ name: name.value.trim() || n.name })); about.addEventListener('change', () => change({ about: about.value }));
    x.addEventListener('click', () => set(ins.filter((_, j) => j !== i)));
    return el('div', { className: 'r i' }, name, about, x);
  }));
  if (!ins.length) $('game').replaceChildren(el('p', { style: 'margin-bottom:8px' }, 'Nothing yet. An engine might have “power”, a rifle “charge”.'));
  $('addinput').disabled = ins.length >= core.list.inputs;
}
/** The wavetables: what each is good for, its note, position, warp and how much. */
const TABLES = { basics: ['sine to square', 55, .7, 'off', .3], pulse: ['hollow to razor', 55, .4, 'off', .3], voices: ['a throat, a creature', 110, .3, 'off', .3], hollow: ['pipes, reeds, wind', 82, .4, 'bend', .2], metal: ['hulls, machines', 55, .4, 'off', .3], glass: ['ice, crystals, shields', 110, .5, 'off', .3], growl: ['engines, beasts', 41, .4, 'fm', .35], choir: ['wide, eerie pads', 82, .4, 'off', .3], jet: ['thrust, turbines', 41, .5, 'off', .3], laser: ['beams, energy', 110, .5, 'sync', .3], fold: ['hot, tearing', 55, .5, 'off', .3], broken: ['glitches, wrecks', 55, .5, 'off', .3] };
/** The engines of Plaits, each as a button: what it is good for, and the note and turns it begins with. */
const ENGINES = {
  'Go on by themselves': { swarm: ['a cloud of detuned saws', 55, .55, .55, .6], 'filtered noise': ['wind, jets, steam', 220, .5, .45, .4], particles: ['crackle, plasma, dust', 220, .5, .5, .6], 'formant grains': ['throats, alien engines', 82, .5, .5, .5], wavefold: ['growl, metal, energy', 55, .5, .55, .4], terrain: ['rough, shifting drones', 82, .5, .5, .5], 'two-op fm': ['bells, clangs, alarms', 110, .5, .5, .5], 'analog pair': ['two thick oscillators', 55, .55, .5, .5], 'analog filter': ['bass, a classic sweep', 55, .5, .5, .5], 'phase bend': ['buzzy, digital', 82, .5, .5, .4], harmonics: ['organ, glass, hum', 110, .4, .5, .5], wavetable: ['changing digital tones', 110, .4, .5, .5], chords: ['pads, warnings', 110, .5, .5, .6], 'string machine': ['wide, soft pads', 110, .5, .6, .5], chiptune: ['screens, toys', 220, .5, .5, .5], speech: ['robot voices', 110, .5, .5, .5] },
  'Struck once': { modal: ['plates, hulls, glass', 110, .4, .6, .7], string: ['cables, plucks', 82, .5, .6, .7], 'bass drum': ['thumps, booms', 41, .4, .5, .7], 'snare drum': ['cracks, bursts', 150, .5, .6, .5], 'hi-hat': ['ticks, steam, sparks', 300, .5, .6, .4], 'dx7 a': ['fm keys and basses', 110, .3, .5, .5], 'dx7 b': ['fm bells and hits', 110, .5, .5, .5], 'dx7 c': ['fm brass and noises', 110, .7, .5, .5] },
};
let alone = false;
function palette() {
  const kind = KINDS[val(`${layer}.kind`)], ours = ['plaits', 'wave'].includes(kind), free = [1, 2, 3, 4, 5, 6].find(n => !val(`${n}.kind`)), to = ours ? layer : free ?? layer;
  const now = kind === 'plaits' ? core.by[`${layer}.engine`].choices[val(`${layer}.engine`)] : kind === 'wave' ? core.by[`${layer}.table`].choices[val(`${layer}.table`)] : null;
  $('goes').textContent = ours ? `Layer ${layer} plays one of these. Another click changes it.` : free ? `A click puts it on layer ${to}, which is free.` : `All six layers are in use: a click takes the place of layer ${to}. Undo brings it back.`;
  $('alone').setAttribute('aria-pressed', alone);
  $('engines').replaceChildren(...Object.entries({ 'Wavetables': TABLES, ...ENGINES }).flatMap(([title, all]) => [el('h3', {}, all === TABLES ? title : `Plaits: ${title.toLowerCase()}`), el('div', { className: 'tiles' }, ...Object.entries(all).map(([name, [about, pitch, ...how]]) => {
    const own = all === TABLES ? 'wave' : 'plaits';
    const b = el('button', {}, el('b', {}, name), el('small', {}, about));
    b.setAttribute('aria-pressed', own === kind && name === now);
    b.addEventListener('click', async () => {
      const n = to, id = x => `${n}.${x}`, on = loops(), knobs = {};
      for (const k of Object.keys(sound.knobs)) if (k.startsWith(`${n}.`) && kind !== own) knobs[k] = null;
      if (kind !== own) Object.assign(knobs, { [id('level')]: -10, [id('spread')]: 0.8, [id('attack')]: on ? 0.08 : 0.001, [id('sustain')]: on ? 1 : 0, [id('decay')]: 1.2, [id('release')]: 0.5 });
      if (own === 'plaits') Object.assign(knobs, { [id('kind')]: own, [id('engine')]: name, [id('pitch')]: pitch, [id('harmonics')]: how[0], [id('timbre')]: how[1], [id('morph')]: how[2] });
      else {
        Object.assign(knobs, { [id('kind')]: own, [id('table')]: name, [id('pitch')]: pitch, [id('place')]: how[0], [id('warp')]: how[1], [id('warp_by')]: how[2] });
        if (kind !== own) Object.assign(knobs, { [id('voices')]: 7, [id('detune')]: 16, [id('fan')]: 0.25, [id('filter')]: 'ladder', [id('cutoff')]: 3200, [id('q')]: 1.2 });
      }
      layer = n;
      if (alone) { solo.clear(); solo.add(n); }
      // Here at once: what we did ourselves is not taken from the server again.
      await send();
      for (const [k, v] of Object.entries(knobs)) if (v == null) delete sound.knobs[k]; else sound.knobs[k] = v;
      out.load(sound); mutes(); build(); later(30);
      await doing({ act: 'knobs', knobs, why: `${name} on layer ${n}` });
      play();
    });
    return b;
  }))]));
}
/** The parts of the page, one at a time. */
const TABS = { layers: 'Layers', palette: 'Palette', movement: 'Movement', effects: 'Effects', top: 'On top', reference: 'Reference', lately: 'Lately' };
function tab(to) {
  $('tabs').replaceChildren(...Object.entries(TABS).map(([id, label]) => { const b = el('button', { role: 'tab' }, label); b.setAttribute('aria-selected', id === to); b.addEventListener('click', () => tab(id)); return b; }));
  for (const s of document.querySelectorAll('[data-tab]')) s.hidden = s.dataset.tab !== to;
  $('movebar').hidden = !['layers', 'movement', 'effects'].includes(to);
  if (sound) drawTable();
}
/** What lies on top of this sound. */
function stack() {
  const list = sound.stack ?? [], put = (l, why) => act({ act: 'stack', stack: l, why });
  $('stack').replaceChildren(...list.map((o, i) => {
    const slide = (key, label, unit, min, max, step) => {
      const say = v => key === 'every' && !+v ? 'only once' : unit === '%' ? `${Math.round(v * 100)}%` : `${['level', 'pitch'].includes(key) && v > 0 ? '+' : ''}${+(+v).toFixed(2)} ${unit}`, t = el('output', {}, say(o[key] ?? 0)), r = el('input', { type: 'range', min, max, step, value: o[key] ?? 0, ariaLabel: `${o.sound.name}: ${label}` });
      r.addEventListener('input', () => { t.textContent = say(r.value); o[key] = +r.value; out.load(sound); mutes(); later(400); });
      r.addEventListener('change', () => put(list, `${o.sound.name} on top: ${label.toLowerCase()} ${say(r.value)}`));
      r.addEventListener('dblclick', () => { o[key] = 0; put(list, `${o.sound.name} on top: ${label.toLowerCase()} ${say(0)}`); });
      return el('label', {}, label, t, r);
    };
    const b = (label, title, f) => { const x = el('button', { title }, label); x.addEventListener('click', f); return x; };
    const off = b('Mute', 'Silent, and saved so', () => put(list.map((x, j) => j === i ? { ...x, off: !x.off } : x), `${o.sound.name} on top: ${o.off ? 'on' : 'off'}`));
    off.setAttribute('aria-pressed', !!o.off);
    const ins = (sound.inputs ?? []).map(i => i.name), whens = el('select', { ariaLabel: `${o.sound.name}: plays` }, el('option', { value: '' }, 'with the sound'), ...ins.map(n => el('option', { value: n, selected: n === o.when }, `when ${n} is switched on`)));
    whens.addEventListener('change', () => put(list.map((x, j) => { if (j !== i) return x; const { when, every, ...rest } = x; return whens.value ? { ...rest, when: whens.value } : rest; }), `${o.sound.name} on top: ${whens.selectedOptions[0].textContent}`));
    const mine = library.find(s => s.file === o.from), old = mine && !mine.far && JSON.stringify({ ...mine.sound, stack: undefined }) !== JSON.stringify(o.sound);
    return el('div', { className: `on-top${o.off ? ' off' : ''}` }, el('b', {}, o.sound.name), slide('level', 'Level', 'dB', -40, 12, 0.5), slide('pitch', 'Pitch', 'st', -24, 24, 1), slide('delay', 'Starts after', 's', 0, 10, 0.01), ...(ins.length || o.when ? [el('label', {}, 'Plays', whens)] : []), ...(o.when ? [] : [slide('every', 'Comes again', 's', 0, 40, 0.1), slide('loose', 'By chance', '%', 0, 1, 0.01)]), slide('roam', 'Around you', '%', 0, 1, 0.01),
      el('div', { className: 'row' }, off, ...(old ? [b('Update', 'Its own file was changed since: take it as it is now', () => put(list.map((x, j) => j === i ? { ...x, sound: piled(o.from, mine.sound)[0].sound } : x), `${o.sound.name} on top: taken anew`))] : []), b('×', 'Take it away', () => put(list.filter((_, j) => j !== i), `${o.sound.name} taken off`))));
  }));
  $('notloop').textContent = !loops() && list.some(o => o.every) ? 'This sound plays only once, so nothing comes again: set “Goes on” under Effects, Playing.' : '';
  const full = list.length >= core.list.stack, pickOne = $('ontop');
  pickOne.replaceChildren(el('option', { value: '' }, 'Add a sound on top…'), ...library.filter(s => s.file !== S?.file).map(s => el('option', { value: s.file }, s.sound.name)));
  pickOne.disabled = full;
  $('full').textContent = full ? `That is all ${core.list.stack} there is room for.` : '';
  pickOne.onchange = async () => { const s = library.find(x => x.file === pickOne.value); if (s) { try { await desk.whole([s]); } catch (e) { return toast(e.message); } } if (s) put([...list, ...piled(s.file, s.sound)], `${s.sound.name} laid on top`); };
}
function inputs() {
  $('inputs').replaceChildren(...(sound.inputs ?? []).map((n, i) => {
    const v = told[n.name] ?? n.at, o = el('output', {}, `${Math.round(v * 100)}%`), r = el('input', { type: 'range', min: 0, max: 1, step: 0.01, value: v, id: `in-${i}` });
    if (!score?.on) out.input(i, v);
    r.addEventListener('input', () => { told[n.name] = +r.value; o.textContent = `${Math.round(r.value * 100)}%`; out.input(i, +r.value); later(500); });
    return el('label', { title: n.about ?? '' }, n.name, o, r);
  }));
}

// Listening and looking.
let due, whole = null, seen = null, portrait = null, still0 = '';
const HEAT = [[21, 15, 12], [54, 43, 48], [38, 92, 98], [76, 199, 199], [224, 154, 69], [255, 240, 214]];
function paint(c, p, long) {
  let loud = -120;
  for (const v of p.levels) loud = Math.max(loud, v);
  const w = Math.max(1, Math.ceil(long / p.hop)), img = new ImageData(w, p.strips);
  for (let f = 0; f < w; f++) for (let b = 0; b < p.strips; b++) {
    const v = f < p.frames ? Math.max(0, Math.min(0.999, (p.levels[f * p.strips + b] - loud + 72) / 72)) : 0, at = v * 5, i = Math.floor(at), o = ((p.strips - 1 - b) * w + f) * 4;
    for (let k = 0; k < 3; k++) img.data[o + k] = HEAT[i][k] + (HEAT[i + 1][k] - HEAT[i][k]) * (at - i);
    img.data[o + 3] = 255;
  }
  const s = el('canvas', { width: w, height: p.strips }), d = Math.min(2, devicePixelRatio || 1);
  s.getContext('2d').putImageData(img, 0, 0);
  c.width = c.clientWidth * d; c.height = c.clientHeight * d;
  const x = c.getContext('2d');
  x.imageSmoothingQuality = 'high';
  x.drawImage(s, 0, 0, c.width, c.height);
  return [x, d];
}
/** At most one picture is being worked out, and at most one waits: always of the sound as it is by then. */
let painter = null, busy = false, more = false;
try {
  painter = new Worker(new URL('./look-worker.js', import.meta.url), { type: 'module' });
  painter.postMessage({ bytes });
  painter.onmessage = ({ data }) => {
    if (data.portrait) { portrait = data.portrait; return; }
    busy = false;
    if (data.wrong) console.warn('the picture:', data.wrong); else show(data);
    if (more) { more = false; look(); }
  };
  // Where no worker may run, the page does it itself.
  painter.onerror = () => { painter = null; busy = false; if (refSound) portrait = portraitOf(refSound); look(); };
} catch { painter = null; }
function look() {
  due = null;
  const job = { sound, inputs: { ...told }, held: recurs() ? 7 : 2 };
  if (!painter) return show(work(core, job, refSound));
  if (busy) { more = true; return; }
  busy = true; painter.postMessage(job);
}
function show(o) {
  whole = o; seen = o.seen; still0 = '';
  const { long, p } = o;
  const [x, d] = paint($('picture'), p, long), w = $('picture').width, h = $('picture').height;
  x.font = `${13 * d}px Outfit,sans-serif`; x.fillStyle = '#efe3cb'; x.shadowColor = '#000'; x.shadowBlur = 5 * d;
  for (const [hz, t] of [[100, '100 Hz'], [1000, '1 kHz'], [10000, '10 kHz']]) { const y = h * (1 - Math.log(hz / p.low) / Math.log(p.high / p.low)); x.fillText(t, 8 * d, y + 4 * d); }
  const every = [0.05, 0.1, 0.25, 0.5, 1, 2].find(e => long / e < 8) ?? 4;
  for (let t = every; t < long; t += every) x.fillText(`${+t.toFixed(2)} s`, t / long * w + 3 * d, h - 7 * d);
  $('facts').replaceChildren(el('b', {}, seen.pitch ? seen.pitch.note : 'no clear note'), el('br'), seen.pitch ? `${seen.pitch.hz} Hz, ${seen.pitch.cents > 0 ? '+' : ''}${seen.pitch.cents} cents` : '', el('br'), `${seen.seconds.toFixed(2)} s, peak ${seen.peak_db} dB`);
  against();
}
function later(ms = 170) { clearTimeout(due); due = setTimeout(look, ms); }
function against() {
  if (!refSound || !whole?.near || !portrait) return;
  const r = whole.near, box = $('against'), c = el('canvas', { role: 'img', ariaLabel: `Picture of ${refName}` });
  const go = el('button', { id: 'tune' }, 'Tune it for 20 seconds'), shape = el('button', {}, `Shape layer ${layer} from it`);
  go.addEventListener('click', async () => { go.disabled = true; await act({ act: 'tune', reference: refName, seconds: 20 }).then(r => r && toast(r.after > r.before ? `From ${r.before} to ${r.after} in ${r.tries} tries. Undo takes it back.` : `No better than ${r.before}. Try other layers.`)); go.disabled = false; });
  const plays = el('button', { title: 'The recording itself, higher or lower with the keys' }, `Play it in layer ${layer}`);
  plays.addEventListener('click', () => { try { act({ act: 'sample', layer, takes: [takeOf(refSound, { from: refName, licence: 'study only' })] }); toast('It says “study only”: write in its file whose it is before it goes anywhere.'); } catch (e) { toast(e.message); } });
  shape.addEventListener('click', () => { const put = () => act({ act: 'print', layer, print: printOf(refSound, core.list.bands, { from: refName }) }); put(); });
  box.replaceChildren(el('div', { className: 'row' }, el('span', { className: 'score' }, String(r.score)), el('span', { className: 'soft', id: 'tuning' }, `of 100 near ${refName}`)), c, r.say.length ? el('ul', {}, ...r.say.map(s => el('li', {}, s))) : el('p', {}, 'Nothing stands out: it is as near as these measures can tell.'), el('div', { className: 'row' }, go, shape, plays));
  paint(c, portrait.p, portrait.long);
}
async function references(choose) {
  const names = await desk.references();
  if (choose) { refName = choose; refSound = await desk.reference(choose); if (painter) painter.postMessage({ ref: refSound }); else portrait = portraitOf(refSound); later(0); }
  $('refs').replaceChildren(...names.map(n => { const b = el('button', {}, n); b.setAttribute('aria-pressed', n === refName); b.addEventListener('click', () => references(n)); return b; }));
}
async function take(file) {
  try {
    await out.wake();
    const a = await out.ctx.decodeAudioData(await file.arrayBuffer()), most = 30 * a.sampleRate;
    await references(await desk.addReference(file.name.replace(/\.[^.]*$/, ''), { rate: a.sampleRate, left: a.getChannelData(0).slice(0, most), right: a.getChannelData(a.numberOfChannels > 1 ? 1 : 0).slice(0, most) }));
  } catch (e) { toast(`That could not be read as sound: ${e.message}`); }
}

/** The bench's sound, or while a song is written that of the chosen track. */
const loops = () => score?.on ? !!score.sound && core.value(score.sound, 'loops') > 0 : val('loops') > 0;
const sparks = new Sparks($('sparks')), keyAt = new Map(), keyOf = n => keyAt.get(n) ?? null;
/** Which key was struck last. */
let sings = 0;
let again = false, latched = false, stops = 0;
/** Seconds between repeats: 0.06 to 4. */
const every = () => 0.06 * (4 / 0.06) ** +$('often').querySelector('input').value;
/** `held` is a key held down: it ends when the key is let go. */
async function play(semitones = 0, held = false, loud = 1) {
  sings = semitones; sparks.strike(keyOf(semitones), Math.min(1.2, loud));
  const before = stops;
  playing = loops() || again;
  if (!held) latched = playing;
  button();
  try { await (again ? out.repeat(every(), semitones) : out.start(semitones, loud)); } catch (e) { playing = latched = false; button(); return toast(`No sound: ${e.message}`); }
  // Let go before the browser had its sound ready: it would never end.
  if (stops !== before && !playing) out.stop();
}
function stop() { stops++; out.stop(); playing = latched = false; button(); }
/** A key is let go. What Play began goes on. */
function release() { if (playing && !latched) stop(); }
function repeats() {
  $('often').querySelector('output').textContent = every() < 1 ? `${Math.round(every() * 1000)} ms` : `${every().toFixed(2)} s`;
  $('repeat').setAttribute('aria-pressed', again);
}
const button = () => { if (score?.on) { $('play').classList.toggle('on', score.playing); $('play').firstChild.textContent = score.playing ? 'Stop' : 'Play'; return; } $('play').classList.toggle('on', playing); $('play').firstChild.textContent = playing ? 'Stop' : loops() ? 'Start' : 'Play'; };
const wave = new Float32Array(2048);
let glows = null;
function drawScope(x, w, h, d, heard) {
  x.fillStyle = '#150f0c'; x.fillRect(0, 0, w, h);
  x.strokeStyle = '#4cc7c7'; x.lineWidth = 2 * d; x.beginPath();
  if (heard) {
    out.look.getFloatTimeDomainData(wave);
    // From where it climbs through nought, so that it stands still.
    let s = 0; while (s < 1024 && !(wave[s] <= 0 && wave[s + 1] > 0)) s++;
    for (let i = 0; i < 1024; i++) x.lineTo(i / 1023 * w, h / 2 - wave[(s + i) % 2048] * h * 0.48);
  } else if (whole) {
    x.fillStyle = '#e09a45';
    for (let i = 0; i < w; i++) { let m = 0; for (let j = Math.floor(i / w * 2000); j <= Math.min(1999, Math.floor((i + 1) / w * 2000)); j++) m = Math.max(m, whole.peaks[j]); x.fillRect(i, h / 2 - m * h * 0.48, 1, Math.max(1, m * h * 0.96)); }
  }
  x.stroke();
}
/** How far each slider is, for the part of it that is lit. */
let turnsOf = 0;
function fills() {
  if (turnsOf++ % 4) return;
  for (const r of document.querySelectorAll('input[type=range]')) { const v = ((r.value - r.min) / (r.max - r.min)).toFixed(3); if (r.lit !== v) r.style.setProperty('--at', r.lit = v); }
}
function frame(now) {
  requestAnimationFrame(frame);
  fills(); score?.frame();
  // Songs come from their own player: no key of ours is down then.
  const loud = out.look && out.sounds ? Math.min(1, 1.6 * Math.max(...out.heard)) : 0, key = loud && !onAir ? keyOf(sings) : null;
  sparks.draw(now ?? 0, key ? [key] : [], loud);
  if (key !== glows) { glows?.classList.remove('sings'); key?.classList.add('sings'); glows = key; }
  if (sound) live();
  const c = $('scope'), d = Math.min(2, devicePixelRatio || 1), w = Math.round(c.clientWidth * d), h = Math.round(c.clientHeight * d);
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
  // Nothing sounds: the shape of the whole is drawn once, and stands.
  const heard = out.look && (out.sounds || out.tune || score?.playing), as = heard ? '' : `${w} ${h}`;
  if (heard || as !== still0) drawScope(c.getContext('2d'), w, h, d, heard);
  still0 = as;
  [...$('mixer').children].forEach((s, i) => {
    const v = i < 6 ? out.heard[i] : Math.max(0, ...wave.subarray(0, out.sounds ? 1024 : 0)), t = out.sounds && v > 0 ? Math.max(0, Math.min(1, (20 * Math.log10(v) + 54) / 54)) : 0;
    s.querySelector('i').style.clipPath = `inset(${100 - t * 100}% 0 0 0)`;
  });
}

// Songs: notes for the sounds here. Each is played with the sounds as they are saved now.
let songs = [], onAir = null;
function jukebox() {
  $('songs').replaceChildren(...(songs.length ? [el('h3', {}, 'Songs')] : []), ...songs.map(({ file, song }) => {
    const on = onAir === file, small = el('small', {}, score?.on ? score.file === file ? 'Open' : 'Click to open' : on ? 'Starting…' : 'Click to play'), b = el('button', { title: song.about ?? '' }, el('b', {}, song.name), small);
    b.setAttribute('aria-pressed', score?.on ? score.file === file : on);
    b.addEventListener('click', () => {
      if (score.on) { if (score.unsaved) toast('Your unsaved song is not lost: Undo brings it back.'); score.open(file, song); return jukebox(); }
      out.hush();
      if (onAir === file) { onAir = null; return jukebox(); }
      if (playing) stop();
      onAir = file; jukebox();
      const time = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`, mine = $('songs').querySelector('[aria-pressed=true]');
      desk.whole(library.filter(s => song.tracks.some(t => t.sound === s.file))).then(() => onAir === file && out.song(song, Object.fromEntries(song.tracks.map(t => [t.sound, library.find(s => s.file === t.sound)?.sound])), m => {
        if (m.wrong) toast(`The song stopped: ${m.wrong}`);
        if (m.wrong || m.over) { onAir = null; return jukebox(); }
        mine.style.setProperty('--v', m.at / m.of); mine.querySelector('small').textContent = `${time(m.at)} of ${time(m.of)}, click to stop`;
      })).catch(e => { out.hush(); onAir = null; jukebox(); toast(`No sound: ${e.message}`); });
    });
    return b;
  }));
}
const silence = () => { if (onAir) { out.hush(); onAir = null; jukebox(); } };

// What comes from the bench.
function shelf() {
  const q = $('find').value.trim().toLowerCase(), hit = library.filter(s => !q || [s.sound.name, s.sound.about, ...(s.sound.tags ?? [])].join(' ').toLowerCase().includes(q)), groups = new Map();
  for (const s of hit) { const g = s.own ? 'Yours' : s.sound.tags?.[0] ?? 'other'; groups.set(g, [...(groups.get(g) ?? []), s]); }
  $('sounds').replaceChildren(...[...groups].flatMap(([g, list]) => [el('h3', {}, g[0].toUpperCase() + g.slice(1)), ...list.map(s => { const b = el('button', { title: s.sound.about ?? '' }, s.sound.name); b.setAttribute('aria-pressed', !score?.on && s.file === S?.file); b.addEventListener('click', async () => { if (score.on) { score.addTrack(s.file); return; } if (recorded(s.sound)) return toast('A recording: go to Score to put it into a song.'); silence(); stop(); await act({ act: 'open', file: s.file }); if (!loops()) play(); }); return b; })]));
  if (!hit.length) $('sounds').replaceChildren(el('p', {}, 'None by that name.'));
}
const recurs = () => loops() && (sound.stack ?? []).some(o => o.every && !o.off);
const shelves = async () => { library = await desk.sounds(); shelf(); if (sound) stack(); };
function meta() {
  if (score?.on) return;
  $('saved').textContent = S.file == null ? 'Not saved yet' : S.changed ? 'Changed' : 'Saved';
  $('undo').disabled = !S.undo; $('redo').disabled = !S.redo;
  $('takes').replaceChildren(...['A', 'B', 'C', 'D'].map(t => { const has = !!S.takes[t], b = el('button', { className: has ? 'has' : '', title: has ? `Back to take ${t}; Shift-click keeps the sound here instead` : `Keep the sound as it is now, as take ${t}` }, t); b.addEventListener('click', e => act({ act: 'take', slot: t, how: has && !e.shiftKey ? 'back' : 'keep' })); return b; }));
  $('log').replaceChildren(...S.log.slice(-25).reverse().map(l => el('li', { className: l.who === 'You' ? '' : 'c' }, el('b', {}, l.who), el('span', {}, l.what))));
}
/** Our own turn comes back, rounded: then only those knobs are set, and nothing is built anew. False if more than that is different. */
function onlyTurned(old, now) {
  const rest = ({ knobs, ...o }) => JSON.stringify(o);
  if (rest(old) !== rest(now)) return false;
  const ids = [...new Set([...Object.keys(old.knobs), ...Object.keys(now.knobs)])].filter(id => core.value(old, id) !== core.value(now, id));
  if (ids.some(id => core.by[id]?.curve === 'choice' || (id.endsWith('.mix') && core.value(old, id) > 0.001 !== core.value(now, id) > 0.001))) return false;
  for (const id of ids) { hear(id); faces.get(id)?.(); }
  if (ids.length) { strips(); drawShape(); tune(); drawTable(); }
  return true;
}
/** Undo was pressed: what comes now is to be shown, even with a knob still in hand. */
let back = false;
function news(m) {
  if (m.type === 'state') {
    const other = S?.file !== m.state.file || S?.sound.name !== m.state.sound.name;
    S = m.state;
    meta();
    // Our own twist comes back late: the hand is further on by now.
    const asked = back; back = false;
    if (asked || !(m.mine && sound && (sending || Object.keys(waiting).length || m.state.log.at(-1)?.key?.includes('.level') || document.activeElement?.closest?.('.k')))) {
      const was = JSON.stringify(sound), old = sound;
      sound = structuredClone(S.sound); sound.knobs ??= {};
      for (const [id, v] of Object.entries(waiting)) sound.knobs[id] = v;
      if (other) { for (const k of Object.keys(told)) delete told[k]; mute.clear(); solo.clear(); mixed.clear(); if (!val(`${layer}.kind`)) layer = 1; }
      if (!other && m.mine && old && onlyTurned(old, sound)) later(30);
      else if (JSON.stringify(sound) !== was) { if (!score?.on) { out.load(sound); mutes(); } build(); button(); later(30); }
      if (document.activeElement !== $('name') && !score?.on) $('name').value = sound.name;
    }
    if (other) shelf();
  } else if (m.type === 'play') {
    if (score?.on) return toast('Claude wants to play you a sound: go to Sound to hear it.');
    Object.assign(told, m.inputs); inputs();
    if (out.ctx?.state !== 'running') { const b = el('button', {}, 'Hear it'); b.addEventListener('click', () => { $('toast').classList.remove('on'); play(); }); return toast('Claude wants to play you this.', b); }
    play(); if (playing) setTimeout(stop, m.held * 1000);
  } else if (m.type === 'tuning') { const t = $('tuning'); if (t && !m.over) t.textContent = `${m.before} → ${m.score}, ${m.tries} tries, ${Math.ceil(m.left)} s left`; }
  else if (m.type === 'sounds') shelves().then(() => { score?.send(); score?.panel(); });
  else if (m.type === 'songs') desk.songs().then(l => { songs = l; score?.fresher(l); jukebox(); });
  else if (m.type === 'references') references();
  else if (m.type === 'link') $('link').textContent = m.on ? 'Shared with Claude' : 'The bench is not answering; start it again with node server.js';
}

tab('layers');
desk = await link(core, news);
if (!desk.shared) $('link').textContent = 'On its own: sounds stay in this browser';
await shelves();
songs = await desk.songs().catch(() => []);
score = new Score({ core, out, el, toast, desk, again: shelves, library: () => library, box: $('score'), give, heard: () => { if (!score?.on) return; button(); $('undo').disabled = !score.past.length; $('redo').disabled = !score.future.length; $('saved').textContent = score.unsaved ? score.file ? 'Changed' : 'Not saved yet' : 'Saved'; if (document.activeElement !== $('name')) $('name').value = score.song.name; } });
score.fresher(songs);
jukebox();
references();

const run = { undo: async () => { if (score.on) return score.undo(); await send(); back = true; return act({ act: 'undo' }); }, redo: async () => { if (score.on) return score.redo(); await send(); back = true; return act({ act: 'redo' }); } };
async function save(over, file) {
  if (score.on) return score.save();
  await send();
  try { await desk.do({ act: 'save', over, file }); toast('Saved.'); }
  catch (e) {
    if (!e.exists) return toast(e.message);
    const b = el('button', {}, 'Write over it'); b.addEventListener('click', () => save(true, e.exists)); toast(e.message + ' Rename yours, or', b);
  }
}
$('undo').onclick = run.undo; $('redo').onclick = run.redo; $('save').onclick = () => save();
/** One sound, or a song made of them. */
function mode(on) {
  silence(); stop(); score.stop(); for (const code of [...down.keys()]) lift(code);
  score.on = on; document.body.classList.toggle('scores', on);
  $('to-sound').setAttribute('aria-pressed', !on); $('to-score').setAttribute('aria-pressed', on);
  $('name').setAttribute('aria-label', on ? 'Name of the song' : 'Name of the sound');
  jukebox(); shelf();
  if (on) { again = false; repeats(); score.sound_(); score.redraw(); score.told(); } else { out.load(sound); mutes(); inputs(); meta(); button(); $('name').value = sound.name; later(30); }
  try { localStorage.setItem('sound-bench.mode', on ? 'score' : 'sound'); } catch { /* Next time it begins with the sound. */ }
}
$('to-sound').onclick = () => mode(false); $('to-score').onclick = () => mode(true);
$('new').onclick = () => { if (score.on) { if (score.unsaved) toast('Your unsaved song is not lost: Undo brings it back.'); score.renew(); return jukebox(); } stop(); act({ act: 'new' }); };
$('luck').replaceChildren(...Object.entries(LUCK).map(([value, label]) => el('option', { value }, label)));
$('random').onclick = async () => {
  silence(); stop();
  const sound = invent(core, $('luck').value);
  await act({ act: 'new', sound });
  toast(`${sound.name}. Undo brings back what was here before.`);
  play();
};
$('find').oninput = shelf;
$('play').onclick = () => score.on ? score.playing ? score.stop() : score.play() : playing ? stop() : play();
$('shake').onclick = async () => { await act({ act: 'shake', much: +$('much').value }); if (!loops()) play(); };
$('volume').oninput = e => out.loudness(e.target.value ** 2);
out.loudness(0.64);
$('name').onchange = e => score.on ? score.edit(() => { score.song.name = e.target.value.trim() || score.song.name; if (!score.saved) score.file = null; }) : act({ act: 'words', name: e.target.value.trim() || sound.name });
$('alone').onclick = () => { alone = !alone; solo.clear(); if (alone && ['plaits', 'wave'].includes(KINDS[val(`${layer}.kind`)])) solo.add(layer); mutes(); palette(); };
$('route').onclick = () => act({ act: 'routes', routes: [...(sound.routes ?? []), { from: 'lfo1', to: `${layer}.${val(`${layer}.filter`) ? 'cutoff' : 'level'}`, by: 0.1 }] });
$('addinput').onclick = () => { const names = (sound.inputs ?? []).map(i => i.name); act({ act: 'inputs', inputs: [...(sound.inputs ?? []), { name: ['power', 'charge', 'speed', 'strain', 'input'].find(n => !names.includes(n)), at: 0.5 }] }); };
$('ref').onchange = e => { if (e.target.files[0]) take(e.target.files[0]); e.target.value = ''; };
$('drop').ondragover = e => { e.preventDefault(); $('drop').classList.add('over'); };
$('drop').ondragleave = () => $('drop').classList.remove('over');
$('drop').ondrop = e => { e.preventDefault(); $('drop').classList.remove('over'); if (e.dataTransfer.files[0]) take(e.dataTransfer.files[0]); };
$('file').onclick = async () => { await send(); $('text').value = JSON.stringify(S.sound, null, 1); $('wrong').textContent = ''; $('filebox').showModal(); };
$('shut').onclick = () => $('filebox').close();
$('copy').onclick = () => navigator.clipboard.writeText($('text').value).then(() => toast('Copied.'), () => { $('text').select(); toast('Press Ctrl+C to copy.'); });
$('use').onclick = async () => { try { const s = JSON.parse($('text').value); core.check(s); await act({ act: 'whole', sound: s, why: 'pasted a sound file' }); $('filebox').close(); } catch (e) { $('wrong').textContent = e.message; } };
/** A file for whoever sits here. */
async function give(filename, blob) {
  try {
    if (window.claude?.use) { const d = await Promise.race([window.claude.use('downloads'), new Promise(r => setTimeout(r, 4000))]); if (d) return void await d.save({ filename, data: blob }); return toast('This viewer cannot save files.'); }
    const a = el('a', { href: URL.createObjectURL(blob), download: filename }); a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 9000);
  } catch (e) { toast(`Not saved: ${e.message ?? e}`); }
}
$('wav').onclick = () => give(`${S.file ?? 'sound'}.wav`, new Blob([toWav(render(core, sound, { inputs: told, ...(recurs() ? { held: 60, longest: 75 } : { held: 4 }) }))], { type: 'audio/wav' }));
for (let n = -24; n <= 24; n++) {
  const black = [1, 3, 6, 8, 10].includes((n + 24) % 12), b = el('button', { className: `${black ? 'b' : ''}${n ? '' : ' zero'}${Math.abs(n) > 12 ? ' far' : ''}`, title: n ? `${n > 0 ? '+' : ''}${n} semitones` : 'As made' });
  b.setAttribute('aria-label', b.title);
  b.dataset.n = n;
  if (n >= 0 && n < 12) b.append(el('span', {}, '1234567890−='[n]));
  b.addEventListener('pointerdown', () => play(n, true)); b.addEventListener('pointerup', release); b.addEventListener('pointerleave', e => e.buttons && release());
  b.addEventListener('keydown', e => { if (e.key === 'Enter') play(n); });
  $('keys').append(b); keyAt.set(n, b);
}
// The row of numbers plays the numbered notes, wherever they lie on the keyboard; so does the number pad.
const ROW = ['Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5', 'Digit6', 'Digit7', 'Digit8', 'Digit9', 'Digit0', 'Minus', 'Equal'], down = new Map();
const keyNote = e => { const i = ROW.indexOf(e.code.replace('Numpad', 'Digit')); return i < 0 ? null : i - (e.shiftKey ? 12 : 0); };
const shine = (n, on) => $('keys').querySelector(`[data-n="${n}"]`)?.classList.toggle('on', on);
/** A key goes down, on any keyboard: the computer's, or one with MIDI. */
const press = (code, note, loud = 1) => { if (score?.on) score.noteOn(code, note, loud); down.set(code, note); shine(note, true); play(note, true, loud); };
const lift = code => {
  if (!down.has(code)) return;
  if (score?.on) score.noteOff(code);
  const note = down.get(code); down.delete(code); if (![...down.values()].includes(note)) shine(note, false);
  // Another still held: back to that one, as on any synthesizer with one voice.
  if (down.size) { if (loops() || again) play([...down.values()].at(-1), true); } else release();
};
addEventListener('keyup', e => lift(e.code));
addEventListener('blur', () => [...down.keys()].filter(c => !c.startsWith('midi')).forEach(lift));
$('repeat').onclick = () => { const was = playing; again = !again; repeats(); if (again) play(); else if (was) stop(); };
$('often').querySelector('input').oninput = () => { repeats(); if (again && playing) out.repeat(every(), [...down.values()].at(-1) ?? 0); };
repeats();

// A MIDI keyboard. Its middle C plays the sound as it was made. A knob is put on one of the selected layer's by its own name, so it goes along when another layer is chosen.
let learning = false, wants = null, hinted = false;
const midi = new Midi({
  note(key, hard) {
    // Browsers let no sound out before the page was clicked once.
    if (out.ctx?.state !== 'running' && navigator.userActivation?.hasBeenActive === false) return toast('Click anywhere on the page once, then your keys are heard.');
    silence(); press(`midi${key}`, key - 60, Math.max(0.12, (hard * 1.27) ** 1.3));
  },
  off: key => lift(`midi${key}`),
  turned(cc, v) {
    if (learning) { if (wants) { midi.put(cc, wants); teach(`${spoken(cc)} now turns ${targetName(wants)}. Click the next one here, or you are done.`); mark(null); } return; }
    const to = midi.map[cc];
    if (score?.on && to !== 'volume') return;
    if (to) return turnTo(to, v);
    if (cc === 'bend' || hinted) return;
    hinted = true; const b = el('button', {}, 'Map it'); b.addEventListener('click', () => learn(true)); toast(`${spoken(cc)} turns nothing yet.`, b);
  },
  changed: () => midiSays(),
});
const slider = to => to === 'volume' ? $('volume') : to.startsWith('input:') ? $(`in-${to.slice(6)}`) : to === 'shake' ? $('much') : to === 'often' ? $('often').querySelector('input') : null;
const idOf = to => to.replace(/^knob:/, '').replace(/^layer\./, `${layer}.`);
function targetName(to) {
  if (to.startsWith('input:')) { const n = +to.slice(6); return sound?.inputs?.[n]?.name ? `game slider ${n + 1} (here ${sound.inputs[n].name})` : `game slider ${n + 1}`; }
  if (!to.startsWith('knob:')) return { volume: 'the volume', shake: 'how much it shakes', often: 'the time between repeats' }[to];
  return to.startsWith('knob:layer.') ? `${core.by[idOf(to)].label} of the chosen layer` : called(idOf(to));
}
function turnTo(to, v) {
  if (to.startsWith('knob:')) { const id = idOf(to); return turn(id, core.valued(id, v)); }
  const r = slider(to);
  if (r) { r.value = +r.min + v * (r.max - r.min); r.dispatchEvent(new Event('input')); }
}
/** What on the page a knob can be put on, from where it was clicked. */
function targetAt(e) {
  const k = e.closest?.('.k'), r = e.closest?.('input[type=range]');
  if (k) return core.by[k.dataset.id].layer ? `knob:layer.${core.by[k.dataset.id].own}` : `knob:${k.dataset.id}`;
  if (!r) return null;
  if (r.id.startsWith('f-')) return `knob:${r.id === 'f-7' ? 'level' : `${r.id.slice(2)}.level`}`;
  return r.id.startsWith('in-') ? `input:${r.id.slice(3)}` : r.id === 'volume' ? 'volume' : r.id === 'much' ? 'shake' : r.closest('#often') ? 'often' : null;
}
function mark(e) { document.querySelector('.wants')?.classList.remove('wants'); wants = e ? targetAt(e) : null; if (wants) (e.closest('.k') ?? e.closest('input')).classList.add('wants'); }
/** Stays until it is done. */
function teach(words) { const b = el('button', {}, 'Done'); b.addEventListener('click', () => learn(false)); toast(words, b); clearTimeout(hush); }
function learn(on) {
  $('toast').classList.remove('on');
  learning = on; mark(null); document.body.classList.toggle('learns', on);
  $('learn').setAttribute('aria-pressed', on); $('learn').textContent = on ? 'Done' : 'Map a knob';
  if (on) { $('midibox').hidePopover(); teach('Click a knob or slider here, then turn one on your keyboard.'); }
}
addEventListener('pointerdown', e => {
  if (!learning || !targetAt(e.target)) return;
  e.preventDefault(); e.stopPropagation(); mark(e.target);
  teach(`Now turn the knob on your keyboard that is to move ${targetName(wants)}.`);
}, true);
function midiSays() {
  const names = midi.names, on = !!midi.access;
  $('midi').classList.toggle('there', names.length > 0); $('midi').lastElementChild.textContent = names.length ? names[0].slice(0, 18) : 'MIDI'; $('midi').title = names.join(', ') || 'Play and turn the bench from a MIDI keyboard';
  $('midisays').textContent = !midi.can ? 'This browser cannot do MIDI. Chrome, Brave, Edge and Firefox can.' : !on ? 'Play and turn the bench from a MIDI keyboard. The browser will ask you once.' : names.length ? `Listening to ${names.join(' and ')}. Middle C plays the sound as it was made.` : 'Nothing is plugged in yet. It is found by itself as soon as it is.';
  $('midiopen').hidden = on || !midi.can; $('learn').hidden = !on;
  const list = Object.entries(midi.map).filter(([, to]) => to);
  $('midimap').replaceChildren(...(on ? list.map(([cc, to]) => { const x = el('button', { title: 'Take it off' }, '×'); x.addEventListener('click', () => midi.put(cc, null)); return el('div', {}, el('b', {}, spoken(cc)), el('span', {}, sound ? targetName(to) : ''), x); }) : []));
}
$('midiopen').onclick = async () => { out.wake(); try { await midi.open(); } catch (e) { toast(`The browser did not allow MIDI: ${e.message}`); } midiSays(); };
$('midibox').addEventListener('beforetoggle', midiSays);
$('learn').onclick = () => learn(!learning);
midiSays();
if (midi.can && await midi.allowed()) midi.open().catch(() => {});

const glitter = on => { sparks.on = on; $('glitter').setAttribute('aria-pressed', on); };
try { glitter(localStorage.getItem('sparks') !== 'off' && !matchMedia('(prefers-reduced-motion: reduce)').matches); } catch { /* No storage here: they are on. */ }
$('glitter').onclick = () => { glitter(!sparks.on); try { localStorage.setItem('sparks', sparks.on ? 'on' : 'off'); } catch { /* Only for now, then. */ } };
addEventListener('keydown', e => {
  if ($('filebox').open) return;
  if (score.on && score.key(e)) return;
  const note = keyNote(e);
  if (note != null && !e.ctrlKey && !e.metaKey && !e.altKey && !e.target.matches?.('input:not([type=range]),textarea')) {
    e.preventDefault();
    if (!e.repeat && !down.has(e.code)) press(e.code, note);
    return;
  }
  const typing = e.target.matches?.('input:not([type=range]),textarea,select');
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') { e.preventDefault(); save(); }
  else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && !typing) { e.preventDefault(); e.shiftKey ? run.redo() : run.undo(); }
  else if (e.key.toLowerCase() === 'r' && !typing && !e.repeat && !e.ctrlKey && !e.metaKey) $('repeat').click();
  else if (e.key.toLowerCase() === 'x' && !typing && !e.repeat && !e.ctrlKey && !e.metaKey) $('random').click();
  else if (e.key === 'Escape' && learning) learn(false);
  else if (e.key === 'Escape' && armed) { armed = null; build(); }
  else if (e.key === ' ' && !typing && !e.repeat) { e.preventDefault(); playing ? stop() : play(); }
});
// Space is for playing, also when a button was the last thing touched.
addEventListener('keyup', e => { if (e.key === ' ' && e.target.matches?.('button')) e.preventDefault(); });
new ResizeObserver(() => sound && later(120)).observe($('picture'));
frame();
try { if (localStorage.getItem('sound-bench.mode') === 'score') mode(true); } catch { /* With the sound, then. */ }
document.body.dataset.ready = 1;
