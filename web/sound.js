// Every sound in the world, made here from noise and a few tones: no files.
// The game says what to play (src/world/hearing.rs); this decides how it sounds.

let ctx = null;
let out, meter, noise, pink, shiver, walls;
let volume = 0.7;
let hushed = false;
const beds = {};
let told = {}; // how many times the usual each sound is, and all of them
const times = (name) => (told[name] ?? 1) * (told.all ?? 1);

/** Loudness by name, changed while playing: { sea: 0.5, steps: 0.7, all: 0.8 }. */
export function tune(by) { told = by ?? {}; }

const rand = (a, b) => a + Math.random() * (b - a);

function buffer(seconds, fill) {
  const b = ctx.createBuffer(1, Math.floor(ctx.sampleRate * seconds), ctx.sampleRate);
  fill(b.getChannelData(0));
  return b;
}

function filter(type, frequency, q = 0.7) {
  const f = ctx.createBiquadFilter();
  f.type = type; f.frequency.value = frequency; f.Q.value = q;
  return f;
}

function gain(v) {
  const g = ctx.createGain();
  g.gain.value = v;
  return g;
}

function chain(...nodes) {
  nodes.reduce((a, b) => (a.connect(b), b));
  return nodes[nodes.length - 1];
}

function loop(buf, rate = 1) {
  const s = ctx.createBufferSource();
  s.buffer = buf; s.loop = true; s.playbackRate.value = rate;
  s.start(0, Math.random() * buf.duration);
  return s;
}

// Where a sound comes from: `way` points to it in the world, and the listener
// turns (`face`), so it stays put when you look round. How loud it is from here
// is the game's business, so distance does nothing.
function place(way, c = ctx) {
  const p = new PannerNode(c, { panningModel: 'HRTF', distanceModel: 'linear', rolloffFactor: 0 });
  point(p, way, 0);
  return p;
}

function point(p, [x, y, z], soon = 0.05) {
  for (const [axis, v] of [[p.positionX, x], [p.positionY, y], [p.positionZ, z]]) soon ? axis.setTargetAtTime(v, ctx.currentTime, soon) : (axis.value = v);
}

function face([x, y, z], c = ctx, soon = 0.03) {
  const ear = c.listener;
  if (!ear.forwardX) return ear.setOrientation(x, y, z, 0, 1, 0);
  for (const [axis, v] of [[ear.forwardX, x], [ear.forwardY, y], [ear.forwardZ, z]]) soon ? axis.setTargetAtTime(v, c.currentTime, soon) : (axis.value = v);
}

const turned = ([x, y, z], by) => [x * Math.cos(by) - z * Math.sin(by), y, x * Math.sin(by) + z * Math.cos(by)];
const bearing = (by) => turned([1, 0, 0], by);

// The same thing never sounds the same twice. While a sound is being put
// together, everything in it is this much higher and longer than written.
const own = { pitch: 1, long: 1 };

// What a sound goes through on its way out: whatever it is made of, today; a
// fine tremble; and the first echoes off the ground and whatever stands near.
function voice(g, way) {
  own.pitch = 2 ** (rand(-1.3, 1.3) / 12);
  own.long = rand(0.86, 1.18);
  const into = gain(g * rand(0.80, 1.15)), body = filter('peaking', 2 ** rand(8, 12), rand(0.6, 1.6)), dull = filter('highshelf', 3000);
  body.gain.value = rand(-5, 5);
  dull.gain.value = rand(-5, 1.5);
  const tremble = gain(1), deep = gain(rand(0.12, 0.34)), shake = loop(shiver, rand(0.6, 1.8));
  chain(shake, deep, tremble.gain);
  const pan = place(way);
  chain(into, body, dull, tremble, pan, out);
  for (let i = 0; i < 2; i++) {
    const late = ctx.createDelay(0.1), across = ctx.createStereoPanner();
    late.delayTime.value = rand(0.007, 0.045);
    across.pan.value = rand(-0.6, 0.6);
    chain(tremble, late, filter('lowpass', rand(1200, 3200)), gain(rand(0.02, 0.07)), across, out);
  }
  setTimeout(() => { shake.stop(); tremble.disconnect(); pan.disconnect(); }, 6000);
  return into;
}

