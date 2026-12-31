// Writes down what the microphone hears, on the audio thread, and says when each piece was heard.
registerProcessor('ear', class extends AudioWorkletProcessor {
  constructor() { super(); this.piece = new Float32Array(4096); this.n = 0; this.on = true; this.port.onmessage = () => { this.on = false; this.port.postMessage({ data: this.piece.slice(0, this.n), over: true }); }; }
  process([[x]]) {
    if (!this.on) return false;
    if (!x) return true;
    this.began ??= currentTime;
    this.piece.set(x, this.n); this.n += x.length;
    if (this.n === this.piece.length) { this.port.postMessage({ data: this.piece.slice(), began: this.began }); this.n = 0; }
    return true;
  }
});
