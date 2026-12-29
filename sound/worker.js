// Runs the sound engine away from the picture, so drawing can never make the sound stutter.
// As a worker it answers messages. Without workers, the page calls SoundCore on its own thread.
(function (root) {
  'use strict';
  function SoundCore(reply, lab, getModels) {
    const { SoundEngine, PROPS, wav, loadModels, prepare } = lab; let e = null, load = null;
    const boot = () => load ||= (async () => { try { await loadModels(await getModels()); prepare(44100); return true; } catch (x) { return false; } })();
    const file = (L, R) => new Blob([wav(L, R, 44100)], { type: 'audio/wav' });
    return async m => {
      if (m.do === 'start') { const ok = await boot(); e = new SoundEngine({ sampleRate: m.rate }); e.paused = !!m.paused; e.load(m.state); reply({ ready: true, ok }); }
      else if (m.do === 'state') { if (e) { e.load(m.state); e.paused = !!m.paused; } }
      else if (m.do === 'hit') { if (e) e.trigger(m.id); }
      else if (m.do === 'prop') { if (e) e.prop(m.id, m.force); }
      else if (m.do === 'render') { const L = new Float32Array(m.n), R = new Float32Array(m.n), t0 = e.time; e.render(L, R); const w = e.watch(); for (const c of w.cues) c.t = (c.t - t0) / e.sampleRate; reply({ L, R, ...w }, [L.buffer, R.buffer]); }
      else if (m.do === 'save-prop') {
        await boot(); const p = new SoundEngine({ sampleRate: 44100 }), n = 44100 * 7, L = new Float32Array(n), R = new Float32Array(n); p.air = 0; p.setSpace(m.space); p.prop(m.id, m.force); p.render(L, R);
        let k = n - 1; while (k > 4410 && Math.abs(L[k]) + Math.abs(R[k]) < .0006) k--; k = Math.min(n, k + 2205); reply({ file: file(L.subarray(0, k), R.subarray(0, k)) });
      } else if (m.do === 'save') {
        await boot(); const p = new SoundEngine({ sampleRate: 44100 }); p.load(m.state); p.render(new Float32Array(132300), new Float32Array(132300));
        const n = m.sec * 44100, L = new Float32Array(n), R = new Float32Array(n), F = 2205;
        for (let i = 0; i < n; i += 11025) { p.render(L.subarray(i, i + 11025), R.subarray(i, i + 11025)); p.cues = []; if (i % 44100 === 0) { reply({ done: i / n }); await new Promise(r => setTimeout(r)); } }
        for (let i = 0; i < F; i++) { L[i] *= i / F; R[i] *= i / F; L[n - 1 - i] *= i / F; R[n - 1 - i] *= i / F; } reply({ file: file(L, R) });
      }
    };
  }
  if (typeof document === 'undefined') { importScripts('engine.js'); const run = SoundCore((m, t) => root.postMessage(m, t || []), root.SoundLab, () => { importScripts('models.js'); const m = root.SOUND_MODELS; root.SOUND_MODELS = null; return m; }); root.onmessage = ev => run(ev.data); root.postMessage({ alive: true }); }
  else root.SoundCore = SoundCore;
})(self);