// A slow wander between two values, so nothing ever repeats exactly.
function wander(param, low, high, period) {
  const step = () => {
    if (!ctx) return;
    param.setTargetAtTime(rand(low, high), ctx.currentTime, period * 0.4);
    setTimeout(step, period * rand(600, 1400));
  };
  step();
}

/** Call from a click. Safe to call again. */
export function start() {
  if (ctx) { ctx.resume(); return; }
  const Context = window.AudioContext || window.webkitAudioContext;
  if (!Context) return;
  ctx = new Context();
  out = gain(0);
  meter = ctx.createAnalyser();
  meter.fftSize = 2048;
  const limit = ctx.createDynamicsCompressor();
  limit.threshold.value = -14; limit.ratio.value = 5;
  // Below this, small speakers only rattle.
  chain(out, filter('highpass', 48), limit, meter, ctx.destination);
  setVolume(volume);

  noise = buffer(3, (d) => { for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; });
  pink = buffer(9, (d) => {
    let a = 0, b = 0, c = 0;
    for (let i = 0; i < d.length; i++) {
      const w = Math.random() * 2 - 1;
      a = 0.997 * a + 0.0555 * w; b = 0.963 * b + 0.0751 * w; c = 0.57 * c + 0.1538 * w;
      d[i] = (a + b + c + w * 0.05) * 0.6;
    }
    // Cross-fade the ends, or the loop clicks.
    const n = 4000;
    for (let i = 0; i < n; i++) d[i] = d[i] * (i / n) + d[d.length - n + i] * (1 - i / n);
  });

  // Slow noise, for trembling: nothing real holds perfectly still.
  shiver = buffer(7, (d) => {
    let a = 0, b = 0, most = 0;
    for (let i = 0; i < d.length; i++) {
      a += (Math.random() * 2 - 1 - a) * 0.012; b += (a - b) * 0.012;
      d[i] = b; most = Math.max(most, Math.abs(b));
    }
    for (let i = 0; i < d.length; i++) d[i] /= most;
    const n = 6000;
    for (let i = 0; i < n; i++) d[i] = d[i] * (i / n) + d[d.length - n + i] * (1 - i / n);
  });

  // What comes from outside goes through the walls, when there are any.
  walls = filter('lowpass', 20000, 0.3);
  chain(walls, out);

  // Surf: a low body that never stops, and waves that break and hiss away.
  const sea = bed('sea');
  chain(loop(pink, 0.6), filter('highpass', 90), filter('lowpass', 420), gain(0.5), sea);
  const wash = gain(0.1), bright = filter('lowpass', 900);
  chain(loop(pink), filter('highpass', 160), bright, wash, sea);
  // Foam: every breaker hisses, and the sand goes on drinking after it.
  const foam = gain(0.012);
  chain(loop(noise, 0.9), filter('bandpass', 4600, 0.45), foam, sea);
  const wave = () => {
    const t = ctx.currentTime, big = rand(0.5, 1), rise = rand(1.3, 2.1);
    wash.gain.setTargetAtTime(0.75 * big, t, rise * 0.45);
    bright.frequency.setTargetAtTime(1500 + 2200 * big, t, rise * 0.5);
    foam.gain.setTargetAtTime(0.13 * big, t + rise * 0.35, rise * 0.3);
    foam.gain.setTargetAtTime(0.012, t + rise * 1.5, 1.9);
    wash.gain.setTargetAtTime(0.10, t + rise, 1.5);
    bright.frequency.setTargetAtTime(700, t + rise, 1.1);
    setTimeout(wave, rand(5600, 9200)); // about as often as the swash on the sand
  };
  wave();

  // Wind: two bands of air that slide about.
  const wind = bed('wind');
  const low = filter('bandpass', 240, 0.8), high = filter('bandpass', 700, 2.5);
  chain(loop(pink, 0.8), low, gain(0.9), wind);
  chain(loop(pink, 1.1), high, gain(0.22), wind);
  wander(low.frequency, 160, 340, 3.1);
  wander(high.frequency, 480, 980, 2.3);
  chain(loop(noise), filter('bandpass', 5200, 0.6), gain(0.05), bed('grass'));

  const field = bed('crickets');
  for (let i = 0; i < 7; i++) cricket(field);
  // Behind them the ones too many and too far to count: a high soft pulse.
  for (const [f, beat, side] of [[6900, 3.4, 0.6], [7900, 3.05, 3.5]]) {
    const v = gain(0.016), pulse = ctx.createOscillator(), depth = gain(0.013), pan = place(bearing(side));
    pulse.frequency.value = beat; pulse.start();
    chain(pulse, depth, v.gain);
    chain(loop(noise), filter('bandpass', f, 7), v, pan, field);
    wander(pulse.frequency, beat * 0.96, beat * 1.04, 4);
  }

  // Fire: a soft roar and wood that cracks when it feels like it.
  const fire = bed('fire');
  const roar = gain(0.5);
  chain(loop(pink, 0.7), filter('highpass', 110), filter('lowpass', 420), roar, fire);
  wander(roar.gain, 0.3, 0.7, 0.5);
  chain(loop(noise), filter('bandpass', 3200, 0.4), gain(0.022), fire);
  const crack = () => {
    const near = beds.fire.level;
    if (near > 0.01 && ctx.state === 'running') {
      const loudness = Math.random() ** 3;
      burst(fire, { type: 'bandpass', from: rand(900, 3800), q: 1.6, length: rand(0.006, 0.03) + loudness * 0.03, gain: 0.35 + loudness * 1.6 });
    }
    setTimeout(crack, Math.random() < 0.3 ? rand(20, 80) : rand(120, 900));
  };
  crack();
}

