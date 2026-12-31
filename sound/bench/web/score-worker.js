// Plays the score that is being written: worked out here, a quarter of a second ahead, and handed straight to the audio thread (tape.js).
import { Core } from './engine.js';
import { Band } from './song.js';

const PIECE = 2048, AHEAD = 6;
let band, tape, sounds = {}, song = null, round = null, turn = 0, ahead = 0, plays = false;
function fill() {
  while (plays && ahead < AHEAD) {
    if (band.over) { plays = false; tape.postMessage({ turn, end: true }); return; }
    const p = band.render(PIECE);
    ahead++;
    tape.postMessage({ turn, ...p, per: band.step * band.rate, round }, [p.left.buffer, p.right.buffer]);
  }
}
const load = () => { if (song) band.load(song, sounds); };
onmessage = ({ data: m }) => {
  try {
    if (m.bytes) {
      band = new Band(new Core(new WebAssembly.Module(m.bytes)), m.rate); tape = m.tape;
      tape.onmessage = ({ data }) => { if (data === turn) { ahead--; fill(); } };
    }
    if (m.sounds) sounds = { ...sounds, ...m.sounds };
    if ('round' in m) { round = m.round; band.round(...(round ?? [null])); }
    if ('click' in m) band.click = m.click;
    if (m.quiet) band.quiet = new Set(m.quiet);
    if (m.song) song = m.song;
    if (m.song || m.sounds) load();
    if (m.moods) for (const [name, v] of Object.entries(m.moods)) band.mood(name, v);
    if ('play' in m) { turn = m.turn; ahead = 0; band.hush(); band.seek(m.play); plays = true; }
    if (m.stop) { turn = m.turn; plays = false; }
    fill();
  } catch (e) { plays = false; postMessage({ wrong: e.message }); }
};
