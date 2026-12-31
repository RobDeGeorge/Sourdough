// Plays pieces of sound one after the other on the audio thread, as they come from score-worker.js. Late ones leave a gap, and nothing else.
registerProcessor('tape', class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.queue = []; this.off = 0; this.turn = 0; this.count = 0; this.out = 0;
    this.port.onmessage = ({ data }) => {
      if (data.from) { this.from = data.from; this.from.onmessage = ({ data: p }) => { if (p.turn === this.turn) this.queue.push(p); }; }
      // Another beginning, or the end: what still waited is not played.
      if ('turn' in data) { this.turn = data.turn; this.queue = []; this.off = 0; }
    };
  }
  process(_, [[l, r = l]]) {
    const p = this.queue[0];
    if (!p) { for (let i = 0; i < l.length; i++) { l[i] = this.out * (1 - i / l.length); r[i] = l[i]; } this.out = 0; return true; }
    if (p.end) { this.queue.shift(); this.port.postMessage({ end: this.turn }); return true; }
    l.set(p.left.subarray(this.off, this.off + l.length)); r.set(p.right.subarray(this.off, this.off + l.length));
    this.out = l[l.length - 1];
    if (this.count++ % 6 === 0) { let at = p.at + this.off / p.per; if (p.round && at >= p.round[1]) at -= p.round[1] - p.round[0]; this.port.postMessage({ turn: this.turn, at, time: currentTime, per: p.per, peaks: p.peaks }); }
    this.off += l.length;
    if (this.off >= p.left.length) { this.queue.shift(); this.off = 0; this.from.postMessage(this.turn); }
    return true;
  }
});