// One cricket: short trills of a high thin tone, then a rest. They fall quiet
// when something moves near them, and start again one by one.
let steps = 0; // when a foot last fell
function cricket(to) {
  const pan = place(bearing(rand(0, 6.28))), dim = gain(rand(0.25, 1));
  const pitch = rand(4100, 5600), pulse = rand(0.030, 0.042), shy = rand(0.5, 4);
  const near = dim.gain.value > 0.7;
  chain(dim, pan, to);
  const sing = () => {
    if (ctx.state === 'running' && beds.crickets.level > 0.01 && !(near && ctx.currentTime - steps < shy)) {
      const o = ctx.createOscillator(), v = gain(0);
      const beats = Math.round(rand(3, 5));
      let t = ctx.currentTime + 0.02;
      o.frequency.value = pitch * rand(0.985, 1.015);
      o.start(t);
      for (let i = 0; i < beats; i++, t += pulse) {
        v.gain.setValueAtTime(0, t);
        v.gain.linearRampToValueAtTime(0.05, t + pulse * 0.35);
        v.gain.linearRampToValueAtTime(0, t + pulse * 0.8);
      }
      chain(o, v, dim);
      o.onended = () => v.disconnect();
      o.stop(t);
    }
    setTimeout(sing, Math.random() < 0.08 ? rand(2000, 6000) : rand(380, 620));
  };
  setTimeout(sing, rand(0, 3000));
}

// A steady sound whose loudness follows the player. The surf and the fire lie
// somewhere: two places, close together or far apart. The rest is all round.
function bed(name) {
  const input = gain(1), level = gain(0), far = filter('lowpass', 16000, 0.3);
  // Steady sounds breathe too, each at its own pace.
  const breath = gain(1), deep = gain(0.16);
  chain(loop(shiver, rand(0.10, 0.22)), deep, breath.gain);
  chain(input, breath, far, level);
  const at = [];
  if (name === 'sea' || name === 'fire') {
    for (const late of name === 'sea' ? [0, 0.019] : [0]) {
      const p = place([0, 0, -1]), wait = ctx.createDelay(0.1);
      wait.delayTime.value = late;
      chain(level, wait, gain(name === 'sea' ? 0.7 : 1), p, name === 'fire' ? out : walls);
      at.push(p);
    }
  } else level.connect(walls);
  beds[name] = { gain: level.gain, far: far.frequency, at, level: 0 };
  return input;
}

function setBed(name, level, way, wide = 0) {
  const b = beds[name];
  level *= times(name);
  b.level = level;
  b.gain.setTargetAtTime(level, ctx.currentTime, 0.18);
  if (way) b.at.forEach((p, i) => point(p, turned(way, (i ? 1 : -1) * wide)));
}

