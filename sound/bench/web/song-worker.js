// Works a song out beside the page, so that nothing on it stands still.
import { Core } from './engine.js';
import { perform } from './song.js';

onmessage = ({ data: { bytes, song, sounds, rate } }) => {
  try {
    for (const p of perform(new Core(new WebAssembly.Module(bytes)), song, sounds, rate)) postMessage(p, [p.left.buffer, p.right.buffer]);
    postMessage({ over: true });
  } catch (e) { postMessage({ wrong: e.message }); }
};
