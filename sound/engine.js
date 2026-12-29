// Sound engine. Generates sound from learned models (models.js); it never plays a recording.
// Runs in browsers and in Node.
(function (root) {
'use strict';
const TAU = Math.PI * 2, BLOCK = 128;
const clamp = (x, a, b) => x < a ? a : x > b ? b : x;
const lerp = (a, b, t) => a + (b - a) * t;

/* ---------- building blocks ---------- */

class Rng {
  constructor(seed) { this.s = seed >>> 0 || 1; }
  next() { let t = this.s = (this.s + 0x6D2B79F5) | 0; t = Math.imul(t ^ t >>> 15, 1 | t); t ^= t + Math.imul(t ^ t >>> 7, 61 | t); return ((t ^ t >>> 14) >>> 0) / 4294967296; }
  bi() { return this.next() * 2 - 1; }
  range(a, b) { return a + (b - a) * this.next(); }
  log(a, b) { return a * Math.pow(b / a, this.next()); }
  exp() { return -Math.log(1 - this.next()); }
  pick(a) { return a[Math.floor(this.next() * a.length)]; }
}

// State-variable filter, stable while its cutoff moves.
class Svf {
  constructor(sr) { this.sr = sr; this.a = this.b = 0; this.set(1000, .7); }
  set(f, q) {
    const g = Math.tan(Math.PI * clamp(f, 10, this.sr * .45) / this.sr);
    this.k = 1 / q; this.a1 = 1 / (1 + g * (g + this.k)); this.a2 = g * this.a1; this.a3 = g * this.a2; return this;
  }
  run(x) {
    const v3 = x - this.b, v1 = this.a1 * this.a + this.a2 * v3, v2 = this.b + this.a2 * this.a + this.a3 * v3;
    this.a = 2 * v1 - this.a; this.b = 2 * v2 - this.b; this.bp = v1 * this.k; this.lp = v2; return v2;
  }
  lpf(x) { return this.run(x); }
  bpf(x) { this.run(x); return this.bp; }
  hpf(x) { this.run(x); return x - this.bp - this.lp; }
}

class Pink {
  constructor(r) { this.r = r; this.a = this.b = this.c = 0; }
  next() {
    const w = this.r.bi();
    this.a = .99765 * this.a + w * .0990460; this.b = .96300 * this.b + w * .2965164; this.c = .57 * this.c + w * 1.0526913;
    return (this.a + this.b + this.c + w * .1848) * .28;
  }
}

// Slowly wandering value in 0..1, for gusts and other natural drift.
class Drift {
  constructor(r, sr, seconds) { this.r = r; this.n = seconds * sr / BLOCK; this.y = this.from = r.next(); this.to = r.next(); this.t = 0; this.len = this.n; }
  step(rate = 1) {
    this.t += rate;
    if (this.t >= this.len) { this.t = 0; this.from = this.to; this.to = this.r.next(); this.len = this.n * this.r.range(.5, 1.6); }
    const u = this.t / this.len; return this.y = lerp(this.from, this.to, u * u * (3 - 2 * u));
  }
}

// Pool of short events: ringing tones (bubbles, taps, chimes) and noise bursts (crackle, grit).
class Grains {
  constructor(sr, r, max = 400) { this.sr = sr; this.r = r; this.max = max; this.list = []; }
  // f Hz, tau decay seconds, rise = pitch change per second as a fraction of f
  ring(delay, f, tau, amp, pan = 0, rise = 0, attack = .0004) {
    if (this.list.length >= this.max || f > this.sr * .45) return;
    this.list.push({ d: delay * this.sr | 0, n: 0, p: 0, w: TAU * f / this.sr, dw: TAU * f * rise / this.sr / this.sr, e: 1, k: Math.exp(-1 / (tau * this.sr)), a: amp, at: Math.max(1, attack * this.sr), l: Math.sqrt(.5 - pan * .5), r: Math.sqrt(.5 + pan * .5), f: null });
  }
  burst(delay, f, q, tau, amp, pan = 0, attack = .0002) {
    if (this.list.length >= this.max) return;
    this.list.push({ d: delay * this.sr | 0, n: 0, p: 0, w: 0, dw: 0, e: 1, k: Math.exp(-1 / (tau * this.sr)), a: amp, at: Math.max(1, attack * this.sr), l: Math.sqrt(.5 - pan * .5), r: Math.sqrt(.5 + pan * .5), f: new Svf(this.sr).set(f, q) });
  }
  render(L, R, n) {
    const g = this.list, wMax = Math.PI * .9;
    for (let j = g.length - 1; j >= 0; j--) {
      const o = g[j]; let i = 0;
      if (o.d >= n) { o.d -= n; continue; }
      i = o.d; o.d = 0;
      for (; i < n; i++) {
        let s;
        if (o.f) s = o.f.bpf(this.r.bi()) * 1.6; else { s = Math.sin(o.p); o.p += o.w; o.w = Math.min(wMax, o.w + o.dw); }
        s *= o.e * o.a; if (o.n < o.at) s *= o.n / o.at;
        o.n++; o.e *= o.k; L[i] += s * o.l; R[i] += s * o.r;
      }
      if (o.e < .0005) { g[j] = g[g.length - 1]; g.pop(); }
    }
  }
}

// Sung notes with a drawn pitch contour: birds, frogs, owls.
class Notes {
  constructor(sr, r) { this.sr = sr; this.r = r; this.list = []; }
  // c: {at,dur,f:[Hz...],amp,pan,vib,vibHz,am,amHz,h2,h3,breath,skew}
  add(c) { this.list.push(Object.assign({ at: 0, amp: 1, pan: 0, vib: 0, vibHz: 30, am: 0, amHz: 30, h2: .08, h3: .03, breath: 0, skew: .3, n: 0, p: 0 }, c, { d: (c.at || 0) * this.sr | 0, len: c.dur * this.sr, bf: c.breath ? new Svf(this.sr) : null })); }
  render(L, R, n) {
    for (let j = this.list.length - 1; j >= 0; j--) {
      const c = this.list[j]; if (c.d >= n) { c.d -= n; continue; }
      let i = c.d; c.d = 0; const F = c.f, m = F.length - 1, l = Math.sqrt(.5 - c.pan * .5), r = Math.sqrt(.5 + c.pan * .5);
      for (; i < n && c.n < c.len; i++, c.n++) {
        const u = c.n / c.len, x = u * m, k = Math.min(m - 1, x | 0), z = x - k, t = c.n / this.sr;
        const f = lerp(F[k], F[k + 1], z * z * (3 - 2 * z)) * (1 + c.vib * Math.sin(TAU * c.vibHz * t));
        c.p += TAU * f / this.sr;
        const v = u < c.skew ? u / c.skew : (1 - u) / (1 - c.skew), env = v * v * (3 - 2 * v);
        let s = Math.sin(c.p) + c.h2 * Math.sin(2 * c.p) + c.h3 * Math.sin(3 * c.p);
        if (c.bf) { if (!(c.n & 31)) c.bf.set(f * 1.5, 1.2); s += c.breath * c.bf.bpf(this.r.bi()); }
        s *= env * c.amp * (1 - c.am * (.5 + .5 * Math.sin(TAU * c.amHz * t)));
        L[i] += s * l; R[i] += s * r;
      }
      if (c.n >= c.len) this.list.splice(j, 1);
    }
  }
}

class Voice {
  constructor(sr, r) { this.sr = sr; this.r = r; this.dt = BLOCK / sr; this.t = 0; this.g = new Grains(sr, r); this.init(); }
  init() {}
  trigger() {}
  cue() {} // the engine replaces this: cue(type, data, delay) tells a picture what is about to be heard
  // calls fn(delaySeconds) for each random event due in this block
  poisson(rate, fn) { let t = this.r.exp() / Math.max(rate, 1e-6); while (t < this.dt) { fn(t); t += this.r.exp() / rate; } }
}

/* ---------- sounds ---------- */

class Waves extends Voice {
  init() { this.w = []; this.nextIn = .2; this.pl = new Pink(this.r); this.pr = new Pink(this.r); this.bl = new Svf(this.sr).set(620, .5); this.br = new Svf(this.sr).set(620, .5); this.sw = new Drift(this.r, this.sr, 4); }
  trigger() { this.nextIn = 0; }
  process(L, R, n, p) {
    if ((this.nextIn -= this.dt) <= 0) {
      const size = p.size * this.r.range(.65, 1.15), F = () => new Svf(this.sr);
      this.w.push({ t: 0, size, rise: this.r.range(1.6, 2.8), fall: this.r.range(1.4, 2.4) * (.7 + size * .6), wash: this.r.range(3, 4.6), pan: this.r.range(-.6, .6), dir: this.r.pick([-1, 1]), a: F(), b: F(), h1: F().set(2600, .6), h2: F().set(2600, .6), lo: F(), bub: 0 });
      this.nextIn = p.period * this.r.range(.75, 1.3);
    }
    const base = (.10 + .14 * this.sw.step()) * (.4 + p.size * .7);
    for (let i = 0; i < n; i++) { L[i] += this.bl.bpf(this.pl.next()) * base * 2; R[i] += this.br.bpf(this.pr.next()) * base * 2; }
    for (let j = this.w.length - 1; j >= 0; j--) {
      const w = this.w[j]; w.t += this.dt; const x = w.t - w.rise;
      const crash = x < 0 ? Math.pow(w.t / w.rise, 3.2) : Math.exp(-x / w.fall);
      const foam = x < 0 ? Math.pow(w.t / w.rise, 7) * .5 : Math.min(1, .5 + x * 1.2) * Math.exp(-Math.max(0, x - .4) / w.wash);
      if (x > w.wash * 5) { this.w.splice(j, 1); continue; }
      const open = x < 0 ? Math.pow(w.t / w.rise, 2) : Math.exp(-x / (w.fall * 1.1));
      w.a.set(500 + 5200 * open * (.5 + w.size * .5), .6); w.b.set(500 + 4900 * open * (.5 + w.size * .5), .6); w.lo.set(60 + 90 * w.size, .7);
      const pan = clamp(w.pan + w.dir * clamp(x, -1, 4) * .18, -.85, .85), gl = Math.sqrt(.5 - pan * .5), gr = Math.sqrt(.5 + pan * .5);
      const A = crash * w.size * 1.15, H = foam * p.foam * .26, B = crash * w.size * w.size * .3;
      for (let i = 0; i < n; i++) {
        const nl = this.pl.next(), nr = this.pr.next(), low = w.lo.lpf(nl) * B;
        w.bub += (Math.abs(this.r.bi()) - w.bub) * .02; const fz = .3 + w.bub * 1.4;
        L[i] += (w.a.lpf(nl - (w.zl = (w.zl || 0) + (nl - (w.zl || 0)) * .045)) * A * 1.5 + w.h1.hpf(nl) * H * 2 * fz) * gl * 1.4 + low;
        R[i] += (w.b.lpf(nr - (w.zr = (w.zr || 0) + (nr - (w.zr || 0)) * .045)) * A * 1.5 + w.h2.hpf(nr) * H * 2 * fz) * gr * 1.4 + low;
      }
      this.poisson(420 * foam * p.foam, d => this.g.ring(d, this.r.log(1400, 7000), this.r.range(.001, .004), .05 * this.r.next() * foam, this.r.bi() * .8, 4));
    }
    this.g.render(L, R, n);
  }
}

class Rain extends Voice {
  init() { const f = () => new Svf(this.sr); this.a = f().set(380, .6); this.b = f().set(380, .6); this.c = f(); this.d = f(); this.pl = new Pink(this.r); this.pr = new Pink(this.r); this.dr = new Drift(this.r, this.sr, 5); }
  process(L, R, n, p) {
    const k = p.intensity, wash = (.05 + .5 * k * k) * (.85 + .3 * this.dr.step()), S = p.surface;
    const top = [7500, 4200, 9500][S]; this.c.set(top, .6); this.d.set(top, .6);
    for (let i = 0; i < n; i++) { L[i] += this.c.lpf(this.a.hpf(this.pl.next())) * wash; R[i] += this.d.lpf(this.b.hpf(this.pr.next())) * wash; }
    this.poisson(30 + 900 * k * k, d => {
      const r = this.r, amp = Math.pow(r.next(), 5) * .5 + .015, pan = r.bi() * .95;
      if (S === 0) this.g.burst(d, r.log(1800, 8500), 1.4, r.range(.0012, .005), amp, pan);          // leaves and ground
      else if (S === 1) { this.g.burst(d, r.log(900, 3500), 1, .003, amp * .8, pan); if (amp > .06) this.g.ring(d, r.pick([190, 310, 420, 570]) * r.range(.95, 1.05), r.range(.015, .04), amp * .5, pan); } // roof
      else { this.g.burst(d, r.log(3000, 9500), 1.2, .0015, amp * .6, pan); if (r.next() < .3) this.g.ring(d + r.range(.004, .02), r.log(700, 3800), r.range(.003, .009), amp * .4, pan, r.range(0, 3)); } // puddles
    });
    // close drops: mostly a dull wet splat, with only a faint, very short ring
    this.poisson(p.drips * 7, d => { const r = this.r, q = r.bi() * .8, a = .25 + .75 * r.next() * r.next(); this.g.burst(d, r.log(900, 3200), .7, r.range(.003, .009), .16 * a, q); this.g.burst(d + r.range(.004, .02), r.log(2500, 6500), .9, .002, .07 * a, q); this.g.ring(d + .003, r.log(380, 1300), r.range(.005, .012), .05 * a, q, r.range(0, 2), .001); });
    this.g.render(L, R, n);
  }
}

class Thunder extends Voice {
  init() { this.s = []; this.nextIn = 1.2; }
  trigger() { this.nextIn = 0; }
  strike(near) {
    const r = this.r, claps = [], N = 9 + r.next() * 10 | 0, len = r.range(4, 7.5);
    claps.push({ t: 0, a: 1, d: r.range(.35, .7), at: lerp(.25, .004, near), pan: r.bi() * .3 });
    for (let i = 0; i < N; i++) { const t = Math.pow(r.next(), 1.3) * len; claps.push({ t, a: r.range(.25, .95) * Math.exp(-t / len * 1.5), d: r.range(.25, 1), at: r.range(.03, .3), pan: r.bi() * .8 }); }
    const F = () => new Svf(this.sr); this.s.push({ t: 0, len: len + 5, near, claps, a: F(), b: F(), a2: F(), b2: F(), sub: F().set(55, .8), pl: new Pink(r), pr: new Pink(r) });
    if (near > .45) for (let i = 0, t = 0; i < 26; i++) { t += r.exp() * .022; this.g.burst(t, r.log(700, 5500), .7, r.range(.006, .035), near * r.range(.2, .9) * Math.exp(-t * 2.5), r.bi() * .5); }
  }
  process(L, R, n, p) {
    if ((this.nextIn -= this.dt) <= 0) { this.strike(clamp(p.close + this.r.bi() * .15, 0, 1)); this.nextIn = p.every * this.r.range(.6, 1.5) + 2; }
    for (let j = this.s.length - 1; j >= 0; j--) {
      const s = this.s[j]; s.t += this.dt; if (s.t > s.len) { this.s.splice(j, 1); continue; }
      let gl = 0, gr = 0;
      for (const c of s.claps) { const x = s.t - c.t; if (x < 0) continue; const e = c.a * (x < c.at ? x / c.at : Math.exp(-(x - c.at) / c.d)); gl += e * (1 - c.pan) * .5; gr += e * (1 + c.pan) * .5; }
      const f = 95 + lerp(300, 3800, s.near * s.near) * Math.exp(-s.t / .7) + 260 * Math.exp(-s.t / 3.5);
      s.a.set(f, .6); s.b.set(f * 1.05, .6); s.a2.set(f * 2.6, .6); s.b2.set(f * 2.6, .6);
      s.gl = s.gl || 0; s.gr = s.gr || 0; const dl = (gl - s.gl) / n, dr = (gr - s.gr) / n;
      for (let i = 0; i < n; i++) {
        s.gl += dl; s.gr += dr; const x = s.pl.next(), y = s.pr.next(), sub = s.sub.lpf(x) * (s.gl + s.gr) * .45;
        L[i] += s.a2.lpf(s.a.lpf(x - (s.zl = (s.zl || 0) + (x - (s.zl || 0)) * .008))) * s.gl * 3.4 + sub; R[i] += s.b2.lpf(s.b.lpf(y - (s.zr = (s.zr || 0) + (y - (s.zr || 0)) * .008))) * s.gr * 3.4 + sub;
      }
    }
    this.g.render(L, R, n);
  }
}

class Wind extends Voice {
  init() { const r = this.r, sr = this.sr; this.bands = [[190, .6, 1], [430, .8, .95], [950, 1.2, .5]].map(b => ({ b, l: new Svf(sr), r: new Svf(sr), d: new Drift(r, sr, 2.2), e: new Drift(r, sr, 3) })); this.w = [new Svf(sr), new Svf(sr)]; this.gust = new Drift(r, sr, 3.2); this.fl = new Drift(r, sr, .35); this.wd = new Drift(r, sr, 1.4); this.lf = new Svf(sr); this.rf = new Svf(sr); this.pl = new Pink(r); this.pr = new Pink(r); this.old = 0; }
  process(L, R, n, p) {
    const g = lerp(.5, this.gust.step(), .35 + p.gusts * .65) * .85 + this.fl.step() * .15, s = p.strength * (.35 + g * .9), G = s * s;
    const hz = .55 + s * .75;
    for (const b of this.bands) { const m = .55 + b.d.step() * .7; b.gl = b.b[2] * G * (.6 + b.d.y * .8); b.gr = b.b[2] * G * (.6 + b.e.step() * .8); b.l.set(b.b[0] * hz * m, b.b[1]); b.r.set(b.b[0] * hz * m * 1.07, b.b[1]); }
    const wf = 480 + 620 * g * p.strength + 260 * this.wd.step(); this.w[0].set(wf, 22); this.w[1].set(wf * 1.51, 26);
    const W = p.whistle * G * G * 2.4, V = p.leaves * G * .34; this.lf.set(3200 + 1500 * g, .5); this.rf.set(3500 + 1500 * g, .5);
    for (let i = 0; i < n; i++) {
      const a = this.pl.next(), c = this.pr.next(); let l = 0, r = 0;
      for (const b of this.bands) { l += b.l.bpf(a) * b.gl; r += b.r.bpf(c) * b.gr; }
      const w = this.w[0].bpf(a) * W + this.w[1].bpf(c) * W * .4;
      L[i] += l * 1.7 + w + this.lf.bpf(a) * V; R[i] += r * 1.7 + w * .8 + this.rf.bpf(c) * V;
    }
    this.poisson(p.leaves * G * 260, d => this.g.burst(d, this.r.log(2500, 8000), 1.2, this.r.range(.002, .008), .07 * this.r.next(), this.r.bi() * .8));
    this.g.render(L, R, n);
  }
}

class Stream extends Voice {
  init() { this.g.max = 700; const f = () => new Svf(this.sr); this.a = f().set(650, .6); this.b = f().set(720, .6); this.h = f().set(3000, .6); this.h2 = f().set(3000, .6); this.pl = new Pink(this.r); this.pr = new Pink(this.r); this.ds = [0, 1, 2, 3].map(i => ({ d: new Drift(this.r, this.sr, .5 + i * .2), pan: -.75 + i * .5, f: 1 - i * .12 })); }
  process(L, R, n, p) {
    // Each bubble rings at 3 / radius (Minnaert) and rises in pitch as it nears the surface.
    for (const c of this.ds) { const a = c.d.step(); this.poisson((25 + 190 * p.flow) * (.25 + a * 1.5), d => { const r = this.r, f = r.log(420, 3800) * c.f * lerp(1.35, .7, p.depth), big = Math.pow(700 / f, .55); this.g.ring(d, f, clamp(.03 * 700 / f, .004, .045), Math.pow(r.next(), 2.5) * .15 * big, clamp(c.pan + r.bi() * .3, -1, 1), r.next() < .4 ? r.range(1, 9) : r.range(0, 1), .001); }); }
    const N = .06 + .3 * p.flow * p.flow, H = .015 + .075 * p.flow;
    for (let i = 0; i < n; i++) { const x = this.pl.next(), y = this.pr.next(); L[i] += this.a.bpf(x) * N + this.h.hpf(x) * H; R[i] += this.b.bpf(y) * N + this.h2.hpf(y) * H; }
    this.g.render(L, R, n);
  }
}

class Fire extends Voice {
  init() { const f = () => new Svf(this.sr); this.lo = f().set(130, .6); this.lo2 = f().set(140, .6); this.hs = f().set(3500, .6); this.mid = f().set(500, .6); this.pl = new Pink(this.r); this.pr = new Pink(this.r); this.fl = new Drift(this.r, this.sr, .16); this.fr = new Drift(this.r, this.sr, .2); this.hd = new Drift(this.r, this.sr, 1.1); this.cl = new Drift(this.r, this.sr, .6); }
  trigger() { this.pop(0, 1); }
  pop(d, a) { const r = this.r, q = r.bi() * .5; this.g.burst(d, r.log(900, 2600), .8, .008, a * .9, q); this.g.burst(d, 5200, .8, .0018, a * .8, q); this.g.ring(d, r.range(110, 190), .02, a * .4, q); for (let i = 0; i < 5; i++) this.g.burst(d + r.exp() * .05, r.log(2500, 9000), 1.5, .0015, a * .3 * r.next(), q); }
  process(L, R, n, p) {
    const a = this.fl.step(), b = this.fr.step(), h = Math.pow(this.hd.step(), 4) * p.size * .16 + .012, S = .25 + p.size;
    for (let i = 0; i < n; i++) { const x = this.pl.next(), y = this.pr.next(), m = this.mid.bpf(x) * .06 * S * (a + b), z = this.hs.hpf(this.r.bi()) * h * .5; L[i] += this.lo.lpf(x) * (.25 + a) * S * .3 + m * 2 + z; R[i] += this.lo2.lpf(y) * (.25 + b) * S * .3 + m * 2 + z; }
    const c = this.cl.step();
    this.poisson(p.crackle * (10 + 80 * c * c * c), d => { const r = this.r; this.g.burst(d, r.log(1500, 9500), r.range(.8, 2.5), r.log(.0005, .004), Math.min(1.1, .035 / Math.pow(r.next() + .012, .8)), r.bi() * .65); });
    this.poisson(p.crackle * .55, d => this.pop(d, this.r.range(.25, .8)));
    this.g.render(L, R, n);
  }
}

// Each species returns one phrase: a list of notes {at,dur,f,...}.
const BIRDS = {
  robin(r) { const o = []; let t = 0; for (let i = 0, n = 3 + r.next() * 3 | 0; i < n; i++) { const f = r.range(2100, 3100), d = r.range(.16, .28), up = r.pick([1.22, .82, 1.12]); o.push({ at: t, dur: d, f: [f, f * up, f * r.range(.9, 1.1), f * up * r.range(.9, 1.05)], amp: r.range(.7, 1), h2: .06 }); t += d + r.range(.05, .12); } return o; },
  tit(r) { const f = r.range(3700, 4200), o = []; for (let i = 0; i < 4; i++) { o.push({ at: i * .34, dur: .13, f: [f * 1.18, f * 1.2, f * 1.16], amp: 1 }, { at: i * .34 + .16, dur: .14, f: [f * .9, f * .89], amp: .75 }); } return o; },
  sparrow(r) { const f = r.range(3300, 4300), o = []; let t = 0; for (let i = 0, n = 2 + r.next() * 5 | 0; i < n; i++) { o.push({ at: t, dur: r.range(.06, .1), f: [f * .85, f * 1.35, f * .95, f * .7], amp: r.range(.6, 1), h2: .22, h3: .08, am: .3, amHz: 95, skew: .2 }); t += r.range(.22, .42); } return o; },
  warbler(r) { const f = r.range(4300, 5400), o = [], n = 14 + r.next() * 10 | 0; for (let i = 0; i < n; i++) o.push({ at: i * .068, dur: .055, f: [f * 1.3 * (1 - i * .008), f * .82 * (1 - i * .008)], amp: Math.min(1, .3 + i * .09), h2: .05 }); return o; },
  wren(r) { const o = []; let t = 0; for (let s = 0; s < 4; s++) { const f = r.range(3400, 6000), g = f * r.range(.65, 1.4), k = 3 + r.next() * 7 | 0, d = r.range(.03, .08); for (let i = 0; i < k; i++) { o.push({ at: t, dur: d, f: [f, g, f * r.range(.95, 1.05)], amp: r.range(.7, 1) }); t += d * 1.25; } t += .04; } return o; },
  blackbird(r) { const o = []; let t = 0; for (let i = 0; i < 4; i++) { const f = r.range(1600, 2500), d = r.range(.14, .36); o.push({ at: t, dur: d, f: [f, f * r.range(.85, 1.2), f * r.range(.85, 1.2)], amp: 1, vib: r.next() < .3 ? .03 : 0, vibHz: 24, h2: .1 }); t += d + r.range(.02, .09); } for (let i = 0; i < 5; i++) { const f = r.range(4500, 6500); o.push({ at: t, dur: .04, f: [f, f * r.range(.7, 1.3)], amp: .3 }); t += .05; } return o; },
};
class Birds extends Voice {
  init() { this.n = new Notes(this.sr, this.r); this.b = []; this.air = new Pink(this.r); this.names = Object.keys(BIRDS); }
  make(i) { const r = this.r, sp = this.names[(i + (this.off ??= r.next() * 6 | 0)) % 6]; return { sp, songs: [0, 1, 2].map(() => BIRDS[sp](r)), pan: r.bi() * .9, far: r.range(.25, 1), wait: i * .5 + r.next() * 1.2, tune: r.range(.94, 1.06) }; }
  sing(b, d) { const s = this.r.pick(b.songs), j = this.r.range(.985, 1.015) * b.tune; let end = 0; for (const c of s) { this.n.add(Object.assign({}, c, { at: c.at + d, f: c.f.map(x => x * j), amp: c.amp * .3 * b.far * this.r.range(.85, 1.1), pan: b.pan })); end = Math.max(end, c.at + c.dur); } return end; }
  trigger() { if (this.b.length) this.sing(this.r.pick(this.b), 0); }
  process(L, R, n, p) {
    while (this.b.length < p.count) this.b.push(this.make(this.b.length)); if (this.b.length > p.count) this.b.length = p.count;
    for (const b of this.b) if ((b.wait -= this.dt) <= 0) b.wait = this.sing(b, 0) + this.r.range(.7, 1.6) + this.r.exp() * lerp(7, .7, p.activity);
    this.n.render(L, R, n);
  }
}

class Owl extends Voice {
  init() { this.n = new Notes(this.sr, this.r); this.wait = .3; this.f = this.r.range(.96, 1.04); }
  trigger() { this.wait = 0; }
  process(L, R, n, p) {
    if ((this.wait -= this.dt) <= 0) {
      const r = this.r, tawny = p.species === 1, b = (tawny ? 760 : 318) * this.f * r.range(.985, 1.015);
      const s = tawny ? [[0, .75, 1], [2.3, .13, .4], [2.6, 1.35, .9, 1]] : [[0, .3, .75], [.42, .13, .55], [.62, .3, .85], [1.35, .42, 1], [2.05, .42, .95]];
      for (const [at, dur, amp, q] of s) this.cue('hoot', { dur }, at), this.n.add({ at: at + r.range(0, .03), dur, f: q ? [b * .95, b * 1.03, b * 1.02, b * .86] : [b * .94, b * 1.02, b, b * .92], amp: amp * .55, h2: .1, h3: .05, breath: .12, skew: .25, vib: q ? .018 : .004, vibHz: q ? 13 : 6, am: q ? .35 : 0, amHz: 13 });
      this.wait = 4 + p.every * r.range(.6, 1.4);
    }
    this.n.render(L, R, n);
  }
}

class Crickets extends Voice {
  init() { this.c = []; }
  process(L, R, n, p) {
    const r = this.r;
    while (this.c.length < p.count) this.c.push({ f: r.range(4100, 4950), pan: r.bi() * .95, a: Math.pow(r.next(), 1.5) * .8 + .15, ph: r.next(), osc: 0, rate: r.range(.93, 1.07), rest: 0, np: r.pick([3, 3, 4]) });
    this.c.length = Math.min(this.c.length, p.count);
    // Dolbear's law: chirp rate rises in step with air temperature.
    const cps = Math.max(.35, (7 * p.temp - 30) / 60), pulse = .021 + .16 / (6 + cps * 4);
    for (const c of this.c) {
      const inc = cps * c.rate / this.sr, l = Math.sqrt(.5 - c.pan * .5) * c.a * .2, q = Math.sqrt(.5 + c.pan * .5) * c.a * .2, w = TAU * c.f * (1 + (p.temp - 22) * .008) / this.sr;
      for (let i = 0; i < n; i++) {
        c.ph += inc; if (c.ph >= 1) { c.ph -= 1; c.rest = r.next() < .04; }
        const t = c.ph / (cps * c.rate), k = t / pulse | 0; if (k >= c.np || c.rest) continue;
        const u = (t - k * pulse) / (pulse * .68); if (u >= 1) continue;
        c.osc += w * (1.012 - .024 * u); const e = Math.sin(Math.PI * Math.sqrt(u)) * (.6 + .2 * k), s = (Math.sin(c.osc) + .12 * Math.sin(2 * c.osc)) * e; L[i] += s * l; R[i] += s * q;
      }
    }
  }
}

class Frogs extends Voice {
  init() { this.n = new Notes(this.sr, this.r); this.f = []; }
  trigger() { if (this.f.length) this.call(this.r.pick(this.f)); }
  call(f) {
    const r = this.r;
    if (f.k === 0) { this.n.add({ dur: r.range(.11, .16), f: [f.p * .95, f.p, f.p * 1.06], amp: f.a * .3, pan: f.pan, h2: .05, skew: .4 }); return r.range(.75, 1.25); } // spring peeper
    if (f.k === 1) { // two-part ribbit: a train of throat pulses, each ringing the vocal sac
      let t = 0; for (const [N, r0, r1, pit] of [[9, 62, 78, 1], [12, 80, 105, 1.18]]) { for (let i = 0; i < N; i++) { const u = i / N, a = Math.sin(Math.PI * (u * .85 + .12)) * f.a * .32; this.g.ring(t, f.p * pit * (1 + u * .1), .0055, a, f.pan, 0, .0008); this.g.ring(t, f.p * pit * 2.05 * (1 + u * .1), .0035, a * .6, f.pan, 0, .0005); t += 1 / lerp(r0, r1, u); } t += .05; } return r.range(1, 1.8);
    }
    let t = 0; for (let i = 0; i < 22; i++) { const a = Math.sin(Math.PI * (i + .5) / 22) * f.a * .5; this.g.ring(t, f.p, .012, a, f.pan, 0, .001); this.g.ring(t, f.p * 2.6, .006, a * .4, f.pan); t += 1 / r.range(33, 37); } return r.range(2.2, 4.5); // bullfrog-like croak
  }
  process(L, R, n, p) {
    const r = this.r;
    while (this.f.length < p.count) { const i = this.f.length, k = [1, 0, 2, 0, 1][i % 5]; this.f.push({ k, p: k === 0 ? r.range(2700, 3100) : k === 1 ? r.range(950, 1300) : r.range(210, 300), a: r.range(.35, 1), pan: r.bi() * .9, wait: r.next() * 2, bout: r.next() * 8 }); }
    this.f.length = Math.min(this.f.length, p.count);
    for (const f of this.f) { f.bout -= this.dt; if (f.bout < -4) f.bout = r.range(1, 9) * (.4 + p.activity); if ((f.wait -= this.dt) <= 0) f.wait = f.bout > 0 ? this.call(f) : .3; }
    this.n.render(L, R, n); this.g.render(L, R, n);
  }
}

class Footsteps extends Voice {
  init() { this.g.max = 900; this.wait = .15; this.side = 1; }
  trigger() { this.wait = 0; }
  // Two contacts per step, heel then ball of the foot, each driving many small collisions.
  step(p) {
    const r = this.r, q = (this.side = -this.side) * .1, boots = p.shoes === 1, run = clamp((p.pace - 125) / 45, 0, 1), w = p.weight * (boots ? 1.15 : .85) * (1 + run * .3), v = r.range(.8, 1.1) * [.8, .5, 1.6, .75, 1.1][p.surface], roll = clamp(.15 * 104 / p.pace, .05, .19) * lerp(1, .6, run) * r.range(.88, 1.12), S = p.surface, T = 60 / p.pace;
    const thud = (d, f, a, t) => { this.g.ring(d, f * r.range(.93, 1.07), t, a * w * v, q, -2, .002); this.g.burst(d, f * 2.4, .7, t * .7, a * w * v * .8, q, .001); };
    const grit = (d, len, N, lo, hi, t0, t1, a, Q = 1.5) => { for (let i = 0; i < N; i++) { const u = r.next(); this.g.burst(d + Math.pow(u, 1.4) * len, r.log(lo, hi), Q, r.log(t0, t1), a * v * Math.pow(r.next(), 2.2) * (1 - u * .6), q + r.bi() * .15); } };
    if (S === 0) { thud(0, 105, .4, .022); thud(roll, 130, .2, .02); grit(0, .1, 26, 260, 1100, .003, .010, .8); grit(roll, .15, 34, 280, 1200, .003, .010, .7); grit(0, .09, 60, 1300, 7000, .001, .006, .8); grit(roll, .15, 95, 1100, 6500, .001, .007, .7); grit(roll + .1, .16, 22, 2000, 8000, .001, .004, .3); }
    else if (S === 1) { for (const [d, a] of [[0, 1], [roll, .55]]) { thud(d, 88, .55 * a, .035); for (const [f, t, b] of [[178, .05, .34], [312, .035, .24], [505, .022, .16], [870, .012, .1]]) this.g.ring(d, f * r.range(.97, 1.03), t, b * a * v, q, 0, .0008); this.g.burst(d, 2100, .8, .004, .4 * a * v, q); } if (r.next() < .16) { const f = r.range(420, 640); for (let i = 0; i < 16; i++) this.g.ring(roll + i * r.range(.009, .012), f * (1 + i * .012), .006, .05, q); } }
    else if (S === 2) { thud(0, 75, .25, .03); for (const [d, len, a] of [[0, .13, 1], [roll, .2, .85]]) { const rate = r.range(130, 190); for (let t = 0; t < len; t += r.range(.7, 1.3) / rate) this.g.burst(d + t, r.log(700, 2600), 2.2, .006, .42 * a * v * Math.sin(Math.PI * clamp(t / len * .9 + .1, 0, 1)) * r.range(.4, 1), q); grit(d, len, 45, 2500, 8000, .0008, .003, .25 * a); } }
    else if (S === 3) { thud(0, 95, .3, .025); grit(0, .2, 26, 350, 1300, .003, .01, .5); grit(0, .13, 55, 2200, 9500, .001, .007, .75, 1.1); grit(roll, .22, 90, 1800, 9000, .001, .009, .7, 1.1); this.g.burst(roll, 4200, .5, .06, .13 * v, q, .03); }
    else { thud(0, 120, .42, .014); this.g.burst(0, 1900, .8, .005, .75 * v, q); this.g.burst(0, 4600, .8, .002, .4 * v, q); this.g.burst(roll, 1300, .7, .007, .34 * v, q); this.g.burst(roll + .02, 3600, .5, .028, .1 * v, q, .015); }
    this.foley(p, r, q, v, roll, T, run, boots);
  }
  // The layers around the foot itself: heel click, scattered debris, scuffs, clothing and gear.
  foley(p, r, q, v, roll, T, run, boots) {
    const g = this.g, S = p.surface, hard = S === 1 || S === 4;
    if (boots && hard) { g.ring(0, r.range(900, 1050), .006, .22 * v, q); g.burst(0, 3000, 1, .002, .3 * v, q); }
    if (!hard) for (let i = r.next() * 7 | 0; i > 0; i--) g.burst(roll + r.range(.12, .34), r.log(1800, 7500), 1.6, r.range(.001, .004), .14 * v * r.next(), q + r.bi() * .25);
    if (r.next() < .1) swish(g, r, roll * .6, .1, 900, 3800, .07 * v);
    if (p.cloth > .01) swish(g, r, T * r.range(.3, .42), Math.min(.3, T * .5), 300, 2400, p.cloth * (.055 + run * .06) * r.range(.7, 1.2));
    if (r.next() < p.gear * .85) for (let i = 0, t = roll + r.range(0, .06), k = 2 + r.next() * 4 | 0; i < k; i++) { const h = r.range(2600, 5200); g.ring(t, h, .02, p.gear * .06 * r.next(), q * -1); g.ring(t, h * 1.47, .014, p.gear * .05 * r.next(), q * -1); g.burst(t, 1700, 1, .006, p.gear * .1 * r.next(), q); t += r.range(.015, .07); }
  }
  process(L, R, n, p) {
    this.mood ||= new Drift(this.r, this.sr, 4);
    if ((this.wait -= this.dt) <= 0) { this.step(p); this.wait = 60 / p.pace * (1 + (this.side > 0 ? .012 : -.012)) * lerp(.965, 1.035, this.mood.step(40)) * this.r.range(.975, 1.025); }
    this.g.render(L, R, n);
  }
}

class Chimes extends Voice {
  init() { this.gust = new Drift(this.r, this.sr, 2.6); this.last = -1; }
  trigger() { this.hit(0, .9); }
  hit(d, v) {
    const r = this.r; let i; do i = r.next() * 6 | 0; while (i === this.last); this.last = i; this.cue('ring', { i, v }, d);
    const f = 587.33 * Math.pow(2, [0, 2, 4, 7, 9, 12][i] / 12) * this.tune, q = -.5 + i * .2;
    // Overtones of a free metal tube, not a string: 1, 2.76, 5.40, 8.93.
    [[1, 1, 3.4], [2.756, .5, 1.5], [5.404, .24, .6], [8.933, .1, .2]].forEach(([m, a, t]) => { this.g.ring(d, f * m, t * this.len, a * v * .2, q); this.g.ring(d, f * m * 1.0013, t * this.len * .8, a * v * .09, q); });
    this.g.burst(d, 5500, .8, .002, v * .09, q);
  }
  process(L, R, n, p) { this.tune = Math.pow(2, p.pitch / 12); this.len = p.ring; const own = this.gust.step(), g = lerp(own, clamp((this.wind ?? own) * 1.05, 0, 1.15), this.wind == null ? 0 : .7); this.poisson(p.breeze * 7 * g * g * g + .06, d => { this.hit(d, this.r.range(.25, .6) + g * .4); if (this.r.next() < .35) this.hit(d + this.r.range(.05, .16), .3); }); this.g.render(L, R, n); }
}

/* ---------- learned models ----------
   models.js holds, for each reference sound, how loud 40 noise bands are every 2.9 ms and the
   paths of its pure tones. Nothing in it is audio. A Maker builds new sound from that: fresh random
   noise shaped by the bands, plus sine waves following the paths. Because the shape and the sound
   are separate, speed, pitch, brightness and width can each change on their own. */
const NB = 40, HOP = 128 / 44100, SUB = 64, CN = 131072;
const erb = f => 21.4 * Math.log10(1 + .00437 * f), unerb = e => (Math.pow(10, e / 21.4) - 1) / .00437;
const E0 = erb(45), ES = (erb(16500) - E0) / (NB - 1), CF = Array.from({ length: NB }, (_, b) => unerb(E0 + b * ES));
const LVL = Float32Array.from({ length: 256 }, (_, i) => i ? Math.pow(10, (i - 91) / 20) : 0);
let MODELS = null; const CARRIERS = {};
async function loadModels(b64) {
  if (MODELS) return MODELS; let u;
  if (typeof process !== 'undefined' && process.versions && process.versions.node) u = new Uint8Array(require('zlib').gunzipSync(Buffer.from(b64, 'base64')));
  else { const t = atob(b64), a = new Uint8Array(t.length); for (let i = 0; i < t.length; i++) a[i] = t.charCodeAt(i); u = new Uint8Array(await new Response(new Blob([a]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer()); }
  const hl = new DataView(u.buffer, u.byteOffset).getUint32(0, true), head = JSON.parse(new TextDecoder().decode(u.subarray(4, 4 + hl))), D = u.subarray(4 + hl), M = {};
  for (const k in head) M[k] = head[k].map(([n, o, g, split, T, F, hop, modes, cut, es]) => {
    const env = o < 0 ? null : new Uint8Array(n * NB); if (o < 0) o = -o - 1; else if (es) { const c = Math.ceil(n / es), q = new Uint8Array(c + 1); for (let b = 0; b < NB; b++) { let v = 0; for (let i = 0; i < c; i++) q[i] = v = (v + D[o++]) & 255; q[c] = q[c - 1]; for (let i = 0; i < n; i++) { const j = i / es | 0, w = i / es - j; env[i * NB + b] = q[j] && q[j + 1] ? q[j] + (q[j + 1] - q[j]) * w + .5 : w < .5 ? q[j] : q[j + 1]; } } } else for (let b = 0; b < NB; b++) { let v = 0; for (let i = 0; i < n; i++) env[i * NB + b] = v = (v + D[o++]) & 255; }
    const tones = T.map(([s, m, ph]) => { const f = new Float32Array(m), a = new Float32Array(m); let v = 0, w = 0; for (let i = 0; i < m; i++) { v = (v + (D[o + i] << 8 | D[o + m + i])) & 65535; w = (w + D[o + 2 * m + i]) & 255; f[i] = 20 * Math.pow(2, v / 6000); a[i] = LVL[w] * g; } o += 3 * m; return { s, e: s + m - 1, f, a, ph }; });
    const fine = F.map(k => { const q = new Float32Array(k); for (let i = 0; i < k; i++) q[i] = Math.pow(10, (D[o++] - 20) * 1.8 / 20); return q; });
    return { n, g, cut, split, env, tones, fine, modes, hop: hop / 44100, S: hop < 64 ? 32 : 64, dur: n * hop / 44100 };
  });
  return MODELS = M;
}
function fft(re, im) {
  const n = re.length; for (let i = 1, j = 0; i < n; i++) { let b = n >> 1; for (; j & b; b >>= 1) j ^= b; j ^= b; if (i < j) { let t = re[i]; re[i] = re[j]; re[j] = t; t = im[i]; im[i] = im[j]; im[j] = t; } }
  for (let len = 2; len <= n; len <<= 1) { const h = len >> 1, a = TAU / len, C = new Float64Array(h), S = new Float64Array(h); for (let k = 0; k < h; k++) { C[k] = Math.cos(a * k); S[k] = Math.sin(a * k); } for (let i = 0; i < n; i += len) for (let k = 0; k < h; k++) { const p = i + k, q = p + h, x = re[q] * C[k] - im[q] * S[k], y = re[q] * S[k] + im[q] * C[k]; re[q] = re[p] - x; im[q] = im[p] - y; re[p] += x; im[p] += y; } }
}
// One long strip of noise per band, evened out so the learned shape is all that sets its level.
function carriers(sr) {
  if (CARRIERS[sr]) return CARRIERS[sr]; const r = new Rng(12345), X = new Float64Array(CN), Y = new Float64Array(CN), out = [], box = Math.round(HOP * sr);
  for (let i = 0; i < CN; i++) { const a = Math.sqrt(-2 * Math.log(1 - r.next())), t = TAU * r.next(); X[i] = a * Math.cos(t); Y[i] = a * Math.sin(t); }
  const smooth = p => { const q = new Float64Array(CN); let v = 0; for (let i = 0; i < box; i++) v += p[i]; for (let i = 0; i < CN; i++) { q[(i + (box >> 1)) % CN] = v / box; v += p[(i + box) % CN] - p[i]; } return q; };
  for (let b = 0; b < NB; b++) {
    const re = new Float64Array(CN), im = new Float64Array(CN), lo = unerb(E0 + (b - 1) * ES), hi = unerb(E0 + (b + 1) * ES);
    for (let i = Math.max(1, lo * CN / sr | 0); i <= Math.min(CN / 2 - 1, hi * CN / sr + 1); i++) { const u = (erb(i * sr / CN) - E0) / ES - b; if (Math.abs(u) < 1) { const w = Math.cos(u * Math.PI / 2); re[i] = X[i] * w; im[i] = Y[i] * w; } }
    fft(re, im); const p = new Float64Array(CN); let m = 0; for (let i = 0; i < CN; i++) m += p[i] = re[i] * re[i] + im[i] * im[i]; m /= CN; const q = smooth(smooth(p)), c = new Float32Array(CN + SUB);
    for (let i = 0; i < CN; i++) c[i] = m ? re[i] * Math.SQRT2 / Math.sqrt(q[i] + m * .002) : 0; for (let i = 0; i < SUB; i++) c[CN + i] = c[i]; out.push(c);
  }
  return CARRIERS[sr] = out;
}
// Water, fire and grit are made of ticks far shorter than one 2.9 ms step. Bands above 1.2 kHz are mixed in
// two groups, then each group's fast level is steered to follow the learned ticks.
const GROUP = [CF.findIndex(f => f > 1200), CF.findIndex(f => f > 4000), NB], SEG = [32, 16], TL = new Float32Array(SUB), TR = new Float32Array(SUB);
function tick(T, out, v0, v1, F, u, du, seg, st, k, S) {
  const per = 128 / seg, n = S / seg; let g0 = st[k];
  for (let s = 0; s < n; s++) {
    let e = 0; const a = s * seg; for (let i = a; i < a + seg; i++) e += T[i] * T[i]; e = Math.sqrt(e / seg);
    const v = v0 + (v1 - v0) * (s + .5) / n, x = Math.floor((u + du * (s + .5) / n) * per) % F.length, g1 = F[x] * v / Math.max(e, v * .3 + 1e-9), d = (g1 - g0) / seg;
    for (let i = 0; i < seg; i++) out[a + i] += T[a + i] * (g0 + d * i); g0 = g1;
  }
  st[k] = g0;
}
class Maker {
  constructor(sr, r) { this.sr = sr; this.r = r; this.C = carriers(sr); this.v = []; this.rg = []; this.last = {}; }
  // o: {delay, rate, pitch, gain, pan, fin, fout, lp, hp, wide, bus}. rate = speed, pitch = frequency; independent.
  play(m, t0, dur, o = {}) {
    const rate = o.rate || 1, pitch = o.pitch || 1, len = Math.min(dur, m.dur - t0) / rate; if (!(len > .004)) return; const S = m.S, HOP = m.hop, q = Math.round(len * this.sr / S), eq = new Float32Array(NB), src = new Float32Array(NB), g = (o.gain ?? 1) * m.g;
    for (let b = 0; b < NB; b++) { const f = CF[b]; src[b] = (erb(f / pitch) - E0) / ES; eq[b] = g * (o.lp ? 1 / Math.sqrt(1 + Math.pow(f / o.lp, 4)) : 1) * (o.hp ? 1 / Math.sqrt(1 + Math.pow(o.hp / f, 4)) : 1); }
    const off = new Int32Array(NB * 2); for (let i = 0; i < NB * 2; i++) off[i] = this.r.next() * CN; const pan = o.pan || 0;
    const c = { m, u: t0 / HOP, S, du: rate * S / (HOP * this.sr), d: Math.round((o.delay || 0) * this.sr / S), n: 0, q, fi: Math.max(1, (o.fin || .002) * this.sr / S), fo: Math.max(1, Math.min(q * .7, (o.fout || .02) * this.sr / S)), eq, src, off, pitch, l: Math.sqrt(1 - pan), r: Math.sqrt(1 + pan), wide: !!o.wide, bus: o.bus, far: o.far || 0, prev: new Float32Array(NB), ph: {}, tg: o.gain ?? 1, lp: o.lp, hp: o.hp, tp: 0, eg: 0, len, uf: t0 * 44100 / 128, df: clamp(rate, .88, 1.15) * S * 44100 / (128 * this.sr), st: new Float32Array(4).fill(1) };
    // the thud of an impact: a few tones struck together that die away
    for (const [at, f, d, a, ph] of m.modes) { const t = (at - t0) / rate; if (t < -.001 || t > len) continue; const w = f * pitch, cut = (o.lp ? 1 / Math.sqrt(1 + Math.pow(w / o.lp, 4)) : 1) * (o.hp ? 1 / Math.sqrt(1 + Math.pow(o.hp / w, 4)) : 1), k = Math.exp(-d * (o.damp || 1) / this.sr), W = TAU * w / this.sr, A = a * (o.gain ?? 1) * cut * (o.body ?? 1); if (A < 1e-5 || w > this.sr * .45) continue; this.rg.push({ a: 0, d: Math.round(((o.delay || 0) + Math.max(0, t)) * this.sr), c: 2 * k * Math.cos(W), k2: k * k, y1: A * Math.cos(ph - W) / k, y2: A * Math.cos(ph - 2 * W) / (k * k), n: Math.min(this.sr * 1.2, 7 / (d * (o.damp || 1)) * this.sr) | 0, l: Math.sqrt(1 - pan), r: Math.sqrt(1 + pan) }); }
    this.v.push(c); return c;
  }
  event(id, o = {}, pick) { const L = MODELS[id]; let i, k = 0; do i = pick ? pick() : this.r.next() * L.length | 0; while (i === this.last[id] && L.length > 1 && k++ < 9); this.last[id] = i; return this.play(L[i], 0, o.dur || 99, o); }
  render(L, R, n) {
    for (let j = this.rg.length - 1; j >= 0; j--) {
      const q = this.rg[j]; let i = 0; if (q.d >= n) { q.d -= n; continue; } i = q.d; q.d = 0; let { y1, y2, c, k2, l, r } = q;
      for (; i < n; i++) { const y = c * y1 - k2 * y2; y2 = y1; y1 = y; const v = q.a < 22 ? y * q.a++ / 22 : y; L[i] += v * l; R[i] += v * r; } q.y1 = y1; q.y2 = y2; if ((q.n -= n) < 0) { this.rg[j] = this.rg[this.rg.length - 1]; this.rg.pop(); }
    }
    for (let j = this.v.length - 1; j >= 0; j--) {
      const c = this.v[j]; let done = false;
      if (c.far && this.fx) { if (c.d * c.S >= n) { c.d -= n / c.S; continue; } const X = this.xl ||= new Float32Array(BLOCK), Y = this.xr ||= new Float32Array(BLOCK); X.fill(0); Y.fill(0); for (let z = 0; z < n && !done; z += c.S) { if (c.d > 0) { c.d--; continue; } done = this.sub(c, X, Y, z); } for (let i = 0; i < n; i++) { L[i] += X[i]; R[i] += Y[i]; this.fx[i] += (X[i] + Y[i]) * .5 * c.far; } }
      else for (let z = 0; z < n && !done; z += c.S) { if (c.d > 0) { c.d--; continue; } done = this.sub(c, L, R, z); }
      if (done) { this.v[j] = this.v[this.v.length - 1]; this.v.pop(); }
    }
  }
  sub(c, L, R, z) {
    const S = c.S, m = c.m, u1 = c.u + c.du, i1 = Math.min(m.n - 1, u1 | 0), i2 = Math.min(m.n - 1, i1 + 1), x = Math.min(1, u1 - i1), left = c.q - c.n; let e = 1;
    if (c.n < c.fi) e = Math.sin((c.n + 1) / (c.fi + 1) * Math.PI / 2); if (left <= c.fo) e *= Math.sin((left - 1) / c.fo * Math.PI / 2); if (c.bus) e *= c.bus.now;
    const E = m.env, a = i1 * NB, b2 = i2 * NB; if (E) {
    let grp = -1, v0 = 0, v1 = 0; const flush = () => { if (grp < 0 || v0 + v1 < 1e-12) return; const F = m.fine[grp]; v0 = Math.sqrt(v0); v1 = Math.sqrt(v1);
      if (c.wide) { tick(TL, OL, v0, v1, F, c.uf, c.df, SEG[grp], c.st, grp, S); tick(TR, OR, v0, v1, F, c.uf, c.df, SEG[grp], c.st, grp + 2, S); } else tick(TL, OL, v0, v1, F, c.uf, c.df, SEG[grp], c.st, grp, S); };
    const OL = this.ol ||= new Float32Array(SUB), OR = this.or ||= new Float32Array(SUB); OL.fill(0); OR.fill(0);
    for (let b = 0; b < NB; b++) {
      if (b === GROUP[0] || b === GROUP[1]) { flush(); grp++; v0 = v1 = 0; TL.fill(0); TR.fill(0); }
      const sb = c.src[b], k = Math.floor(sb); let g = 0;
      if (k >= 0 && k < NB) { const w = sb - k, k1 = Math.min(NB - 1, k + 1); g = w < .01 ? lerp(LVL[E[a + k]], LVL[E[b2 + k]], x) : lerp(lerp(LVL[E[a + k]], LVL[E[a + k1]], w), lerp(LVL[E[b2 + k]], LVL[E[b2 + k1]], w), x); }
      g *= e * c.eq[b]; const g0 = c.prev[b]; c.prev[b] = g; const o = c.off[b]; c.off[b] = (o + S) % CN; if (g < 2e-6 && g0 < 2e-6) continue;
      const N = this.C[b], d = (g - g0) / S, l = c.l, r = c.r;
      if (grp >= 0) { v0 += g0 * g0; v1 += g * g; for (let i = 0; i < S; i++) TL[i] += N[o + i] * (g0 + d * i); if (c.wide) { const o2 = c.off[NB + b]; for (let i = 0; i < S; i++) TR[i] += N[o2 + i] * (g0 + d * i); } continue; }
      if (c.wide) { const o2 = c.off[NB + b]; for (let i = 0; i < S; i++) { const h = g0 + d * i; L[z + i] += N[o + i] * h * l; R[z + i] += N[o2 + i] * h * r; } }
      else for (let i = 0; i < S; i++) { const s = N[o + i] * (g0 + d * i); L[z + i] += s * l; R[z + i] += s * r; }
    }
    flush(); { const Q = c.wide ? OR : OL; for (let i = 0; i < S; i++) { L[z + i] += OL[i] * c.l; R[z + i] += Q[i] * c.r; } } c.uf += c.df;
    if (c.wide) for (let b = 0; b < NB; b++) c.off[NB + b] = (c.off[NB + b] + S) % CN;
    }
    const T = m.tones; if (T.length) {
      while (c.tp < T.length && T[c.tp].e < c.u - 2000) c.tp++; const eg = e * c.tg, W = TAU / this.sr * c.pitch;
      for (let k = c.tp; k < T.length && T[k].s < u1; k++) {
        const t = T[k]; if (t.e <= c.u) continue; const y0 = clamp(c.u - t.s, 0, t.e - t.s - .001), y1 = clamp(u1 - t.s, 0, t.e - t.s - .001), p = y0 | 0, q = y1 | 0;
        const f0 = lerp(t.f[p], t.f[p + 1], y0 - p) * W, f1 = lerp(t.f[q], t.f[q + 1], y1 - q) * W, cut = (c.lp ? 1 / Math.sqrt(1 + Math.pow(t.f[p] * c.pitch / c.lp, 4)) : 1) * (c.hp ? 1 / Math.sqrt(1 + Math.pow(c.hp / (t.f[p] * c.pitch), 4)) : 1), a0 = lerp(t.a[p], t.a[p + 1], y0 - p) * c.eg * cut, a1 = lerp(t.a[q], t.a[q + 1], y1 - q) * eg * cut;
        let h = c.ph[k] ?? (t.ph >= 0 ? t.ph + (y0 > .5 ? TAU * t.f[0] * y0 * m.hop : 0) : this.r.next() * TAU); if (f1 < Math.PI * .95) for (let i = 0; i < S; i++) { const v = i / S, s = Math.sin(h) * (a0 + (a1 - a0) * v); h += f0 + (f1 - f0) * v; L[z + i] += s * c.l; R[z + i] += s * c.r; } c.ph[k] = h % TAU;
      }
      c.eg = eg;
    }
    c.u = u1; return ++c.n >= c.q;
  }
}
// Endless texture: overlapping stretches from random places, each at its own speed and pitch.
class Flow {
  constructor(mk, id, o = {}) { this.k = mk; this.id = id; this.o = Object.assign({ lo: 2.2, hi: 4.5, x: .45, sway: .03 }, o); this.wait = 0; this.bus = { now: 0 }; this.first = true; this.last = null; }
  step(dt, gain, q = {}, side = 0) {
    this.bus.now += (gain - this.bus.now) * (this.first ? 1 : .04); if (gain < 1e-3 && this.bus.now < 1e-3) return; if ((this.wait -= dt) > 0) return;
    const r = this.k.r, L = MODELS[this.id], O = this.o; let m, t, D, rate = (q.rate || 1) * r.range(1 - O.sway * 2, 1 + O.sway * 2), k = 0;
    do { m = r.pick(L); D = Math.min(r.range(O.lo, O.hi), m.dur * .8 / rate); t = r.next() * (m.dur - D * rate); } while (this.last && this.last.m === m && Math.abs(this.last.t - t) < D * .5 && k++ < 10);
    this.last = { m, t }; const x = Math.min(O.x, D * .4); this.k.play(m, t, D * rate, { rate, pitch: (q.pitch || 1) * r.range(1 - O.sway, 1 + O.sway), fin: this.first ? .3 : x, fout: x, lp: q.lp, hp: q.hp, bus: this.bus, pan: clamp(side + (q.pan || 0) * .5, -.96, .96) }); this.wait = D - x; this.first = false;
  }
}
class Learned extends Voice {
  constructor(sr, r) { super(sr, r); this.k = new Maker(sr, r); this.fl = {}; this.wait = .1; this.begin(); }
  begin() {} trigger() { this.wait = 0; }
  flow(id, gain, q, o) { const F = this.fl[id] ||= [-1, 1].map(() => new Flow(this.k, id.split(':')[0], o)); F[0].step(this.dt, gain * .8, q, -.93); F[1].step(this.dt, gain * .8, q, .93); }
}
class LWaves extends Learned {
  process(L, R, n, p) {
    const s = p.size, r = this.r; this.flow('sea', .16 + .26 * s, { rate: .8, pitch: 1.15 - s * .25 }, { lo: 3, hi: 5, x: 1.8 }); this.flow('stream', p.foam * .12, { hp: 2500 });
    if ((this.wait -= this.dt) <= 0) { const rate = lerp(1, .55, s) * r.range(.85, 1.15), pan = r.bi() * .4, W = WAVE_LEAD; this.cue('wave', { size: s, pan, lead: W + 1.1 / rate, hit: W }); this.k.event('wave', { delay: W, rate, pitch: lerp(1.2, .82, s) * r.range(.93, 1.07), gain: (.25 + s * .85) * r.range(.75, 1.1), wide: true, pan, fin: .3, fout: .8 }); const crisp = () => r.next() * 2 | 0; this.k.event('wave', { delay: W + r.range(.3, 1.3), rate: rate * .9, pitch: r.range(.85, 1.1), gain: (.25 + s * .6) * r.range(.6, 1), wide: true, pan: -pan, fin: .3, fout: .8 }, crisp); this.k.event('wave', { delay: W + 1.2 / rate, rate: rate * .6, pitch: 1.3, hp: 1500, gain: p.foam * (.25 + s * .4), wide: true, fin: .5, fout: 1.3 }, crisp); this.wait = p.period * r.range(.7, 1.3); }
    // gulls: a few single cries, or the long laughing call that starts high and slow, then quickens and dies away
    if (p.gulls > .01) this.poisson(p.gulls * .16, d => { if (this.r.next() < this.hush) return; const r = this.r, a = .1 + r.next() * .3, up = r.range(.86, 1.04), pan = r.bi() * .7, long = r.next() < .45, N = long ? 6 + r.next() * 6 | 0 : 1 + r.next() * 3 | 0; let t = d;
      for (let i = 0; i < N; i++) { const x = i / Math.max(1, N - 1), slow = long ? (i < 2 ? .6 : .85 + x * .2) : r.range(.62, .9), m = this.k.event('gull', { delay: t, gain: a * (.4 + p.gulls * .6) * (long ? 1 - x * x * .6 : 1) * r.range(.85, 1.05), pitch: up * (long ? 1.05 - x * .1 : r.range(.96, 1.05)), rate: slow, pan, lp: 2600 + a * 18000, far: 2.4 - a * 4, fin: .006, fout: .04 }); if (m) { const l = m.m.dur / slow; this.cue('gull', { dur: l }, t); t += l + (long ? .03 + .05 * (1 - x) : r.range(.25, .9)); } } });
    this.k.render(L, R, n);
  }
}
class LRain extends Learned {
  process(L, R, n, p) {
    const i = p.intensity, S = p.surface, q = { pitch: 1.06 - i * .12, lp: 7000 + 14000 * i }; this.flow('rain', S === 0 ? .35 + .9 * i * (1.15 - i * .5) : .05 + i * .1, q); this.flow('downpour', (S === 0 ? 1.3 : .4) * Math.pow(Math.max(0, i - .45) / .55, 1.3), q);
    if (S === 1) this.flow('roof', .4 + i * .8, q); if (S === 2) this.flow('puddle', .4 + i * .8, q); if (p.drips > .01) this.flow('puddle:2', p.drips * .5, { hp: 900 }); this.k.render(L, R, n);
  }
}
class LThunder extends Learned {
  process(L, R, n, p) {
    if ((this.wait -= this.dt) <= 0) {
      const r = this.r, c = clamp(p.close + r.bi() * .15, 0, 1), near = r.next() < c * 1.5 - .15, rate = r.range(.6, .85), pitch = r.range(.8, 1.05), pan = r.bi() * .3, lag = .12 + (1 - c) * 2.2; this.cue('strike', { near, close: c, pan });
      if (near) this.k.event('thunder', { delay: lag, rate, pitch, gain: .5 + c * .7, lp: 900 * Math.pow(22, c), wide: true, pan, fin: c > .45 ? .002 : .2, fout: 1.5 });
      this.k.event('rumble', { delay: lag + (near ? r.range(.5, 1.4) : 0), rate: rate * .8, pitch: pitch * .9, gain: near ? .55 : .6 + c * .5, lp: 400 + 1800 * c, wide: true, pan: -pan, fin: .5, fout: 2 }); if (r.next() < .7) this.k.event('rumble', { delay: lag + r.range(2.5, 4.5), rate: .55, pitch: r.range(.75, .95), gain: .4, lp: 500, wide: true, fin: 1.2, fout: 2.5 });
      this.wait = p.every * r.range(.6, 1.5) + 3;
    }
    this.k.render(L, R, n);
  }
}
class LWind extends Learned {
  begin() { this.g = new Drift(this.r, this.sr, 3); this.h = new Drift(this.r, this.sr, 4); }
  process(L, R, n, p) {
    const g = lerp(.6, this.g.step(), p.gusts), s = p.strength * (.5 + .8 * g), o = { lo: 3, hi: 6, x: 2, sway: .06 }; this.vis = s; this.flow('wind', .12 + 1.2 * s * s, { rate: .9, pitch: .85 + p.strength * .35, lp: 700 + 9000 * s }, o); this.flow('howl', p.whistle * (.15 + s * this.h.step() * 1.4), { rate: .8, pitch: .8 + p.strength * .4 }, o); this.flow('rain', p.leaves * s * s * .4, { hp: 1800, rate: .7, pitch: .8 }, o); this.k.render(L, R, n);
  }
}
class LStream extends Learned { process(L, R, n, p) { const o = { lo: 3, hi: 6, x: .5 }, d = lerp(1.18, .72, p.depth); this.flow('stream', .95 - p.flow * .1, { pitch: d }, o); this.flow('stream:2', Math.max(0, p.flow - .3) * .9, { pitch: d * .72, rate: 1.1 }, o); this.flow('downpour', p.flow * p.flow * .3, { pitch: d * .8, lp: 5000 }, o); this.k.render(L, R, n); } }
class LFire extends Learned {
  trigger() { this.pop(0, 1); } pop(d, a) { this.cue('pop', { a }, d); this.k.event('pop', { delay: d, gain: a, pitch: this.r.range(.7, 1.3), rate: this.r.range(.85, 1.2), pan: this.r.bi() * .45 }); }
  process(L, R, n, p) { this.flow('hearth', .15 + p.size * .75, { rate: .9, pitch: 1.05 - p.size * .25, lp: 1400 }, { lo: 3, hi: 6 }); this.flow('fire', p.crackle * 1.1, {}, { lo: 1.5, hi: 3.8, x: .5, sway: .06 }); this.flow('fire:2', Math.max(0, p.crackle - .45), { pitch: .85 }, { x: .5, sway: .08 }); this.poisson(p.crackle * .7, d => this.pop(d, Math.pow(this.r.next(), 2) * .55 + .05)); this.k.render(L, R, n); }
}
// v: voices, few: phrases in a row, gap: pause between them, rest: usual seconds between songs
const FLOCK = { apa: { v: ['apa'], rest: 6 }, slur: { v: ['slur'], few: [1, 3], gap: [.3, .8], rest: 5 }, iiwi: { v: ['iiwi'], rest: 9 }, omao: { v: ['omao'], few: [1, 4], gap: [.12, .5], rest: 6 }, robin: { v: ['robin', 'robin2'], few: [5, 10], gap: [.22, .5], rest: 5 }, song: { v: ['song', 'song2'], rest: 8 }, wren: { v: ['wren'], rest: 7 }, thrush: { v: ['thrush'], rest: 4 }, chick: { v: ['chick'], rest: 5 }, white: { v: ['white'], rest: 9 }, gros: { v: ['gros'], rest: 8 } };
class LBirds extends Learned {
  begin() { this.b = []; }
  // One song, put together note by note: every note gets its own small change of pitch, speed and strength,
  // and a note that is repeated in a row may be sung one time more or fewer. No two songs come out the same.
  song(m, b, t, g) {
    const r = this.r, at = t, up = b.pitch * r.range(.992, 1.008), o = (d, q, k) => ({ delay: d, rate: q, pitch: up * r.range(.997, 1.003), gain: g * k, pan: b.pan, lp: b.lp, far: b.far, fin: .003, fout: .006 });
    if (!m.cut) { const q = b.rate * r.range(.97, 1.03); this.k.play(m, 0, 99, o(t, q, 1)); return m.dur / q; }
    const C = m.cut, N = []; for (let i = 0; i < C.length;) { let j = i; while (j < C.length && C[j][2] === C[i][2]) j++; let n = j - i; if (n > 2) n = Math.max(2, n + (r.next() * 3 | 0) - 1); for (let k = 0; k < n; k++) N.push(C[i + Math.min(k, j - i - 1)]); i = j; }
    for (const [a, z] of N) { const q = b.rate * r.range(.975, 1.025); this.k.play(m, a, z - a, o(t, q, r.range(.84, 1.06))); t += (z - a) / q; } return t - at;
  }
  sing(b) {
    const r = this.r, K = FLOCK[b.id], g = b.a * r.range(.8, 1.08), i = this.b.indexOf(b), L = MODELS[b.v]; let t = 0;
    if (K.few) for (let n = r.range(...K.few) | 0; n > 0; n--) { let p; do p = r.next() < .75 ? r.pick(b.set) : r.next() * L.length | 0; while (p === b.p && L.length > 1); b.p = p; const d = this.song(L[p], b, t, g * r.range(.75, 1.05)); this.cue('sing', { i, dur: d }, t); t += d + r.range(...K.gap); }
    else { if (r.next() < .45) b.p = r.next() * L.length | 0; t = this.song(L[b.p % L.length], b, 0, g); this.cue('sing', { i, dur: t }, 0); }
    this.busy = t; return t;
  }
  trigger() { if (this.b.length) { const b = this.r.pick(this.b); b.wait = this.sing(b) + 2; } }
  process(L, R, n, p) {
    const r = this.r; while (this.b.length < p.count) { const i = this.b.length, near = i % 3 === 0 ? r.range(.6, 1) : r.next() * .55, id = (this.kinds || ['robin', 'song', 'thrush', 'wren', 'white', 'chick', 'gros'])[i % 7], v = r.pick(FLOCK[id].v), k = MODELS[v].length; this.b.push({ id, v, p: r.next() * k | 0, set: [0, 1, 2, 3].map(() => r.next() * k | 0), pitch: r.range(.95, 1.06), rate: r.range(.95, 1.06), a: .06 + near * near * .5, lp: 3200 + near * 14000, far: (1 - near) * 2.6, pan: r.bi() * (.4 + near * .5), wait: i * 1.3 + r.next() }); } this.b.length = Math.min(this.b.length, p.count);
    this.busy = (this.busy || 0) - this.dt;
    for (const b of this.b) if ((b.wait -= this.dt) <= 0) { if (r.next() < this.hush) { b.wait = r.range(1.2, 4); continue; } if (this.busy > .3 && r.next() < .6) { b.wait = r.range(.4, 1.6); continue; } b.wait = this.sing(b) + FLOCK[b.id].rest * lerp(2.6, .45, p.activity) * r.range(.6, 1.5); } this.k.render(L, R, n);
  }
}
// Honeycreepers and thrushes, learned from a rainforest dawn in Hawaii.
class LHoney extends LBirds { begin() { super.begin(); this.kinds = ['apa', 'slur', 'omao', 'iiwi', 'apa', 'slur', 'iiwi']; } }
// The coqui: a tree frog that calls its own name. "Co" is a level whistle, "qui" a longer, louder one that sweeps up.
// Its pitch follows its size, and neighbours take turns, so a hillside of them never falls into one beat.
const COQUI = (() => { const H = 32, note = (at, d, f, a) => { const n = Math.round(d * 44100 / H), F = new Float32Array(n), A = new Float32Array(n); for (let i = 0; i < n; i++) { const u = i / (n - 1); F[i] = f(u); A[i] = a(u); } return { s: Math.round(at * 44100 / H), e: Math.round(at * 44100 / H) + n - 1, f: F, a: A, ph: 0 }; };
  const co = u => 1150 + 26 * Math.sin(u * 2.6), qui = u => 1880 + 560 * Math.pow(u, 1.35) + 150 * Math.pow(u, 6), ac = u => .42 * Math.pow(Math.sin(Math.PI * Math.pow(u, .55)), .8), aq = u => Math.pow(Math.min(1, u * 7), 1.4) * Math.pow(Math.cos(Math.PI / 2 * Math.pow(u, 3.2)), 1.1), T = [];
  for (const [k, g] of [[1, 1], [2, .045], [3, .012]]) { T.push(note(0, .108, u => co(u) * k, u => ac(u) * g), note(.172, .152, u => qui(u) * k, u => aq(u) * g)); } T.sort((a, b) => a.s - b.s); const n = Math.round(.34 * 44100 / H); return { n, g: 1, env: null, tones: T, modes: [], hop: H / 44100, S: 32, dur: n * H / 44100 }; })();
class LCoqui extends Learned {
  begin() { this.b = []; } trigger() { if (this.b.length) this.call(this.b[0], 0); }
  call(b, i) { const r = this.r, q = b.rate * r.range(.985, 1.015); this.cue('coqui', { i, dur: .32 / q }); if (r.next() < b.shy) this.k.play(COQUI, 0, .13, { rate: q, pitch: b.pitch, gain: b.a * .8, pan: b.pan, lp: b.lp, far: b.far }); else this.k.play(COQUI, 0, 9, { rate: q, pitch: b.pitch * r.range(.997, 1.003), gain: b.a * r.range(.88, 1.05), pan: b.pan, lp: b.lp, far: b.far }); }
  process(L, R, n, p) {
    const r = this.r; while (this.b.length < p.count) { const i = this.b.length, near = i % 4 === 0 ? r.range(.6, 1) : r.next() * .5; this.b.push({ a: .035 + near * near * .3, pitch: r.range(.9, 1.1), rate: r.range(.93, 1.08), beat: r.range(1.7, 3), shy: r.next() * .12, lp: 2600 + near * 12000, far: .5 + (1 - near) * 2.6, pan: r.bi() * (.3 + near * .6), wait: r.next() * 3, left: 6 + r.next() * 20 | 0 }); } this.b.length = Math.min(this.b.length, p.count); this.since = (this.since || 0) + this.dt;
    this.b.forEach((b, i) => { if ((b.wait -= this.dt) > 0) return; if (r.next() < this.hush) { b.wait = r.range(1.5, 5); return; } if (this.since < .3 && i < 4 && r.next() < .7) { b.wait = r.range(.12, .45); return; } this.call(b, i); if (i < 4) this.since = 0; b.wait = b.beat * lerp(1.9, .8, p.activity) * r.range(.93, 1.07); if (--b.left < 0) { b.left = 5 + r.next() * 24 | 0; b.wait += r.range(3, 14) * (1.2 - p.activity); } }); this.k.render(L, R, n);
  }
}
// Choirs of cicadas that swell, hang and fade, each in its own tree. At night, the steady wall of insects under them.
class LCicadas extends Learned {
  begin() { this.c = [0, 1, 2, 3].map(i => ({ w: new Drift(this.r, this.sr, 5 + i * 2.3), pitch: [1, 1.13, .9, 1.24][i], pan: [-.6, .65, -.15, .3][i], f: null })); }
  process(L, R, n, p) {
    const night = p.time === 1, q = this.hush > .5 ? .35 : 1; this.dim = (this.dim ?? q) + (q - (this.dim ?? q)) * this.dt * .5; let v = 0;
    this.c.forEach((c, i) => { const s = clamp((c.w.step() - .22 - i * .06 * (1 - p.count)) * 1.5, 0, 1.2), g = night ? 0 : s * s * (.3 + p.count) * [1, .75, .6, .5][i] * this.dim; v = Math.max(v, g); (c.f ||= new Flow(this.k, 'cicada', { lo: 2.5, hi: 5, x: .9, sway: .012 })).step(this.dt, g, { pitch: c.pitch, rate: lerp(.8, 1.25, p.heat) * (1 + i * .06), hp: 2600, lp: 9000 + 6000 * s }, c.pan); });
    this.flow('jungle', (night ? .35 + p.count * .75 : p.count * .16) * this.dim, { hp: 900, rate: lerp(.88, 1.1, p.heat), pitch: lerp(.96, 1.04, p.heat) }, { lo: 3, hi: 6, x: 1.2, sway: .008 }); if (night) this.poisson(2.4 * p.count * this.dim, d => this.k.event('cricket', { delay: d, gain: this.r.range(.03, .12), pitch: this.r.pick([.92, 1.06, 1.13]) * this.r.range(.99, 1.01), rate: this.r.range(.7, 1), pan: this.r.bi() * .9, far: 1.4, lp: 7000 })); this.vis = v; this.k.render(L, R, n);
  }
}
// White water: the roar of the plunge, the torn sheet above it, and a deep thunder you feel when it is tall.
class LFalls extends Learned {
  begin() { this.d = new Drift(this.r, this.sr, 2.5); }
  process(L, R, n, p) { const o = { lo: 3, hi: 6, x: 1.2 }, w = .86 + .28 * this.d.step(), f = .35 + p.flow * .8, h = p.height; this.vis = f * w; this.flow('falls', f * w, { pitch: lerp(1.12, .86, h) }, o); this.flow('falls:2', f * h * .85, { pitch: .42, rate: .8, lp: 420 }, o); this.flow('downpour', f * (.18 + .3 * h) * w, { pitch: .92, hp: 1500, lp: 9500 }, o); this.flow('stream', (1 - p.flow) * .35, { pitch: 1.05 }, o); this.k.render(L, R, n); }
}
// Drops that gather on leaf tips and let go: a dull tap on a broad leaf, a tick on a small one, a plink in standing water.
class LDrips extends Learned {
  begin() { this.t = []; }
  drop(d, s) { const r = this.r, a = (.05 + s.a * .3) * r.range(.6, 1.1), f = s.f * r.range(.94, 1.06), pan = s.pan; if (s.kind === 2) { this.g.burst(d, 3800, 1, .0012, a * .25, pan); this.g.ring(d + .006, f * 2.6, .016, a * .4, pan, 5); this.g.ring(d + .02, f * 3.7, .007, a * .14, pan, 7); } else { this.g.burst(d, f * (s.kind ? 5 : 2.4), .9, s.kind ? .0016 : .0042, a * .9, pan); this.g.ring(d, f * .55, s.kind ? .007 : .016, a * (s.kind ? .2 : .55), pan); if (r.next() < .4) this.g.burst(d + r.range(.015, .05), f * 3.4, 1, .0015, a * .25, pan); } if (s.a > .35) this.cue('drip', { kind: s.kind, pan }, d); }
  process(L, R, n, p) {
    const r = this.r, N = 5 + p.amount * 34 | 0; while (this.t.length < N) { const a = Math.pow(r.next(), 2.2), k = r.next(); this.t.push({ a, f: r.log(420, 1250) * lerp(1.25, .75, p.size), pan: r.bi() * .95, kind: k < p.water ? 2 : r.next() < .62 ? 0 : 1, gap: r.log(.5, 5), wait: r.next() * 4, left: 2 + r.next() * 12 | 0 }); } this.t.length = N;
    for (let i = 0; i < N; i++) { const s = this.t[i]; if ((s.wait -= this.dt) > 0) continue; this.drop(0, s); s.wait = s.gap * r.range(.9, 1.12); if (--s.left < 0) this.t[i] = { ...s, a: Math.pow(r.next(), 2.2), pan: r.bi() * .95, f: r.log(420, 1250) * lerp(1.25, .75, p.size), kind: r.next() < p.water ? 2 : r.next() < .62 ? 0 : 1, gap: r.log(.5, 5), wait: r.range(.2, 3), left: 2 + r.next() * 12 | 0 }; }
    this.flow('puddle:2', p.amount * p.amount * .12, { hp: 1100, pitch: .8 }); this.g.render(L, R, n); this.k.render(L, R, n);
  }
}
// Farm animals. Each one has its own size (which sets its pitch), its own few favourite calls and its own temper.
// v: voices, n: calls in a row, gap: pause between them, rest: seconds between turns, size: spread of pitch
const HERD = {
  rooster: { v: ['roost'], n: [1, 1], gap: [1, 2], rest: 13, size: [.93, 1.08], vary: .02 },
  cows: { v: ['moo'], n: [1, 2.3], gap: [.7, 1.8], rest: 13, size: [.82, 1.04], vary: .03 },
  sheep: { v: ['baa'], n: [1, 2.6], gap: [.4, 1.2], rest: 9, size: [.86, 1.1], vary: .035, young: [.4, 1.42, 1.22], answer: .3 },
  pigs: { v: ['oink'], n: [2, 7], gap: [.08, .5], rest: 6, size: [.8, 1.12], vary: .07, other: ['squeal', .07] },
  dog: { v: ['bark', 'bark2'], n: [2, 7], gap: [.12, .5], rest: 10, size: [.95, 1.08], vary: .035, own: 1 },
  cat: { v: ['meow'], n: [1, 2.7], gap: [.6, 1.8], rest: 11, size: [.94, 1.1], vary: .03 },
  crows: { v: ['caw'], n: [2, 5.5], gap: [.18, .42], rest: 9, size: [.94, 1.06], vary: .02, set: [[0, 5], [5, 9]], answer: .2 },
};
class LHerd extends Learned {
  begin() { this.b = []; }
  trigger() { if (this.b.length) { const b = this.r.pick(this.b); b.wait = this.call(b) + 2; } }
  one(b, m, t, g) { const r = this.r, v = this.H.vary, q = b.rate * r.range(1 - v * 2, 1 + v * 2); this.cue('call', { i: b.i, dur: m.dur / q }, t); this.k.play(m, 0, 99, { delay: t, rate: q, pitch: b.pitch * r.range(1 - v, 1 + v), gain: b.a * g, pan: b.pan, lp: b.lp, far: b.far, fin: .003, fout: .02 }); return m.dur / q; }
  call(b) {
    const r = this.r, H = this.H; if (H.other && r.next() < H.other[1]) return this.one(b, r.pick(MODELS[H.other[0]]), 0, .8); let t = 0; const L = MODELS[b.v], S = b.set;
    for (let n = r.range(...H.n) | 0; n > 0; n--) { let k = 0, m; do m = S[r.next() * S.length | 0]; while (m === b.last && S.length > 1 && k++ < 9); b.last = m; t += this.one(b, L[m], t, r.range(.72, 1.05)) + r.range(...H.gap); } return t;
  }
  make(i) { const r = this.r, H = this.H, near = i % 3 === 0 ? r.range(.6, 1) : r.next() * .6, v = H.v[i % H.v.length], n = MODELS[v].length, [a, z] = H.set ? H.set[i % H.set.length] : [0, n], all = Array.from({ length: z - a }, (_, k) => a + k), set = []; while (set.length < Math.min(H.own ? 6 : 4, z - a)) set.push(all.splice(r.next() * all.length | 0, 1)[0]); const y = H.young && i % 3 === 2; return { i, v, set, pitch: r.range(...H.size) * (y ? H.young[1] : 1), rate: r.range(.95, 1.06) * (y ? H.young[2] : 1), a: (.12 + near * near * .55) * (y ? .7 : 1), lp: 2600 + near * 13000, far: (1 - near) * 2, pan: r.bi() * (.25 + near * .5), wait: .3 + i * 1.7 + r.next() * 2 }; }
  process(L, R, n, p) {
    const r = this.r, H = this.H; while (this.b.length < p.count) this.b.push(this.make(this.b.length)); this.b.length = p.count; this.busy = (this.busy || 0) - this.dt;
    for (const b of this.b) if ((b.wait -= this.dt) <= 0) { if (r.next() < this.hush) { b.wait = r.range(1.5, 5); continue; } if (this.busy > .2 && r.next() < .7) { b.wait = r.range(.3, 1.5); continue; } this.busy = this.call(b); b.wait = this.busy + H.rest * lerp(2.4, .4, p.activity) * r.range(.6, 1.5) * (.6 + this.b.length * .12); if (H.answer) for (const c of this.b) if (c !== b && r.next() < H.answer * (.4 + p.activity)) c.wait = Math.min(c.wait, this.busy * r.range(.6, 1) + r.range(.1, .8)); } this.k.render(L, R, n);
  }
}
const herd = id => class extends LHerd { begin() { super.begin(); this.H = HERD[id]; } };
// Hens mutter all day in loose, slowing runs, and every so often one works herself up to a cackle.
class LHens extends LHerd {
  begin() { super.begin(); this.H = { v: ['cluck'], size: [.92, 1.1], vary: .05, rest: 3.4 }; }
  call(b) { const r = this.r, L = MODELS.cluck; let t = 0, g = r.range(.16, .42); for (let n = r.range(1, 7) | 0; n > 0; n--) { this.one(b, L[r.next() < .75 ? r.pick(b.set) : r.next() * L.length | 0], t, r.range(.4, .85)); t += g * r.range(.8, 1.2); g *= 1.06; } if (r.next() < .16) t += this.one(b, r.pick(MODELS.bawk), t, .95) + .2; else if (r.next() < .12) t += this.one(b, r.pick(MODELS.bawk), t, .35); return t * .6; }
}
// Church bells. The tones, their strengths and how long each one lasts were measured from a village bell.
const BELL = [[.5, .1, 9], [1, .7, 5], [1.196, .4, 2.4], [1.5, .06, 2], [2, 1, 1.1], [2.65, .36, .9], [2.99, .16, 1.3], [3.28, .3, .8], [4.13, .62, .7], [5.38, .26, .7], [6.74, .42, .55], [8.16, .22, .55], [9.6, .06, .4]];
class LBells extends Learned {
  begin() { this.wait = .6; this.i = 0; this.left = 0; }
  tone(d, f, tau, a, pan) { const sr = this.sr, k = Math.exp(-1 / (tau * sr)), W = TAU * f / sr, h = this.r.next() * TAU; if (a > 2e-5) this.k.rg.push({ a: 0, d: Math.round(d * sr), c: 2 * k * Math.cos(W), k2: k * k, y1: a * Math.sin(h - W) / k, y2: a * Math.sin(h - 2 * W) / (k * k), n: Math.log(a / 1e-5) * tau * sr | 0, l: Math.sqrt(1 - pan), r: Math.sqrt(1 + pan) }); }
  strike(k, d, v) { const r = this.r, f = 408 * this.size * k; for (const [m, a, t] of BELL) { const q = f * m, A = a * v * .085 * (m > 4 ? .5 + v * .6 : 1); if (q > 9000) continue; this.tone(d, q, t * 1.25 / Math.pow(k, .5), A, -.1); if (m < 3) this.tone(d, q * (1 + .0011 / m), t * 1.1, A * .4, r.bi() * .4); } this.g.burst(d, 2600 * k, .8, .004, v * .06, 0); }
  process(L, R, n, p) {
    const r = this.r; this.size = lerp(1.55, .7, p.size); if ((this.wait -= this.dt) <= 0) {
      const say = (k, d, v, i) => { this.strike(k, d, v); this.cue('bell', { i, v }, d); };
      if (p.mode === 0) { say(1, 0, r.range(.85, 1), 0); this.wait = lerp(5, 1.7, p.pace) * r.range(.97, 1.03); }
      else if (p.mode === 1) { const S = [1, 1.125, 1.25, 1.333, 1.5], N = S.length; if (this.i % N === 0) { this.row ||= [4, 3, 2, 1, 0]; const o = (this.i / N & 1), q = this.row.slice(); if (r.next() < .8) for (let j = o; j < N - 1; j += 2) if (r.next() < .7) [q[j], q[j + 1]] = [q[j + 1], q[j]]; this.row = q; } const j = this.row[this.i++ % N]; say(S[j], 0, r.range(.55, .8), j); this.wait = lerp(.62, .27, p.pace) * r.range(.95, 1.05) + (this.i % (N * 2) === 0 ? .25 : 0); }
      else { if (this.left <= 0) this.left = 1 + (this.hour = ((this.hour ?? (r.next() * 6 | 0) + 2) % 12) + 1) - 1; say(1, 0, r.range(.8, .95), 0); this.wait = --this.left > 0 ? lerp(3.4, 1.7, p.pace) * r.range(.99, 1.01) : lerp(40, 12, p.pace); }
    } this.g.render(L, R, n); this.k.render(L, R, n);
  }
}
// The hive's hum, and single bees that come past: louder and higher coming, lower going.
class LBees extends Learned {
  begin() { this.fly = []; this.d = new Drift(this.r, this.sr, 3); }
  trigger() { this.pass(1.2); }
  pass(v) { const r = this.r, dur = r.range(1.4, 4.5), dir = r.next() < .5 ? -1 : 1, L = MODELS.buzz, m = r.pick(L), up = r.range(.95, 1.35), c = []; let t = 0; while (t < dur) { const w = r.pick(L), d = Math.min(w.dur - .1, 1.2), x = this.k.play(w, 0, d, { delay: t, pitch: up, rate: 1, gain: 1, fin: .12, fout: .12 }); if (x) c.push(x); t += d - .12; } void m; this.fly.push({ c, t: 0, dur, dir, v: v * r.range(.25, .8), up, near: r.range(.12, .6) }); this.cue('buzz', { dur, dir }); }
  process(L, R, n, p) {
    const q = 1 - this.hush, w = .8 + .4 * this.d.step(); this.flow('swarm', (.1 + p.hive * .9) * w * q, { pitch: lerp(.9, 1.12, p.mood), rate: lerp(.9, 1.2, p.mood), lp: 5200 }, { lo: 2, hi: 4, x: .8, sway: .015 }); this.vis = q * w;
    this.poisson((.1 + p.count * .13) * q, () => { if (this.fly.length < 2 + p.count / 3) this.pass(1); });
    for (let j = this.fly.length - 1; j >= 0; j--) { const f = this.fly[j]; f.t += this.dt; const u = (f.t / f.dur) * 2 - 1, x = u * 3.2, d = Math.hypot(x, f.near), g = f.v * f.near * 1.5 / (d * d + f.near) * .8 * clamp((1 - Math.abs(u)) * 6, 0, 1), pan = clamp(f.dir * x / (d + .5), -.95, .95), wob = Math.sin(f.t * 23 + j) * .012 + Math.sin(f.t * 5.1 + j * 2) * .03; for (const c of f.c) { c.pitch = f.up * (1 - .035 * x / d + wob); c.tg = g; c.l = Math.sqrt(1 - pan); c.r = Math.sqrt(1 + pan); for (let b = 0; b < NB; b++) c.eq[b] = g * c.m.g; } if (f.t > f.dur) this.fly.splice(j, 1); }
    this.k.render(L, R, n);
  }
}
// An old tractor ticking over: the learned beat of an idling engine, with the odd missed stroke and a loose panel that rattles as it revs.
class LTractor extends Learned {
  begin() { this.d = new Drift(this.r, this.sr, 5); this.v = 0; }
  trigger() { this.kick = 1; }
  // where each stroke of the engine begins in the learned model, found once from its own beat
  beats(m) { if (m.beats) return m.beats; const N = m.n, x = new Float32Array(N), h = m.hop; for (let i = 0; i < N; i++) { let s = 0; for (let b = 14; b < 34; b++) { const v = LVL[m.env[i * NB + b]]; s += v * v; } x[i] = Math.sqrt(s); } let mu = 0; for (const v of x) mu += v / N; let best = 0, T = 0; for (let k = .07 / h | 0; k < .3 / h; k++) { let s = 0; for (let i = 0; i + k < N; i++) s += (x[i] - mu) * (x[i + k] - mu); s /= N - k; if (s > best * 1.06) { best = s; T = k; } } const B = []; let at = 0; for (let i = 1; i < T; i++) if (x[i] > x[at]) at = i; while (at < N - T * 1.3) { B.push(Math.max(0, at * h - .012)); let q = at + T, z = q; for (let i = q - (T * .15 | 0); i < q + T * .15; i++) if (x[i] > x[z]) z = i; at = z; } return m.beats = Object.assign(B, { T: T * h }); }
  process(L, R, n, p) {
    this.kick = Math.max(0, (this.kick || 0) - this.dt * .45); this.v += (clamp(p.revs + (this.d.step() - .5) * .08 + this.kick * .55, 0, 1.2) - this.v) * this.dt * 2.2; const v = this.v, r = this.r, m = MODELS.motor[0], B = this.beats(m); this.vis = v;
    this.wait -= this.dt; while (this.wait <= 0) { const T = B.T / lerp(.82, 3.4, Math.pow(v, 1.2)), miss = r.next() < .035 * (1 - v), q = lerp(.94, 1.22, v) * r.range(.99, 1.01), g = (miss ? .25 : r.range(.85, 1.08)) * lerp(.9, .72, v), at = r.pick(B); this.k.play(m, at, B.T * 1.12, { delay: Math.max(0, this.wait + this.dt), pitch: q, rate: lerp(1, 1.5, v), gain: g, fin: .006, fout: .05, lp: 3200 + v * 9000, wide: true }); this.k.play(m, at, B.T * 1.1, { delay: Math.max(0, this.wait + this.dt), pitch: q * .55, rate: lerp(1, 1.5, v), gain: g * p.weight * 1.1, fin: .008, fout: .05, lp: 300 }); this.cue('stroke', { v, T }); this.wait += T * r.range(.985, 1.015); }
    this.poisson((1 + v * 26) * p.rattle, d => this.g.ring(d, r.log(900, 3600), r.range(.004, .016), r.next() * .05 * (.4 + v), r.bi() * .4)); this.g.render(L, R, n); this.k.render(L, R, n);
  }
}
// A wind pump: a dry bearing that complains once a turn, the rod's double knock, and air through the blades. It follows the wind when there is any.
class LMill extends Learned {
  begin() { this.a = 0; this.w = .4; this.d = new Drift(this.r, this.sr, 6); this.t = [this.r.range(.5, .56), this.r.range(.4, .46)]; }
  process(L, R, n, p) {
    const r = this.r, g = this.wind == null ? .35 + .5 * this.d.step() : .15 + this.wind * 1.1; this.w += (g * (.3 + p.breeze * 1.3) - this.w) * this.dt * .5; const a0 = this.a, w = this.w; this.a += this.dt * w * .75; this.vis = w; const at = x => Math.floor(this.a - x) > Math.floor(a0 - x), sp = clamp(w * 1.4, .55, 1.5);
    if (at(0)) this.k.event('hinge', { rate: 1.25 * sp, pitch: this.t[0] * r.range(.98, 1.02), gain: p.creak * r.range(.2, .42), dur: 1.1, pan: -.1, fin: .05, fout: .25, far: .4 }); if (at(.52) && r.next() < .75) this.k.event('hinge', { rate: 1.6 * sp, pitch: this.t[1] * r.range(.98, 1.02), gain: p.creak * r.range(.1, .26), dur: .7, pan: .15, fin: .05, fout: .2, far: .4 });
    for (const [x, v] of [[.2, 1], [.28, .55], [.7, .8]]) if (at(x)) { const q = v * p.pump * r.range(.7, 1); this.k.event('plank', { gain: q * .3, pitch: r.range(1.25, 1.35), body: 1.2, dur: .14, far: .5 }); this.g.ring(0, 610 * r.range(.99, 1.01), .09, q * .05); this.g.ring(0, 1430, .05, q * .03); }
    this.flow('wind', w * .28, { pitch: 1.5, hp: 500, lp: 3800 }); this.g.render(L, R, n); this.k.render(L, R, n);
  }
}
class LOwl extends Learned {
  // Hoots one by one, in the rhythm of the species: [start, length, how strong, which hoot]
  process(L, R, n, p) {
    if ((this.wait -= this.dt) <= 0 && this.r.next() < this.hush) this.wait = this.r.range(2, 5);
    if (this.wait <= 0) {
      const r = this.r, great = !p.species, H = great ? [[0, .42, .75, 3], [.62, .17, .6, 0], [.86, .44, 1, 3], [1.72, .42, .95, 2], [2.42, .46, .85, 3]] : [[0, .36, .7, 0], [1.42, .3, .8, 1], [1.75, .46, .9, 2], [3.3, .58, 1, 3]], up = (great ? r.pick([.52, .52, .6]) : 1) * r.range(.98, 1.02), sp = r.range(.94, 1.08), g = r.range(.8, 1.1), pan = r.bi() * .12;
      for (const [t, d, a, k] of H) { const m = MODELS.owl[k]; this.k.play(m, 0, 99, { delay: t * sp, rate: m.dur / (d * 1.12), pitch: up * r.range(.994, 1.006), gain: g * a * r.range(.92, 1.06), pan, lp: great ? 900 : 0, fin: .02, fout: .07 }); this.cue('hoot', { dur: d }, t * sp); }
      this.wait = 3.5 + p.every * r.range(.6, 1.4);
    } this.k.render(L, R, n);
  }
}
class LCrickets extends Learned {
  begin() { this.c = []; this.i = 0; }
  // Each cricket keeps its own steady beat, faster when it is warm, and now and then stops to listen. Beyond the near ones, a field of faint ones.
  process(L, R, n, p) {
    const r = this.r, w = lerp(.6, 1.3, (p.temp - 10) / 26), f = 1 + (p.temp - 23) * .007, near = Math.min(9, Math.ceil(p.count / 2)), N = near + Math.min(12, 3 + p.count / 2 | 0);
    while (this.c.length < N) { const i = this.c.length, far = i >= near, a = r.next(), low = i % 3 === 1; this.c.push({ id: low ? 'cricket6' : 'cricket', far, a: far ? .02 + a * .035 : .06 + a * a * .3, pitch: low ? r.range(1.45, 1.72) : r.range(.9, 1.06), rate: r.range(1, 1.18), pan: r.bi() * .95, lp: far ? 5200 : 7000 + a * 9000, wait: r.next(), beat: r.range(.5, .78), left: 8 + r.next() * 30 | 0, v: r.next() * 7 | 0 }); }
    if (this.near !== near || this.c.length > N) { this.c.length = 0; this.near = near; return this.k.render(L, R, n); }
    this.c.forEach((c, i) => { if ((c.wait -= this.dt) > 0) return; if (r.next() < this.hush * this.hush * .8) { c.wait = r.range(1, 4); return; } if (!c.far) this.cue('chirp', { i }); if (r.next() < .2) c.v = r.next() * 7 | 0; this.k.play(MODELS[c.id][c.v], 0, 99, { rate: w * c.rate, pitch: f * c.pitch, gain: c.a * r.range(.85, 1.05), pan: c.pan, lp: c.lp, far: c.far ? 1.1 : .15, fin: .003, fout: .015 }); c.wait += c.beat / w * r.range(.985, 1.015); if (--c.left < 0) { c.left = 8 + r.next() * 40 | 0; c.wait += r.range(.8, 5); } }); this.k.render(L, R, n);
  }
}
// voice, beats between calls, calls in a row, pitch
const PONDLIFE = [['ribbit', .72, [3, 8], 1], ['creek', 1.05, [2, 6], .96], ['grunt', .42, [2, 4], 1], ['quonk', .5, [4, 11], 1]];
class LFrogs extends Learned {
  begin() { this.b = []; }
  trigger() { if (this.b.length) this.croak(this.r.pick(this.b)); }
  croak(b) { const r = this.r, K = PONDLIFE[b.v], L = MODELS[K[0]]; let t = 0; for (let n = r.range(...K[2]) | 0; n > 0; n--) { const m = L[r.next() < .7 ? b.m : r.next() * L.length | 0], rate = b.rate * r.range(.97, 1.03); this.cue('croak', { i: this.b.indexOf(b), dur: m.dur / rate }, t); this.k.play(m, 0, 99, { delay: t, rate, pitch: b.pitch * r.range(.99, 1.01), gain: b.a * r.range(.85, 1.05), pan: b.pan, lp: b.lp, far: b.far, fin: .003, fout: .02 }); t += Math.max(b.beat * r.range(.96, 1.05), m.dur / rate + .03); } return t; }
  process(L, R, n, p) {
    const r = this.r; while (this.b.length < p.count) { const i = this.b.length, near = i % 3 === 0 ? r.range(.6, 1) : r.next() * .5, v = [0, 3, 1, 0, 2][i % 5]; this.b.push({ v, m: r.next() * MODELS[PONDLIFE[v][0]].length | 0, beat: PONDLIFE[v][1] * r.range(.92, 1.12), pitch: PONDLIFE[v][3] * r.range(.92, 1.07), rate: r.range(.94, 1.06), a: .1 + near * near * .55, lp: 2400 + near * 9000, far: (1 - near) * 2, pan: r.bi() * .75, wait: i * .5 + r.next() }); } this.b.length = Math.min(this.b.length, p.count);
    // one calling sets the others off
    for (const b of this.b) if ((b.wait -= this.dt) <= 0) { if (r.next() < this.hush) { b.wait = r.range(1, 3.5); continue; } b.wait = this.croak(b) + r.range(.5, 1.6) + r.exp() * lerp(9, 1.3, p.activity); for (const c of this.b) if (c !== b && c.wait > 1 && r.next() < .12 + p.activity * .22) c.wait = r.range(.2, 1); } this.k.render(L, R, n);
  }
}
class LSteps extends Learned {
  begin() { this.side = 1; this.mood = new Drift(this.r, this.sr, 4); }
  // One whole real step at a time (its own heel, roll and toe), then the ground's body and grit around it.
  foot(p, T) {
    const r = this.r, S = p.surface, run = clamp((p.pace - 125) / 45, 0, 1), boots = p.shoes === 1, pan = this.side * .08, w = p.weight, A = (.5 + w * .5) * (1 + run * .25) * r.range(.86, 1.1), foot = 1 + this.side * .012, pitch = lerp(1.08, .92, w) * foot, walk = clamp(p.pace / 104, .8, 1.45), lp = boots ? 0 : 5200;
    const o = (g, x) => ({ gain: A * g * r.range(.88, 1.1), pitch: pitch * r.range(.97, 1.03), pan, ...x }), at = m => m ? m.m.split * m.m.hop / walk : 0, heel = .03, toe = heel + lerp(.125, .05, run) / walk * r.range(.9, 1.1);
    const h = .05, hard = S === 4 || S === 1; // the heel lands a moment after the picture's cue
    if (hard) {
      this.k.event('shoe', o(boots ? 1.25 : .75, { delay: Math.max(0, h - .02), rate: walk * r.range(.95, 1.05), lp: boots ? 9000 : 3200, body: .8, fout: .05 }));
      if (S === 1) { const b = r.range(.85, 1.15); this.k.event('plank', o(.7 + w * .9, { delay: h - .01, pitch: pitch * b, damp: r.range(.8, 1.2) })); this.k.event('plank', o(.25 + w * .3, { delay: h + toe - heel, pitch: pitch * b * 1.12, lp: 3500 })); if (r.next() < .12) this.k.event('creak', { delay: h + .08, gain: r.range(.04, .11), rate: r.range(.7, 1.1), pitch: r.range(.8, 1.1), lp: 3500 }); }
      else { this.k.event('sconc', o(.2 + w * .36, { delay: h - .01, lp: 1100, damp: 1.3 })); this.k.event('stone', o(boots ? .42 : .28, { delay: h, rate: walk * 1.05, lp: 7000, hp: 500, fout: .1 })); }
    } else {
      // One real step's heel, then another's toe, joined in the lull between them.
      const L = MODELS[['gravel', 0, 'snow', 'leaves', 0, 'sand'][S]], pick = q => { let m, n = 0; do m = L[r.next() * L.length | 0]; while ((m === this.was || m === q) && n++ < 6); return m; }, a = pick(), b = r.next() < .65 ? pick(a) : a; this.was = a;
      const g = [1.1, 0, 1.15, 1.1, 0, 1.1][S], q1 = walk * r.range(.95, 1.07), q2 = walk * r.range(.95, 1.1), soft = boots ? 0 : 7500, x = .03, d1 = a.cut[0][1] / q1, on = Math.min(.12, a.split * a.hop / q1), t0 = Math.max(0, h - on), k = run > .3 ? 1.12 : 1;
      this.k.play(a, 0, a.cut[0][1] + x, o(g, { delay: t0, rate: q1, lp: soft, fin: .002, fout: x })); this.k.play(b, Math.max(0, b.cut[1][0] - x), 99, o(g * r.range(.8, 1.05) * k, { delay: t0 + d1 - x, rate: q2, lp: soft, fin: x, fout: .06, pan: pan * .7 }));
      if (S === 0) { const s = r.pick(MODELS.stone); this.k.play(s, 0, 99, o(.3, { delay: Math.max(0, h - .02), rate: walk * r.range(.75, .95), pitch: r.range(.8, 1.05), lp: 9000, fin: .004, fout: .12 })); }
      this.k.event('sconc', o(.05 + w * .2, { delay: h, lp: 260, pitch: pitch * .75 })); // the weight of the body, felt more than heard
    }
    if (p.cloth > .01) this.k.event('cloth', { delay: T * r.range(.3, .42), gain: p.cloth * r.range(.05, .13) * (1 + run), rate: r.range(.8, 1.1) * (1 + run * .4), pitch: r.range(.85, 1.05), pan: -pan, lp: 5000, fin: .05, fout: .1 }); if (r.next() < p.gear * .8) this.k.event('gear', { delay: heel + r.next() * .08, gain: p.gear * r.range(.1, .3), rate: r.range(.9, 1.15), pitch: r.range(.9, 1.15), pan: r.bi() * .12 });
  }
  process(L, R, n, p) { if ((this.wait -= this.dt) <= 0) { const T = 60 / p.pace; this.side = -this.side; this.cue('step', { side: this.side, T, surface: p.surface }, .05); this.foot(p, T); this.wait = T * (1 + this.side * .012) * lerp(.965, 1.035, this.mood.step(40)) * this.r.range(.98, 1.02); } this.k.render(L, R, n); }
}
// class and level. Wind chimes have no free reference yet, so they stay on their hand-made version.
const WAVE_LEAD = 2.2; // seconds a wave is announced ahead, so a picture can show it rolling in
const LEARNED = { owl: [LOwl, 1.5], waves: [LWaves, 1.6], rain: [LRain, 1.5], thunder: [LThunder, 1.9], wind: [LWind, 2.6], stream: [LStream, 1.8], fire: [LFire, 1.35], birds: [LBirds, 3], crickets: [LCrickets, 1.9], frogs: [LFrogs, .72], footsteps: [LSteps, .95], honey: [LHoney, 2.9], coqui: [LCoqui, 2.2], cicadas: [LCicadas, 2.6], falls: [LFalls, 1.7], drips: [LDrips, 5], rooster: [herd('rooster'), 1.7], hens: [LHens, 2.1], cows: [herd('cows'), 1.8], sheep: [herd('sheep'), 1.7], pigs: [herd('pigs'), 1.9], dog: [herd('dog'), 1.6], cat: [herd('cat'), 1.5], crows: [herd('crows'), 1.6], bells: [LBells, 2.6], bees: [LBees, 2], tractor: [LTractor, 1.6], mill: [LMill, 3] };
/* ---------- places: which sounds belong where ---------- */
const PLACES = {
  cove: { name: 'The cove', ids: ['waves', 'rain', 'thunder', 'wind', 'stream', 'fire', 'birds', 'owl', 'crickets', 'frogs', 'footsteps', 'chimes'] },
  jungle: { name: 'Rainforest', ids: ['falls', 'stream', 'rain', 'drips', 'thunder', 'wind', 'honey', 'coqui', 'cicadas', 'footsteps'] },
  farm: { name: 'The farm', ids: ['rooster', 'hens', 'cows', 'sheep', 'pigs', 'dog', 'cat', 'crows', 'birds', 'bees', 'crickets', 'bells', 'tractor', 'mill', 'wind', 'rain', 'thunder', 'footsteps'] },
};

/* ---------- foley props ----------
   One-shot objects. Force f (0..1) changes the character, not only the level: harder is brighter,
   quicker and wakes more of the surface underneath. */
const one = (id, o = {}) => (k, r, f, t = 0, e = 1) => { const m = k.event(id, { delay: t, gain: (.3 + f * .85) * e * (o.g || 1), lp: f > .85 ? 0 : 2200 * Math.pow(9, f), pitch: r.range(.95, 1.05) * (1.06 - f * .1) * (o.p || 1), rate: r.range(.95, 1.05) * (.92 + f * .14) * (o.r || 1), pan: r.bi() * .06, fout: o.fo || .04 }); if (o.body) k.event('book', { delay: t, gain: o.body * f * e * .6, pitch: .6, lp: 260 }); return m; };
const PROPS = {
  knock: { name: 'Knock', play(k, r, f) { let t = 0; for (let i = 0; i < 3; i++) { one('knock', { body: .4 })(k, r, f * r.range(.85, 1.1), t, r.range(.8, 1)); t += r.range(.17, .24); } } },
  door: { name: 'Door shut', play: one('door', { body: .8 }) }, hinge: { name: 'Creaky hinge', play: one('hinge', { g: .7 }) }, page: { name: 'Page turn', play: one('page', { g: .8 }) },
  book: { name: 'Book drop', play: one('book', { body: 1 }) }, can: { name: 'Open a can', play: one('can') }, coins: { name: 'Coins', play(k, r, f) { one('coins')(k, r, f); if (f > .5) one('coins', { p: 1.1 })(k, r, f * .7, r.range(.08, .2), .5); } },
  pot: { name: 'Pot clang', play: one('pot', { body: .5, fo: .3 }) }, glass: { name: 'Glass break', play(k, r, f) { one('glass', { body: .4, fo: .3 })(k, r, f); if (f > .8) one('glass', { p: 1.18, fo: .3 })(k, r, .5, r.range(.05, .16), .5); } },
  typing: { name: 'Typing', play(k, r, f) { let t = 0; for (let i = 0, n = 10 + r.next() * 7 | 0; i < n; i++) { one('key', { p: r.next() < .14 ? .75 : 1 })(k, r, f * r.range(.65, 1), t, r.range(.6, 1)); t += r.range(.08, .17) + (r.next() < .14 ? .17 : 0); } } },
  pour: { name: 'Pour water', play: one('pour', { fo: .4, g: 1.2 }) }, jacket: { name: 'Jacket', play(k, r, f) { one('jacket', { g: .8 })(k, r, f); one('cloth')(k, r, f, r.range(.15, .4), .8); } },
};

/* ---------- catalogue ---------- */
const P = (label, def, min, max, step = .01, unit = '') => ({ label, def, min, max, step, unit });
const O = (label, options, def = 0) => ({ label, options, def });
class Quiet extends Voice { process() {} } // stands in until the learned models are there
const SOUNDS = {
  waves: { name: 'Ocean waves', V: Waves, trim: 1.5, hit: 'Send a wave', p: { size: P('Wave size', .7, .15, 1), period: P('Time between waves', 7, 3, 14, .5, 's'), foam: P('Foam', .6, 0, 1), gulls: P('Seagulls', .25, 0, 1) } },
  rain: { name: 'Rain', V: Rain, trim: 3.4, p: { intensity: P('Intensity', .5, 0, 1), drips: P('Close drips', 0, 0, 1), surface: O('Falling on', ['Ground', 'Roof', 'Puddles']) } },
  thunder: { name: 'Thunder', V: Thunder, trim: 1.1, hit: 'Strike now', p: { close: P('Closeness', .55, 0, 1), every: P('Average gap', 14, 4, 60, 1, 's') } },
  wind: { name: 'Wind', V: Wind, trim: 1.9, p: { strength: P('Strength', .65, .1, 1), gusts: P('Gustiness', .6, 0, 1), whistle: P('Whistle', .15, 0, 1), leaves: P('Leaves', .15, 0, 1) } },
  stream: { name: 'Stream', V: Stream, trim: 2.2, p: { flow: P('Flow', .5, 0, 1), depth: P('Depth', .4, 0, 1) } },
  fire: { name: 'Campfire', V: Fire, trim: 2, hit: 'Pop a log', p: { size: P('Flames', .5, 0, 1), crackle: P('Crackle', .6, 0, 1) } },
  birds: { name: 'Birdsong', V: Birds, trim: 2.6, hit: 'Call', p: { count: P('How many', 4, 1, 10, 1), activity: P('Chattiness', .6, 0, 1) } },
  owl: { name: 'Owl', V: Owl, trim: 2.2, hit: 'Hoot', p: { every: P('Average gap', 7, 1, 40, 1, 's'), species: O('Species', ['Great horned', 'Spotted']) } },
  crickets: { name: 'Crickets', V: Crickets, trim: 4, p: { count: P('How many', 7, 1, 24, 1), temp: P('Temperature', 24, 10, 36, 1, '°C') } },
  frogs: { name: 'Frogs', V: Frogs, trim: 3.4, hit: 'Croak', p: { count: P('How many', 4, 1, 14, 1), activity: P('Chattiness', .6, 0, 1) } },
  footsteps: { name: 'Footsteps', V: Footsteps, trim: 3.2, hit: 'One step', p: { pace: P('Pace', 104, 50, 180, 1, ' steps/min'), weight: P('Weight', .6, .1, 1), cloth: P('Clothing', .4, 0, 1), gear: P('Belt and gear', .1, 0, 1), shoes: O('Shoes', ['Trainers', 'Boots'], 1), surface: O('Surface', ['Gravel', 'Wood', 'Snow', 'Dry leaves', 'Pavement', 'Sand']) } },
  chimes: { name: 'Wind chimes', V: Chimes, trim: 2.2, hit: 'Ring', p: { breeze: P('Breeze', .4, 0, 1), pitch: P('Pitch', 0, -12, 12, 1, ' st'), ring: P('Ring length', 1, .3, 2, .1, '×') } },
  falls: { name: 'Waterfall', V: Quiet, trim: 1, p: { flow: P('Water', .55, 0, 1), height: P('Height', .6, 0, 1) } },
  drips: { name: 'Dripping leaves', V: Quiet, trim: 1, p: { amount: P('How many', .5, 0, 1), size: P('Drop size', .5, 0, 1), water: P('Into water', .3, 0, 1) } },
  rooster: { name: 'Rooster', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 1, 1, 3, 1), activity: P('Chattiness', .5, 0, 1) } },
  hens: { name: 'Hens', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 5, 1, 9, 1), activity: P('Chattiness', .5, 0, 1) } },
  cows: { name: 'Cows', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 3, 1, 6, 1), activity: P('Chattiness', .5, 0, 1) } },
  sheep: { name: 'Sheep', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 5, 1, 9, 1), activity: P('Chattiness', .5, 0, 1) } },
  pigs: { name: 'Pigs', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 3, 1, 5, 1), activity: P('Chattiness', .5, 0, 1) } },
  dog: { name: 'Farm dog', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 1, 1, 2, 1), activity: P('Chattiness', .5, 0, 1) } },
  cat: { name: 'Cat', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 1, 1, 2, 1), activity: P('Chattiness', .5, 0, 1) } },
  crows: { name: 'Crows', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 3, 1, 6, 1), activity: P('Chattiness', .5, 0, 1) } },
  bells: { name: 'Church bells', V: Quiet, trim: 1, p: { mode: O('Ringing', ['One bell', 'Peal', 'Clock']), pace: P('Pace', .5, 0, 1), size: P('Bell size', .5, 0, 1) } },
  bees: { name: 'Beehive', V: Quiet, trim: 1, hit: 'Fly past', p: { hive: P('Hive', .5, 0, 1), count: P('Bees flying', 5, 0, 12, 1), mood: P('Temper', .3, 0, 1) } },
  tractor: { name: 'Tractor', V: Quiet, trim: 1, hit: 'Rev', p: { revs: P('Engine speed', .25, 0, 1), weight: P('Rumble', .6, 0, 1), rattle: P('Rattle', .4, 0, 1) } },
  mill: { name: 'Wind pump', V: Quiet, trim: 1, p: { breeze: P('Breeze', .5, 0, 1), creak: P('Creak', .6, 0, 1), pump: P('Pump knock', .5, 0, 1) } },
  honey: { name: 'Rainforest birds', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 5, 1, 10, 1), activity: P('Chattiness', .6, 0, 1) } },
  coqui: { name: 'Coquí frogs', V: Quiet, trim: 1, hit: 'Call', p: { count: P('How many', 8, 1, 20, 1), activity: P('Chattiness', .6, 0, 1) } },
  cicadas: { name: 'Cicadas', V: Quiet, trim: 1, p: { count: P('Choir', .5, 0, 1), heat: P('Heat', .5, 0, 1), time: O('Time', ['Day', 'Night']) } },
};
// size, decay (s) and damp shape the lasting echo. taps: scattered first reflections [how many, from s, to s, level].
// slaps: single clear echoes [s, level, brightness Hz]. tone: how bright the echo is. air: the quiet background's colour.
const SPACES = {
  open: { name: 'Open air', size: .7, decay: .5, damp: .6, wet: .1, tone: 5000, taps: [6, .004, .03, .5], slaps: [], air: 1000 },
  forest: { name: 'Forest', size: 1.25, decay: 1.3, damp: .62, wet: .3, tone: 4200, taps: [26, .012, .19, .8], slaps: [], air: 1500 },
  lake: { name: 'Lakeshore', size: 1.6, decay: 1.7, damp: .7, wet: .24, tone: 3200, taps: [12, .01, .12, .5], slaps: [[.41, .34, 2200], [.63, .2, 1500], [.98, .1, 1000]], air: 1100 },
  snow: { name: 'Deep snow', size: .5, decay: .22, damp: .85, wet: .06, tone: 1600, taps: [4, .003, .02, .35], slaps: [], air: 600 },
  porch: { name: 'Wooden porch', size: .32, decay: .34, damp: .5, wet: .34, tone: 6000, taps: [14, .003, .034, 1.1], slaps: [], air: 500 },
  room: { name: 'Room', size: .4, decay: .55, damp: .38, wet: .36, tone: 7500, taps: [16, .004, .045, 1], slaps: [], air: 260 },
  canyon: { name: 'Canyon', size: 2.1, decay: 3.2, damp: .42, wet: .42, tone: 4500, taps: [8, .03, .2, .4], slaps: [[.36, .6, 3600], [.71, .42, 2400], [1.12, .28, 1700], [1.6, .16, 1100]], air: 700 },
  jungle: { name: 'Rainforest', size: 1.1, decay: 1.05, damp: .74, wet: .34, tone: 3300, taps: [30, .009, .16, .85], slaps: [[.29, .16, 1500]], air: 1300 },
  farm: { name: 'Farmyard', size: .95, decay: .6, damp: .66, wet: .17, tone: 3800, taps: [10, .008, .07, .55], slaps: [[.17, .22, 2300], [.46, .1, 1300]], air: 900 },
  cave: { name: 'Cave', size: 1.7, decay: 5, damp: .3, wet: .6, tone: 5200, taps: [22, .008, .11, .9], slaps: [[.23, .3, 3000]], air: 220 },
};