export function air({ facing, sea, sea_way, sea_wide, fire, fire_way, wind, grass, crickets, indoors = 0 }) {
  if (!ctx) return;
  face(facing);
  // In a house the walls keep most of the outside out, and all its brightness.
  walls.frequency.setTargetAtTime(20000 * (480 / 20000) ** indoors, ctx.currentTime, 0.2);
  [sea, wind, grass, crickets] = [sea * (1 - 0.35 * indoors), wind * (1 - 0.45 * indoors), grass * (1 - indoors), crickets * (1 - 0.8 * indoors)];
  setBed('sea', 0.035 + 0.55 * sea, sea_way, 0.25 + 1.1 * sea_wide);
  setBed('crickets', crickets * 0.42);
  setBed('fire', fire * 0.55, fire_way);
  setBed('wind', Math.min(wind, 1) * 0.16);
  setBed('grass', grass * wind * 0.2);
  // Far off, only the low part arrives.
  beds.sea.far.setTargetAtTime(700 + 13000 * sea, ctx.currentTime, 0.3);
  beds.fire.far.setTargetAtTime(900 + 14000 * fire, ctx.currentTime, 0.3);
}

// The ship's engines: air dragged through vanes, a low beat under it, and a
// thin note on top that climbs as they do.
let engines = null;
function startEngines() {
  const body = gain(0), dull = filter('lowpass', 900, 0.4), at = place([0, 0, -1]);
  chain(body, dull, at, out);
  const roar = filter('bandpass', 180, 0.6), rush = filter('bandpass', 900, 0.5), air = gain(0), low = gain(0), note = gain(0);
  chain(loop(pink, 0.7), roar, low, body);
  chain(loop(noise, 0.8), rush, air, body);
  // Two pods, never quite in step.
  const tones = [1, 1.012, 2.02].map((by, i) => {
    const o = ctx.createOscillator(), g = gain(i === 2 ? 0.25 : 1);
    o.type = i === 2 ? 'sine' : 'triangle';
    chain(o, g, note); o.start();
    return [o, by];
  });
  const uneven = gain(1), deep = gain(0.14);
  chain(loop(shiver, 0.9), deep, uneven.gain);
  chain(note, uneven, body);
  engines = { body, dull, at, roar, rush, air, low, note, tones };
}

export function engine({ power, speed, near, way, inside }) {
  if (!ctx) return;
  if (!engines) { if (power <= 0) return; startEngines(); }
  const t = ctx.currentTime, e = engines, fast = Math.min(speed / 38, 1);
  const set = (param, v, soon = 0.12) => param.setTargetAtTime(v, t, soon);
  set(e.body.gain, Math.min(power * 4, 1) * near * 0.5 * times('engine'));
  set(e.low.gain, 0.35 + 0.5 * power);
  set(e.air.gain, 0.02 + 0.10 * power * power + 0.12 * fast * fast);
  set(e.note.gain, 0.030 * (0.4 + power));
  set(e.roar.frequency, 90 + 210 * power);
  set(e.rush.frequency, 500 + 1500 * power + 700 * fast);
  for (const [o, by] of e.tones) set(o.frequency, (62 + 118 * power + 16 * fast) * by);
  // Under the hood only the low part gets in; far off, the same.
  set(e.dull.frequency, inside ? 620 + 500 * fast : 500 + 7000 * near);
  point(e.at, way);
}

// A short puff of filtered noise.
function burst(to, { type = 'lowpass', from, till = from, q = 0.7, length, gain: g, attack = 0.002, delay = 0 }) {
  const t = ctx.currentTime + delay * own.long;
  const bent = own.pitch * rand(0.97, 1.03);
  from *= bent; till *= bent; length *= own.long * rand(0.92, 1.08);
  const s = ctx.createBufferSource();
  s.buffer = noise;
  s.playbackRate.value = rand(0.85, 1.15);
  const f = filter(type, from, q), v = gain(0);
  f.frequency.setValueAtTime(from, t);
  f.frequency.exponentialRampToValueAtTime(Math.max(till, 30), t + length);
  v.gain.setValueAtTime(0, t);
  v.gain.linearRampToValueAtTime(g, t + attack);
  v.gain.exponentialRampToValueAtTime(0.0001, t + attack + length);
  chain(s, f, v, to);
  s.start(t, Math.random() * 2.5);
  s.stop(t + attack + length + 0.02);
}

