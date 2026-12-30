// The player on the browser's audio thread, where a busy page cannot make it stutter.
import { Core, Desk } from './engine.js';

registerProcessor('sound-bench', class extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.desk = new Desk(new Core(new WebAssembly.Module(processorOptions.bytes)), sampleRate, 1 + Math.floor(Math.random() * 1e6));
    this.count = 0;
    this.port.onmessage = ({ data: [what, ...with_] }) => { try { this.desk[what](...with_); } catch (e) { this.port.postMessage({ wrong: e.message }); } };
  }
  process(_, [out]) {
    const [l, r] = this.desk.render(out[0].length);
    out[0].set(l);
    out[1]?.set(r);
    if (++this.count % 8 === 0) this.port.postMessage({ heard: [0, 1, 2, 3, 4, 5].map(i => this.desk.heard(i)), sounds: this.desk.sounds, seen: this.desk.seen, movers: this.desk.movers });
    return true;
  }
});
