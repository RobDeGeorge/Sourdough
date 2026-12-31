// A MIDI keyboard on the bench: its keys play, its wheels and knobs turn what they were put on. Everything that is plugged in is listened to.
const KEPT = 'midi-map';
/** What a wheel does before anybody has said so: the mod wheel turns what the game turns first, 7 is volume on every keyboard. */
const FIRST = { 1: 'input:0', 7: 'volume' };
export const spoken = cc => cc === 'bend' ? 'Pitch wheel' : cc === '1' ? 'Mod wheel' : `Knob ${cc}`;

export class Midi {
  /** `does`: note(key, loud), off(key), turned(cc, 0 to 1), changed(). */
  constructor(does) {
    this.does = does; this.names = []; this.pedal = false; this.held = new Set();
    try { this.map = { ...FIRST, ...JSON.parse(localStorage.getItem(KEPT) ?? '{}') }; } catch { this.map = { ...FIRST }; }
  }
  get can() { return !!navigator.requestMIDIAccess; }
  /** Whether it may be used without asking first. */
  async allowed() { try { return (await navigator.permissions.query({ name: 'midi' })).state === 'granted'; } catch { return false; } }
  async open() {
    if (this.access) return;
    this.access = await navigator.requestMIDIAccess({ sysex: false });
    this.access.onstatechange = () => this.#look();
    this.#look();
  }
  #look() {
    const all = [...this.access.inputs.values()].filter(i => i.state === 'connected');
    for (const i of all) i.onmidimessage = e => this.#hear(e.data);
    // Linux always has one that only passes on what programs send it.
    const names = all.map(i => i.name ?? 'MIDI keyboard').filter(n => !/^midi through/i.test(n));
    // Pulled out with a key down: nobody will ever say that it was let go.
    if (names.length < this.names.length) { this.pedal = false; for (const k of [...this.held]) this.#off(k); this.held.clear(); }
    this.names = names; this.does.changed();
  }
  #off(key) { this.held.delete(key); this.does.off(key); }
  #hear([status, a, b = 0]) {
    const what = status >> 4;
    if (what === 9 && b > 0) { this.held.delete(a); this.does.note(a, b / 127); (this.down ??= new Set()).add(a); }
    else if (what === 8 || what === 9) { this.down?.delete(a); if (this.pedal) this.held.add(a); else this.#off(a); }
    else if (what === 11 && a === 64) { this.pedal = b >= 64; if (!this.pedal) for (const k of [...this.held]) if (!this.down?.has(k)) this.#off(k); }
    else if (what === 11 && a < 120) this.does.turned(String(a), b / 127);
    else if (what === 14) this.does.turned('bend', Math.min(1, (a + b * 128) / 16383));
  }
  /** One knob turns one thing, and one thing has one knob. */
  put(cc, to) {
    for (const [k, v] of Object.entries(this.map)) if (v === to) this.map[k] = null;
    this.map[cc] = to;
    try { localStorage.setItem(KEPT, JSON.stringify(this.map)); } catch { /* Only for now, then. */ }
    this.does.changed();
  }
}