// A struck thing ringing for a moment.
function ring(to, { from, till = from, length, gain: g, delay = 0 }) {
  const t = ctx.currentTime + delay * own.long;
  const bent = own.pitch * rand(0.985, 1.015);
  from *= bent; till *= bent; length *= own.long * rand(0.9, 1.1);
  const o = ctx.createOscillator(), v = gain(0);
  // Struck things buzz a little: the note itself is not quite steady.
  const buzz = loop(shiver, rand(1.5, 4)), cents = gain(rand(8, 30));
  chain(buzz, cents, o.detune);
  buzz.stop(t + length + 0.02);
  o.frequency.setValueAtTime(from, t);
  o.frequency.exponentialRampToValueAtTime(till, t + length);
  v.gain.setValueAtTime(0, t);
  v.gain.linearRampToValueAtTime(g, t + 0.003);
  v.gain.exponentialRampToValueAtTime(0.0001, t + length);
  chain(o, v, to);
  o.start(t);
  o.stop(t + length + 0.02);
}

// A throat: a buzzy tone that leaps up at once and slides down slowly, brightest
// two or three times above its own note. Shaped after a herring gull (XC707075).
function cry(to, f, long, g, delay) {
  const t = ctx.currentTime + delay;
  f *= own.pitch ** 0.5 * rand(0.985, 1.015);
  const o = ctx.createOscillator(), shake = ctx.createOscillator(), depth = gain(f * 0.012);
  const v = gain(0), low = filter('highpass', f * 1.2, 0.5), beak = filter('peaking', f * 2.3, 1.2), top = filter('peaking', f * 3.4, 1.5);
  beak.gain.value = 13; top.gain.value = 8;
  o.type = 'sawtooth';
  o.frequency.setValueAtTime(f * 0.72, t);
  o.frequency.exponentialRampToValueAtTime(f * 1.12, t + 0.035);
  o.frequency.exponentialRampToValueAtTime(f * 0.95, t + long * 0.35);
  o.frequency.exponentialRampToValueAtTime(f * 0.80, t + long);
  shake.frequency.value = rand(26, 38);
  chain(shake, depth, o.frequency);
  // It cracks and wavers like any voice.
  const waver = loop(shiver, rand(2, 5)), cents = gain(rand(25, 70));
  chain(waver, cents, o.detune);
  waver.stop(t + long + 0.02);
  v.gain.setValueAtTime(0, t);
  v.gain.linearRampToValueAtTime(g, t + 0.03);
  v.gain.linearRampToValueAtTime(g * 0.7, t + long * 0.75);
  v.gain.exponentialRampToValueAtTime(0.0001, t + long);
  chain(o, low, beak, top, filter('lowpass', 7000), v, to);
  // Breath in it: no throat is a clean note.
  burst(to, { type: 'bandpass', from: f * 2.4, till: f * 1.8, q: 1.2, length: long, gain: g * 0.35, attack: 0.02, delay });
  o.start(t); shake.start(t);
  o.stop(t + long + 0.02); shake.stop(t + long + 0.02);
}

