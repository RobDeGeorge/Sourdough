// A recording made ready to lie in a sound: cut where it begins, faded where it ends, 16 bits, as text.
const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/', LETTERS_AT = new Uint8Array(128);
for (let i = 0; i < 64; i++) LETTERS_AT[LETTERS.charCodeAt(i)] = i;

export function encode(data) {
  const b = new Uint8Array(data.length * 2), v = new DataView(b.buffer), out = [], few = new Array(8192);
  for (let i = 0; i < data.length; i++) v.setInt16(i * 2, Math.max(-32768, Math.min(32767, Math.round(data[i] * 32767))), true);
  let k = 0;
  for (let i = 0; i < b.length; i += 3) {
    const n = b[i] << 16 | (b[i + 1] ?? 0) << 8 | (b[i + 2] ?? 0), left = b.length - i;
    few[k++] = LETTERS[n >> 18]; few[k++] = LETTERS[n >> 12 & 63]; few[k++] = left > 1 ? LETTERS[n >> 6 & 63] : '='; few[k++] = left > 2 ? LETTERS[n & 63] : '=';
    // A whole song is a long text: written down piece by piece.
    if (k === few.length) { out.push(few.join('')); k = 0; }
  }
  return out.join('') + few.slice(0, k).join('');
}

/** `from` and `licence` are whose it is, and by what right it is here. `note`: how many semitones over the sound's own note it was played.
 *  Every take is made as loud as the others, unless a `gain` for all is given. */
export function takeOf(a, { from, licence, note = 0, longest = 4, start = null, peak = 0.9, gain = null, fade = 0.02, wide = null, round = null }) {
  const right = a.right ?? a.left, loud = a.left.reduce((m, v, i) => Math.max(m, Math.abs(v), Math.abs(right[i])), 0);
  if (!(loud > 1e-5)) throw new Error('there is no sound in it');
  // From where it rises out of the quiet, a millisecond before.
  const begin = start != null ? Math.round(start * a.rate) : Math.max(0, a.left.findIndex((v, i) => Math.abs(v) > loud * 0.02 || Math.abs(right[i]) > loud * 0.02) - Math.round(a.rate / 1000));
  let end = Math.min(a.left.length, begin + Math.round(longest * a.rate));
  if (!round) while (end > begin + 64 && Math.abs(a.left[end - 1]) < loud * 6e-4 && Math.abs(right[end - 1]) < loud * 6e-4) end--;
  const many = end - begin, out = Math.min(Math.round(fade * a.rate), many >> 1), into = Math.min(Math.round(a.rate / 2000), begin);
  let mid = 0, side = 0;
  for (let i = begin; i < end; i++) { mid += (a.left[i] + right[i]) ** 2; side += (a.left[i] - right[i]) ** 2; }
  const stereo = wide ?? side > mid * 0.003, data = new Float32Array(many * (stereo ? 2 : 1));
  for (let i = 0; i < many; i++) {
    const by = (gain ?? peak / loud) * Math.min(1, round ? 1 : (many - i) / out, into ? i / into : 1), l = a.left[begin + i], r = right[begin + i];
    if (stereo) { data[i * 2] = l * by; data[i * 2 + 1] = r * by; } else data[i] = (l + r) / 2 * by;
  }
  return { rate: a.rate, ...(note && { note }), ...(stereo && { stereo }), ...(round && { round }), from: String(from), licence: String(licence), data: encode(data) };
}

export const seconds = t => t.data.length * 3 / 8 / t.rate / (t.stereo ? 2 : 1);
/** In words, for whoever has no use for the numbers. */
export const said = s => s.samples ? { ...s, samples: Object.fromEntries(Object.entries(s.samples).map(([n, all]) => [n, all.map(t => `"${t.from}", ${t.licence}, ${seconds(t).toFixed(2)} s${t.stereo ? ' in stereo' : ''}${t.note ? `, at ${t.note} semitones` : ''}${t.bpm ? `, ${t.bpm} BPM` : ''}`)])) } : s;

/** A long recording as a sound of its own, for a track of a song: it goes on for as long as its note, and as fast as the song.
 *  `first`: where its first beat lies, in seconds. `way`: voice, drums or music. */
export function recordingOf(a, { name, bpm, first = 0, way = 'voice', from = name, licence = 'only on this computer' }) {
  const long = a.left.length / a.rate;
  if (long > 600) throw new Error('it is longer than ten minutes: cut it first');
  if (!(bpm >= 20 && bpm <= 400)) throw new Error('how fast it goes has to be said: 20 to 400 beats a minute');
  // Over five minutes both sides are too much: then one for both.
  const take = takeOf(a, { from, licence, start: 0, longest: 1e4, ...(long > 299 && { wide: false }) });
  return {
    name: String(name).slice(0, 60), about: `A recording, ${Math.floor(long / 60)}:${String(Math.floor(long % 60)).padStart(2, '0')} long, at ${+(+bpm).toFixed(2)} BPM. It follows the tempo of the song it is in.`, tags: ['recordings'],
    knobs: { loops: 'yes', '1.kind': 'sample', '1.level': 0, '1.attack': 0.003, '1.sustain': 1, '1.release': 0.02, '1.from': +Math.max(0, first).toFixed(4), '1.way': way }, samples: { 1: [{ ...take, bpm: +(+bpm).toFixed(3) }] },
  };
}
/** What a page needs to know of a recording, or null if the sound is none: how fast, how long, where it begins. */
export function recorded(sound) {
  const t = sound?.samples?.[1]?.[0];
  return t?.bpm && sound.knobs.loops === 'yes' ? { bpm: t.bpm, from: sound.knobs['1.from'] ?? 0, way: sound.knobs['1.way'] ?? 'voice' } : null;
}
/** How loud it is, eight times a second, a digit each: to be drawn. */
export function waveOf(sound) {
  const t = sound.samples?.[1]?.[0]; if (!t?.bpm || !t.data) return '';
  const many = t.stereo ? 2 : 1, every = Math.floor(t.rate / 8) * many, peaks = [];
  // Every eighth number or so says enough. Four letters hold three bytes.
  const byte = i => { const at = Math.floor(i / 3) * 4, n = LETTERS_AT[t.data.charCodeAt(at)] << 18 | LETTERS_AT[t.data.charCodeAt(at + 1)] << 12 | LETTERS_AT[t.data.charCodeAt(at + 2)] << 6 | LETTERS_AT[t.data.charCodeAt(at + 3)]; return n >> (16 - 8 * (i % 3)) & 255; };
  const all = Math.floor(t.data.length * 3 / 8);
  for (let i = 0; i < all; i += every) { let m = 0; for (let j = i; j < Math.min(all, i + every); j += 13) { const v = byte(j * 2 + 1); m = Math.max(m, v > 127 ? 256 - v : v); } peaks.push(m); }
  const top = Math.max(1, ...peaks); return peaks.map(p => Math.round(p / top * 9)).join('');
}