/* ---------- reverb: first reflections, distinct echoes, then a smooth tail ---------- */
class Reverb {
  constructor(sr) { this.sr = sr; this.set(SPACES.forest); }
  set(s) {
    const sr = this.sr, r = new Rng(77), at = t => Math.max(1, Math.round(t * sr)); this.s = s; this.ph = 0;
    this.d = [1129, 1367, 1559, 1787, 1949, 2203, 2411, 2647].map((x, j) => { const n = Math.round(x * s.size * sr / 44100); return { b: new Float32Array(n + 32), n, i: 0, z: 0, y: 0, g: Math.pow(10, -3 * n / sr / s.decay), w: .11 + j * .037 }; });
    this.ap = [113, 173, 277, 389].map(x => ({ b: new Float32Array(Math.round(x * (.6 + s.size * .4) * sr / 44100)), i: 0 })); this.lp = 0;
    this.N = 1 << Math.ceil(Math.log2(sr * 2)); this.h = new Float32Array(this.N); this.hi = 0; this.start = at(s.taps[1] + .3 * (s.taps[2] - s.taps[1])); const [n, a, z, g] = s.taps; this.t = [];
    for (let i = 0; i < n; i++) { const u = (i + r.next()) / n, t = a + (z - a) * Math.pow(u, 1.3), v = g / Math.sqrt(n) * Math.pow(.18, u) * (r.next() < .5 ? -1 : 1) * r.range(.7, 1.3), p = r.next(); this.t.push([at(t), v * Math.sqrt(p) * 1.4, v * Math.sqrt(1 - p) * 1.4]); }
    this.e = s.slaps.map(([t, g, f], i) => ({ t: at(t), u: at(t + .013), g, k: 1 - Math.exp(-TAU * f / sr), l: 0, l2: 0, r: 0, r2: 0, p: i & 1 ? .35 : -.35 }));
  }
  render(I, L, R, n) {
    const d = this.d, k = this.s.damp, h = this.h, M = this.N - 1, T = this.t, tk = 1 - Math.exp(-TAU * this.s.tone / this.sr);
    this.ph += n / this.sr; const mod = d.map(o => 8 + 7 * Math.sin(TAU * this.ph * o.w * 2.7)); // slow drift keeps the tail from ringing like metal
    for (let i = 0; i < n; i++) {
      this.lp += (I[i] - this.lp) * tk; const q = this.hi; h[q] = this.lp + 1e-15; this.hi = (q + 1) & M; let el = 0, er = 0;
      for (let j = 0; j < T.length; j++) { const t = T[j], v = h[(q - t[0]) & M]; el += v * t[1]; er += v * t[2]; }
      for (let j = 0; j < this.e.length; j++) { const o = this.e[j]; o.l += (h[(q - o.t) & M] - o.l) * o.k; o.r += (h[(q - o.u) & M] - o.r) * o.k; o.l2 += (o.l - o.l2) * o.k; o.r2 += (o.r - o.r2) * o.k; el += o.l2 * o.g * (1 - o.p) * 2.4; er += o.r2 * o.g * (1 + o.p) * 2.4; }
      let x = h[(q - this.start) & M]; for (let j = 0; j < 4; j++) { const o = this.ap[j], v = o.b[o.i], y = v - x * .62; o.b[o.i] = x + y * .62; x = y; if (++o.i === o.b.length) o.i = 0; }
      let sum = 0, l = 0, r = 0;
      for (let j = 0; j < 8; j++) { const o = d[j], m = o.b.length; let p = o.i - o.n + mod[j] | 0; if (p < 0) p += m; const v = o.b[p]; o.z += (v - o.z) * (1 - k); sum += o.y = o.z * o.g; if (j & 1) r += j & 2 ? -v : v; else l += j & 2 ? -v : v; }
      sum *= .25; for (let j = 0; j < 8; j++) { const o = d[j]; o.b[o.i] = o.y - sum + (j & 2 ? -x : x) + 1e-20; if (++o.i === o.b.length) o.i = 0; }
      L[i] += l * .32 + el; R[i] += r * .32 + er;
    }
  }
}