const makes = {
  // A heel, then the toe a moment later: one thud is not a foot.
  step_sand: (to) => {
    const toe = rand(0.09, 0.13);
    burst(to, { type: 'bandpass', from: rand(900, 1400), till: 500, q: 0.7, length: 0.08, gain: rand(0.35, 0.5), attack: 0.015 });
    burst(to, { type: 'bandpass', from: rand(1700, 2500), till: 1100, q: 0.6, length: 0.12, gain: rand(0.2, 0.34), attack: 0.035, delay: toe });
  },
  step_grass: (to) => {
    burst(to, { type: 'bandpass', from: rand(2400, 3400), till: 1500, q: 0.5, length: 0.09, gain: rand(0.12, 0.2), attack: 0.03 });
    burst(to, { type: 'bandpass', from: rand(2800, 4200), till: 1900, q: 0.5, length: 0.13, gain: rand(0.14, 0.24), attack: 0.04, delay: rand(0.08, 0.12) });
    burst(to, { from: 260, till: 110, length: 0.08, gain: 0.45 });
  },
  step_dirt: (to) => {
    burst(to, { from: rand(380, 520), till: 130, length: 0.09, gain: 0.7 });
    burst(to, { type: 'bandpass', from: rand(1700, 2600), q: 0.8, length: 0.07, gain: rand(0.12, 0.22), attack: 0.012, delay: rand(0.08, 0.12) });
  },
  step_stone: (to) => {
    burst(to, { type: 'bandpass', from: rand(1500, 2100), till: 700, q: 1.2, length: 0.045, gain: 0.55 });
    burst(to, { from: 330, till: 120, length: 0.06, gain: 0.5 });
    burst(to, { type: 'bandpass', from: rand(2200, 3200), till: 1500, q: 0.9, length: 0.05, gain: rand(0.12, 0.22), attack: 0.01, delay: rand(0.08, 0.12) });
  },
  step_wood: (to) => {
    const f = rand(92, 124);
    ring(to, { from: f, till: f * 0.82, length: 0.14, gain: 0.55 });
    ring(to, { from: f * 2.7, till: f * 2.4, length: 0.06, gain: 0.14 });
    burst(to, { from: rand(700, 1100), till: 220, length: 0.05, gain: 0.35 });
    if (Math.random() < 0.09) ring(to, { from: rand(380, 520), till: rand(300, 620), length: 0.22, gain: 0.018 }); // a board complains
  },
  step_water: (to) => {
    burst(to, { type: 'bandpass', from: rand(700, 1100), till: 1900, q: 0.8, length: 0.24, gain: 0.45, attack: 0.03 });
    bubbles(to, 3, 0.10);
  },
  splash: (to, loud) => {
    burst(to, { type: 'bandpass', from: 1500, till: 600, q: 0.5, length: 0.25 + 0.35 * loud, gain: 0.9, attack: 0.008 });
    burst(to, { type: 'highpass', from: 3500, length: 0.5 * loud + 0.1, gain: 0.16, attack: 0.05, delay: 0.05 });
    ring(to, { from: 190, till: 70, length: 0.16, gain: 0.4 * loud });
    bubbles(to, 4 + Math.round(loud * 5), 0.16);
  },
  flare: (to) => {
    burst(to, { type: 'lowpass', from: 300, till: 1100, length: 1.4, gain: 0.8, attack: 0.18 });
    for (let i = 0; i < 9; i++) burst(to, { type: 'bandpass', from: rand(1800, 4200), q: 2, length: rand(0.01, 0.04), gain: rand(0.2, 0.7), delay: rand(0.05, 1.6) });
  },
  hiss: (to) => {
    burst(to, { type: 'highpass', from: 2600, till: 5200, length: 0.7, gain: 0.35, attack: 0.01 });
    bubbles(to, 4, 0.08);
  },
  catch: (to) => {
    burst(to, { type: 'bandpass', from: 500, till: 1400, q: 0.6, length: 0.35, gain: 0.35, attack: 0.09 });
  },
  oar: (to) => {
    // Leather and wood working in the lock.
    const f = rand(240, 330);
    ring(to, { from: f, till: f * 1.22, length: 0.16, gain: 0.05 });
    burst(to, { type: 'bandpass', from: f * 3, till: f * 3.8, q: 6, length: 0.18, gain: 0.16, attack: 0.05 });
    ring(to, { from: 118, till: 96, length: 0.09, gain: 0.28, delay: 0.02 });
  },
  gull: (to) => {
    // One long call that breaks upward, or the laughing run down.
    const laugh = Math.random() < 0.45, pitch = rand(0.92, 1.1);
    const calls = laugh ? Math.round(rand(4, 7)) : Math.round(rand(1, 3));
    let when = 0;
    for (let i = 0; i < calls; i++) {
      const long = laugh ? rand(0.16, 0.22) : rand(0.38, 0.6);
      const f = pitch * (laugh ? 1420 - i * 40 : 1330);
      cry(to, f, long, (laugh ? 0.10 : 0.13) * (1 - i / (calls * 1.6)), when);
      when += long + (laugh ? rand(0.05, 0.09) : rand(0.25, 0.5));
    }
  },
  rung: (to) => {
    const f = rand(520, 760);
    ring(to, { from: f, length: 0.09, gain: 0.16 });
    burst(to, { from: 700, till: 180, length: 0.05, gain: 0.45 });
  },
  hood: (to) => {
    // Rollers in a dry rail, then the stop.
    burst(to, { type: 'bandpass', from: 700, till: 1500, q: 1.1, length: 0.75, gain: 0.35, attack: 0.12 });
    burst(to, { type: 'bandpass', from: 2600, till: 3100, q: 5, length: 0.6, gain: 0.06, attack: 0.2 });
    ring(to, { from: 150, till: 120, length: 0.14, gain: 0.5, delay: 0.8 });
  },
  legs: (to) => {
    burst(to, { type: 'bandpass', from: 380, till: 620, q: 3, length: 0.95, gain: 0.28, attack: 0.1 });
    ring(to, { from: 130, till: 104, length: 0.16, gain: 0.5, delay: 0.95 });
  },
  touchdown: (to, loud) => {
    ring(to, { from: 74, till: 52, length: 0.32, gain: 0.8 });
    burst(to, { from: 480, till: 110, length: 0.22, gain: 0.7 * loud + 0.2 });
    burst(to, { type: 'bandpass', from: 1900, till: 900, q: 0.8, length: 0.4, gain: 0.12, attack: 0.05, delay: 0.05 });
  },
  clang: (to, loud) => {
    const f = rand(170, 230);
    for (const [by, g, long] of [[1, 0.5, 0.7], [2.41, 0.3, 0.5], [3.87, 0.18, 0.34], [5.9, 0.1, 0.2]]) ring(to, { from: f * by, till: f * by * 0.985, length: long * (0.5 + 0.5 * loud), gain: g });
    burst(to, { from: 1500, till: 260, length: 0.09, gain: 0.7 });
  },
  knock_heavy: (to) => {
    const f = rand(105, 135);
    ring(to, { from: f, till: f * 0.9, length: 0.26, gain: 0.8 });
    ring(to, { from: f * 2.32, length: 0.14, gain: 0.32 });
    ring(to, { from: f * 4.1, length: 0.06, gain: 0.15 });
    burst(to, { from: 900, till: 200, length: 0.05, gain: 0.5 });
  },
  knock_light: (to) => {
    const f = rand(310, 430);
    ring(to, { from: f, length: 0.11, gain: 0.4 });
    ring(to, { from: f * 2.6, length: 0.05, gain: 0.2 });
    burst(to, { from: 1800, till: 500, length: 0.03, gain: 0.35 });
  },
  knock_stone: (to) => {
    const f = rand(1700, 2600);
    ring(to, { from: f, length: 0.035, gain: 0.25 });
    ring(to, { from: f * 1.63, length: 0.022, gain: 0.15 });
    burst(to, { type: 'bandpass', from: 1400, q: 1, length: 0.03, gain: 0.5 });
  },
};

