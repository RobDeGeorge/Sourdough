import { Core } from './engine.js';
import { portraitOf, work } from './look.js';

let core, ref = null;
onmessage = ({ data }) => {
  try {
    if (data.bytes) { core = new Core(new WebAssembly.Module(data.bytes)); return; }
    if ('ref' in data) { ref = data.ref; postMessage({ portrait: portraitOf(ref) }); return; }
    const o = work(core, data, ref);
    postMessage(o, [o.p.levels.buffer, o.peaks.buffer]);
  } catch (e) { postMessage({ wrong: e.message }); }
};