/* ---------- engine ---------- */
class SoundEngine {
  constructor({ sampleRate = 44100, seed = Date.now() & 0xffffff } = {}) {
    this.sampleRate = sampleRate; this.time = 0; this.cues = []; this.air = .35; this.propVolume = .8; this.paused = false; this.pr = new Rng(seed + 99); this.ar = new Rng(seed + 7); this.al = new Pink(this.ar); this.ak = new Pink(this.ar); this.ad = new Drift(this.ar, sampleRate, 5); this.ag = 0; this.af = [0, 1].map(() => new Svf(sampleRate)); this.master = .8; this.space = 'forest'; this.src = {}; this.reverb = new Reverb(sampleRate); this.wet = SPACES.forest.wet;
    const B = () => new Float32Array(BLOCK); this.bl = B(); this.br = B(); this.ml = B(); this.mr = B(); this.send = B(); this.fx = B(); this.scare = 0; this.pos = BLOCK;
    Object.entries(SOUNDS).forEach(([id, S], i) => { const p = {}; for (const k in S.p) p[k] = S.p[k].def; this.src[id] = { id, on: false, volume: .8, pan: 0, distance: .2, params: p, seed: seed * 31 + i * 7919 + 1, voice: null, g: 0, level: 0, fl: new Svf(sampleRate), fr: new Svf(sampleRate) }; });
  }
  // set('rain', {on:true, volume:.7, pan:-.3, distance:.4, intensity:.8})
  set(id, o) { const s = this.src[id]; if (!s) throw new Error('Unknown sound: ' + id); for (const k in o) if (k in s.params) { const d = SOUNDS[id].p[k]; s.params[k] = d.options ? clamp(o[k] | 0, 0, d.options.length - 1) : clamp(+o[k], d.min, d.max); } else if (k === 'on') s.on = !!o.on; else if (k === 'volume' || k === 'distance') s[k] = clamp(+o[k], 0, 1); else if (k === 'pan') s.pan = clamp(+o.pan, -1, 1); return this; }
  setSpace(k) { if (SPACES[k] && k !== this.space) { this.space = k; this.reverb.set(SPACES[k]); this.wet = SPACES[k].wet; } return this; }
  trigger(id) { const s = this.src[id]; s.on = true; s.hit = true; }
  wake(s) { if (!s.voice) { const m = MODELS && LEARNED[s.id]; s.trim = m ? m[1] : SOUNDS[s.id].trim; s.voice = new (m ? m[0] : SOUNDS[s.id].V)(this.sampleRate, new Rng(s.seed++)); s.voice.cue = (type, d, delay = 0) => { if (this.cues.length < 400) this.cues.push({ id: s.id, type, t: this.time + delay * this.sampleRate, ...d }); }; } }
  // Plays a prop once. force: 0 soft .. 1 hard. No two takes are the same.
prop(id, force = .6) { if (!MODELS) return; this.pk ||= new Maker(this.sampleRate, this.pr); PROPS[id].play(this.pk, this.pr, clamp(force, .05, 1)); this.cues.push({ id: 'prop', type: id, t: this.time, force }); }
  // What the animals notice: thunder silences them for a while, rain keeps them low, and a walker close by stops the crickets and frogs.
  mood() {
    const S = this.src, up = k => S[k].on && !this.paused ? S[k].volume : 0, rain = up('rain') * S.rain.params.intensity, walk = S.footsteps.level > .004 ? up('footsteps') : 0; this.scare = Math.max(this.scare * (1 - BLOCK / this.sampleRate / 5), clamp(S.thunder.level * 14 - .5, 0, 1.6)); const t = Math.min(1, this.scare), w = S.wind.on && S.wind.voice ? S.wind.voice.vis || 0 : null;
    return { gust: w, hush: { birds: Math.min(.97, t + rain * .55), owl: Math.min(.97, t + rain * .6), crickets: Math.min(.97, t + rain * .75 + walk * .3), frogs: Math.min(.97, t * .8 + walk * .35 - rain * .1), waves: t * .5, honey: Math.min(.97, t + rain * .5), coqui: Math.min(.97, t * .9 + walk * .3 - rain * .2), cicadas: Math.min(.97, t + rain * .8), rooster: Math.min(.97, t + rain * .5), hens: Math.min(.97, t + rain * .4), cows: Math.min(.9, t * .7), sheep: Math.min(.95, t * .8 + rain * .2), pigs: Math.min(.95, t * .8), dog: Math.min(.9, t * .6 + rain * .3 - walk * .2), cat: Math.min(.97, t + rain * .7), crows: Math.min(.97, t + rain * .5), bees: Math.min(.95, t * .4 + rain) } };
  }
  block() {
    const { bl, br, ml, mr, send, fx } = this, { hush, gust } = this.mood(); ml.fill(0); mr.fill(0); send.fill(0);
    for (const id in this.src) {
      const s = this.src[id]; const on = s.on && !this.paused; if (!on && s.g < 1e-4) { s.voice = null; s.level = 0; s.g = 0; continue; }
      this.wake(s); if (!s.trim) s.trim = SOUNDS[id].trim; bl.fill(0); br.fill(0); fx.fill(0); if (s.voice.k) s.voice.k.fx = fx; s.voice.hush = hush[id] || 0; s.voice.wind = gust; s.voice.process(bl, br, BLOCK, s.params); if (s.hit) { s.hit = false; s.voice.trigger(); }
      const near = 1 / (1 + 3.2 * s.distance * s.distance + s.distance), goal = on ? s.volume * s.volume * near * (s.trim || 0) : 0, g0 = s.g; s.g += (goal - s.g) * .06;
      const cut = 17000 * Math.pow(.11, s.distance), narrow = s.distance * .7 + Math.abs(s.pan) * .3, pl = Math.cos((s.pan + 1) * Math.PI / 4) * 1.414, pr = Math.sin((s.pan + 1) * Math.PI / 4) * 1.414, rv = this.wet * (.35 + s.distance * 1.5);
      s.fl.set(cut, .6); s.fr.set(cut, .6); let e = 0;
      for (let i = 0; i < BLOCK; i++) {
        const g = g0 + (s.g - g0) * i / BLOCK, m = (bl[i] + br[i]) * .5, l = s.fl.lpf(lerp(bl[i], m, narrow)) * g * pl, r = s.fr.lpf(lerp(br[i], m, narrow)) * g * pr;
        ml[i] += l; mr[i] += r; send[i] += (l + r) * .5 * rv + fx[i] * g * this.wet; e += l * l + r * r;
      }
      s.level = Math.max(Math.sqrt(e / BLOCK / 2), s.level * .97);
    }
    if (this.pk && this.pk.v.length) { bl.fill(0); br.fill(0); this.pk.render(bl, br, BLOCK); const g = this.propVolume * 1.1; for (let i = 0; i < BLOCK; i++) { ml[i] += bl[i] * g; mr[i] += br[i] * g; send[i] += (bl[i] + br[i]) * g * this.wet * .45; } }
    this.reverb.render(send, ml, mr, BLOCK);
    const cut = SPACES[this.space].air; let any = false; for (const id in this.src) any = any || this.src[id].on; // quiet air, so gaps are never dead silent
    this.ag += ((any && !this.paused ? this.air * this.air * .11 : 0) - this.ag) * .01; const w = this.ag * (.7 + .6 * this.ad.step());
    if (this.ag > 1e-6) { this.af[0].set(cut, .5); this.af[1].set(cut * 1.06, .5); for (let i = 0; i < BLOCK; i++) { ml[i] += this.af[0].lpf(this.al.next()) * w; mr[i] += this.af[1].lpf(this.ak.next()) * w; } }
    const sat = x => { const a = Math.abs(x); return a < .6 ? x : Math.sign(x) * (.6 + .39 * Math.tanh((a - .6) / .39)); };
    for (let i = 0; i < BLOCK; i++) { ml[i] = sat(ml[i] * this.master); mr[i] = sat(mr[i] * this.master); }
    this.pos = 0; this.time += BLOCK;
  }
  render(L, R) { for (let i = 0; i < L.length;) { if (this.pos >= BLOCK) this.block(); const k = Math.min(BLOCK - this.pos, L.length - i); L.set(this.ml.subarray(this.pos, this.pos + k), i); R.set(this.mr.subarray(this.pos, this.pos + k), i); this.pos += k; i += k; } }
  // Everything since the last call: timed cues (t in samples) and how loud and lively each sound is now.
  watch() { const c = this.cues, now = {}; this.cues = []; for (const k in this.src) { const s = this.src[k]; if (s.level > 1e-4) now[k] = [s.level, s.voice && s.voice.vis || 0]; } return { cues: c, now }; }
  state() { const o = { master: this.master, air: this.air, space: this.space, src: {} }; for (const k in this.src) { const s = this.src[k]; o.src[k] = { on: s.on, volume: s.volume, pan: s.pan, distance: s.distance, ...s.params }; } return o; }
  load(o) { this.master = clamp(+(o.master ?? .8), 0, 1); this.air = clamp(+(o.air ?? .35), 0, 1); this.setSpace(o.space); for (const k in this.src) this.set(k, { on: false, ...(o.src && o.src[k]) }); return this; }
}
function wav(L, R, sr) {
  const n = L.length, b = new ArrayBuffer(44 + n * 4), v = new DataView(b), s = (o, t) => { for (let i = 0; i < t.length; i++) v.setUint8(o + i, t.charCodeAt(i)); };
  s(0, 'RIFF'); v.setUint32(4, 36 + n * 4, true); s(8, 'WAVEfmt '); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 2, true); v.setUint32(24, sr, true); v.setUint32(28, sr * 4, true); v.setUint16(32, 4, true); v.setUint16(34, 16, true); s(36, 'data'); v.setUint32(40, n * 4, true);
  for (let i = 0; i < n; i++) { v.setInt16(44 + i * 4, clamp(L[i], -1, 1) * 32767, true); v.setInt16(46 + i * 4, clamp(R[i], -1, 1) * 32767, true); } return b;
}
const api = { PLACES, PROPS, loadModels, prepare: carriers, Maker, Rng, SoundEngine, SOUNDS, SPACES, wav };
if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.SoundLab = api;
})(typeof self !== 'undefined' ? self : this);
