// Works out what the page shows of a sound: heavy, so it is done beside the page (look-worker.js) and nothing on it stands still.
import { render } from './engine.js';
import { compare, measure, mono, picture } from './measure.js';

const bare = ({ edge, ...p }) => p;
/** `ref` is a recording to compare with, or nothing. */
export function work(core, { sound, inputs, held }, ref) {
  const whole = render(core, sound, { inputs, held, longest: 8 }), seen = measure(whole), { rate } = whole;
  const long = Math.max(0.25, Math.min(whole.left.length / rate, seen.begins + seen.seconds * 1.15)), n = Math.floor(long * rate), peaks = new Float32Array(2000);
  for (let i = 0; i < n; i++) { const at = Math.floor(i / n * 2000); peaks[at] = Math.max(peaks[at], Math.abs(whole.left[i] ?? 0)); }
  // Only what is shown: functions, for one, cannot be sent from a worker.
  const { seconds, peak_db, pitch } = seen, near = ref && compare(whole, ref);
  return { long, seen: { seconds, peak_db, pitch }, peaks, p: bare(picture(mono(whole).subarray(0, Math.ceil(long * rate)), rate, { strips: 110, hop: Math.max(0.003, long / 420), size: 2048 })), near: near && { score: near.score, say: near.say } };
}
export function portraitOf(ref) {
  const x = mono(ref), long = Math.min(4, x.length / ref.rate);
  return { long, p: bare(picture(x.subarray(0, Math.ceil(long * ref.rate)), ref.rate, { strips: 60, hop: Math.max(0.004, long / 300), size: 1024 })) };
}