function bubbles(to, count, loud) {
  for (let i = 0; i < count; i++) {
    const f = rand(320, 900);
    ring(to, { from: f, till: f * rand(1.4, 2.1), length: rand(0.03, 0.08), gain: loud * rand(0.3, 1), delay: rand(0.05, 0.4) });
  }
}

export function play({ what, gain: g, way }) {
  if (!ctx || ctx.state !== 'running' || !makes[what] || g < 0.004) return;
  if (what.startsWith('step_')) steps = ctx.currentTime;
  g *= times(what.startsWith('step_') ? 'steps' : what);
  makes[what](voice(g * 0.38, way), Math.min(g, 1.5));
  own.pitch = own.long = 1;
}

export function setVolume(v) {
  volume = v;
  // Hearing is not linear: square it, so the slider feels even.
  if (ctx) out.gain.setTargetAtTime(v * v * (hushed ? 0.35 : 1), ctx.currentTime, 0.25);
}

/** Quieter while a menu is open. */
export function hush(on) {
  hushed = on;
  setVolume(volume);
}

/** How loud it is right now, for the browser test. */
export function level() {
  if (!ctx) return 0;
  const d = new Float32Array(meter.fftSize);
  meter.getFloatTimeDomainData(d);
  return Math.sqrt(d.reduce((a, v) => a + v * v, 0) / d.length);
}

/** How much louder the right ear hears something in the east, facing north and
 *  then south. For the browser test; it uses nothing that is playing. */
export async function sides() {
  const heard = async (north) => {
    const c = new OfflineAudioContext(2, 24000, 48000);
    const s = c.createBufferSource(), b = c.createBuffer(1, 24000, 48000), d = b.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    s.buffer = b; s.start();
    const p = place([0, 0, 1], c);
    s.connect(p).connect(c.destination);
    face([north, 0, 0], c, 0);
    const out = await c.startRendering();
    const loud = (side) => Math.sqrt(out.getChannelData(side).reduce((a, v) => a + v * v, 0));
    return loud(1) / loud(0);
  };
  return { north: await heard(1), south: await heard(-1) };
}

document.addEventListener('visibilitychange', () => {
  if (ctx) document.hidden ? ctx.suspend() : ctx.resume();
});
