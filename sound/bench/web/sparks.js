// Sparks that rise off the keys while a sound is heard: the louder it is, the more. Nothing is drawn, or worked out, when all is quiet.
const COLOURS = ['224,154,69', '255,205,130', '76,199,199', '239,227,203'], MOST = 260;

export class Sparks {
  #all = []; #rings = []; #clean = true; #last = 0;
  constructor(canvas) {
    this.canvas = canvas; this.on = true; this.at = new Map();
    for (const w of ['resize', 'scroll']) addEventListener(w, () => this.at.clear(), { passive: true });
    // Each colour with its glow is drawn once, and then only stamped.
    this.stamps = COLOURS.map(c => { const s = document.createElement('canvas'); s.width = s.height = 32; const x = s.getContext('2d'), g = x.createRadialGradient(16, 16, 0, 16, 16, 16); g.addColorStop(0, `rgba(${c},1)`); g.addColorStop(0.26, `rgba(${c},.9)`); g.addColorStop(0.36, `rgba(${c},.2)`); g.addColorStop(1, `rgba(${c},0)`); x.fillStyle = g; x.fillRect(0, 0, 32, 32); return s; });
  }
  /** Where a key is, on the canvas: its middle, its upper edge, its width. Asked once: to ask makes the browser lay out the page. */
  #place(key) {
    if (!this.at.has(key)) { const k = key.getBoundingClientRect(), c = this.canvas.getBoundingClientRect(); this.at.set(key, [k.left - c.left + k.width / 2, k.top - c.top + 6, k.width]); }
    return this.at.get(key);
  }
  #one(x, y, wide, push) {
    if (this.#all.length >= MOST) return;
    const a = -Math.PI / 2 + (Math.random() - 0.5) * 1.5, v = push * (0.5 + Math.random());
    this.#all.push({ x: x + (Math.random() - 0.5) * wide * 0.8, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, r: 1 + Math.random() * 2.2, left: 1, falls: 0.6 + Math.random() * 0.8, c: this.stamps[Math.floor(Math.random() * COLOURS.length)] });
  }
  /** A key is struck. */
  strike(key, loud = 1) {
    if (!this.on || !key) return;
    const [x, y, wide] = this.#place(key);
    for (let i = 0; i < 4 + 24 * loud; i++) this.#one(x, y, wide, 60 + 140 * loud);
    this.#rings.push({ x, y, left: 1 });
  }
  /** Every picture: `keys` are those that sound, `loud` 0 to 1 is how loud it is just now. */
  draw(now, keys, loud) {
    const s = Math.min(0.05, (now - this.#last) / 1000), c = this.canvas; this.#last = now;
    if (this.on && loud > 0.02) for (const key of keys) { const [x, y, wide] = this.#place(key); for (let n = loud * 90 * s + Math.random(); n >= 1; n--) this.#one(x, y, wide, 40 + 150 * loud); }
    if (!this.#all.length && !this.#rings.length) { if (!this.#clean) c.getContext('2d').clearRect(0, 0, c.width, c.height); this.#clean = true; return; }
    this.#clean = false;
    const d = Math.min(2, devicePixelRatio || 1), w = Math.round(c.clientWidth * d), h = Math.round(c.clientHeight * d), x = c.getContext('2d');
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    x.setTransform(d, 0, 0, d, 0, 0); x.clearRect(0, 0, w, h); x.globalCompositeOperation = 'lighter';
    for (const p of this.#all) {
      p.left -= s * p.falls; p.vy -= 12 * s; p.vx *= 1 - 1.2 * s; p.vy *= 1 - 0.9 * s; p.x += p.vx * s; p.y += p.vy * s;
      if (p.left <= 0) continue;
      const q = p.r * 3.4; x.globalAlpha = p.left; x.drawImage(p.c, p.x - q, p.y - q, q * 2, q * 2);
    }
    x.globalAlpha = 1;
    for (const r of this.#rings) { r.left -= s * 2.6; if (r.left <= 0) continue; x.strokeStyle = `rgba(76,199,199,${r.left * 0.7})`; x.lineWidth = 2; x.beginPath(); x.arc(r.x, r.y, 8 + (1 - r.left) * 46, 0, 7); x.stroke(); }
    this.#all = this.#all.filter(p => p.left > 0); this.#rings = this.#rings.filter(r => r.left > 0);
  }
}
