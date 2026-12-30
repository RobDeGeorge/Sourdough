// Sound out of the page. It can only begin with a click: browsers want that.
import { Desk } from './engine.js';

export class Out {
  constructor(core, bytes) { this.core = core; this.bytes = bytes; this.heard = [0, 0, 0, 0, 0, 0]; this.sounds = false; this.sound = null; this.told = new Map(); }
  async wake() {
    if (!this.ctx) this.ready = this.#open();
    await this.ready;
    if (this.ctx.state !== 'running') await this.ctx.resume();
  }
  async #open() {
    const ctx = this.ctx = new (window.AudioContext ?? window.webkitAudioContext)({ latencyHint: 'interactive' });
    this.look = ctx.createAnalyser(); this.look.fftSize = 4096; this.look.smoothingTimeConstant = 0;
    this.volume = ctx.createGain(); this.volume.gain.value = this.loud ?? 0.8;
    let node;
    try {
      // Only over https or on this computer itself; elsewhere browsers hide it.
      await ctx.audioWorklet.addModule(new URL('./worklet.js', import.meta.url));
      node = new AudioWorkletNode(ctx, 'sound-bench', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { bytes: this.bytes } });
      node.port.onmessage = ({ data }) => { if (data.heard) { Object.assign(this, data); } else console.warn('the player:', data.wrong); };
      this.say = (...m) => node.port.postMessage(m);
    } catch {
      const desk = new Desk(this.core, ctx.sampleRate, 1 + Math.floor(Math.random() * 1e6));
      node = ctx.createScriptProcessor(1024, 0, 2);
      node.onaudioprocess = ({ outputBuffer: b }) => {
        const [l, r] = desk.render(1024);
        b.getChannelData(0).set(l); b.getChannelData(1).set(r);
        this.heard = [0, 1, 2, 3, 4, 5].map(i => desk.heard(i)); this.sounds = desk.sounds; this.seen = desk.seen; this.movers = desk.movers;
      };
      this.say = (what, ...m) => desk[what](...m);
    }
    this.node = node;
    node.connect(this.look); this.look.connect(this.volume); this.volume.connect(ctx.destination);
    if (this.sound) this.say('load', this.sound);
    for (const [k, v] of this.told) this.say('input', k, v);
  }
  load(sound) { this.sound = sound; this.say?.('load', sound); }
  turn(at, v) { this.say?.('turn', at, v); }
  input(i, v) { this.told.set(i, v); this.say?.('input', i, v); }
  async start(semitones = 0) { await this.wake(); this.say('start', semitones, 1); this.began = this.ctx.currentTime; }
  async repeat(every, semitones = 0) { await this.wake(); this.say('repeat', every, semitones); }
  stop() { this.say?.('stop'); }
  cut() { this.say?.('cut'); }
  loudness(v) { this.loud = v; if (this.volume) this.volume.gain.value = v; }
}
