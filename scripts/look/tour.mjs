// node tour.mjs <live url> <new url> <spots.json> <out dir>
// Goes round the same spots in both builds, in a real browser: live, new, new, live, so that
// a machine warming up favours neither. Writes a picture of each spot, and speed.txt.
// Its last line is SPEED OK or TOO SLOW. `scripts/mt speed` and `check` run it.
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [live, fresh, spotsFile, out] = process.argv.slice(2);
// The limit: 60 frames a second, averaged over the spots; and no spot may lose more than
// SLIP ms against live, unless it is within the limit all the same. While live itself is over
// the limit, a new build may not be slower than live, give or take what cannot be measured.
const LIMIT = +(process.env.LIMIT_MS ?? 16.7), SLIP = +(process.env.SLIP_MS ?? 2), NOISE = 0.5;
const spots = JSON.parse(readFileSync(spotsFile));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// What the game says when it cannot draw something. The walks draw nothing, so this is where a
// broken shader has to be noticed: the thing is only missing from the picture, and no test fails.
const BROKEN = /failed to process|failed to (create|compile|link)|pipeline.*(error|invalid)|validation error|panicked at/i;

async function round(base, pictures) {
  const profile = mkdtempSync(join(tmpdir(), 'mt-tour-'));
  const port = 9500 + Math.floor(Math.random() * 400);
  const browser = spawn('chromium', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`,
    '--window-size=1280,720', '--use-angle=vulkan', '--ignore-gpu-blocklist', ...(process.env.FLAGS?.split(' ') ?? []), '--disable-gpu-vsync', '--disable-frame-rate-limit',
    'about:blank'], { stdio: 'ignore' });
  try {
    let page;
    for (let i = 0; i < 80 && !page; i++) {
      await sleep(250);
      page = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).then((l) => l.find((t) => t.type === 'page')).catch(() => null);
    }
    if (!page) throw new Error('the browser did not start');
    const ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((r) => { ws.onopen = r; });
    let id = 0;
    const waiting = {};
    const broken = new Set();
    const heard = (text) => { if (text && BROKEN.test(text)) broken.add(text.replace(/%c|color: [^;]*;?/g, '').trim().slice(0, 600)); };
    ws.onmessage = ({ data }) => {
      const m = JSON.parse(data);
      if (m.id) waiting[m.id]?.(m.result);
      else if (m.method === 'Runtime.consoleAPICalled') heard(m.params.args.map((a) => a.value ?? a.description ?? '').join(' '));
      else if (m.method === 'Runtime.exceptionThrown') heard(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
      else if (m.method === 'Log.entryAdded') heard(m.params.entry.text);
    };
    const send = (method, params = {}) => new Promise((r) => { waiting[++id] = r; ws.send(JSON.stringify({ id, method, params })); });
    const run = async (expression) => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }))?.result?.value;
    const say = (o) => run(`import('./mindtide.js').then((g) => g.mindtide_send(${JSON.stringify(JSON.stringify(o))}))`);
    await send('Page.enable'); await send('Runtime.enable'); await send('Log.enable');
    // CARD: what the graphics card's name must contain, so that software drawing is never timed.
    const card = await run(`(() => { const g = document.createElement('canvas').getContext('webgl2'); const e = g?.getExtension('WEBGL_debug_renderer_info'); return e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'no WebGL2'; })()`);
    if (!String(card).includes(process.env.CARD ?? 'NVIDIA')) throw new Error(`wrong graphics card: ${card}`);
    console.log('card:', card);
    await send('Page.navigate', { url: `${base}?area=twinmoon_cove&hour=17&sharp=1&ease=0` });
    const began = Date.now();
    while ((await run(`document.getElementById('loader')?.dataset.hidden`)) !== '1') {
      if (Date.now() - began > 90000) throw new Error(`${base} did not finish loading`);
      await sleep(200);
    }
    await sleep(1500);
    await run(`document.querySelectorAll('body *').forEach((e) => { if (!e.contains(document.getElementById('mindtide-canvas'))) e.style.visibility = 'hidden'; })`);
    const times = {};
    for (const s of spots) {
      await say({ type: 'teleport', pos: s.pos, target: s.target });
      await say({ type: 'ease', level: 0 });
      await run(`document.getElementById('stage').style.setProperty('--sharp', 1)`);
      await sleep(1500);
      times[s.name] = await run(`new Promise((d) => { let n = 0; const a = performance.now(); const k = () => { const t = performance.now() - a; if (t > 1500) d(t / n); else { n++; requestAnimationFrame(k); } }; k(); })`);
      if (!(times[s.name] > 0)) throw new Error(`no speed at ${s.name}`);
      if (pictures) {
        const { data } = await send('Page.captureScreenshot', { format: 'png' });
        writeFileSync(join(pictures, `${s.name}.png`), Buffer.from(data, 'base64'));
      }
    }
    if (broken.size) throw new Error(`${base} could not draw everything:\n${[...broken].join('\n')}`);
    return times;
  } finally {
    browser.kill(); await sleep(500);
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  }
}

try {
  for (const d of ['live', 'new']) mkdirSync(join(out, d), { recursive: true });
  const l1 = await round(live, join(out, 'live')), n1 = await round(fresh, join(out, 'new'));
  const n2 = await round(fresh), l2 = await round(live);
  const mean = (list) => list.reduce((a, b) => a + b, 0) / list.length;
  const lines = ['spot          live ms   new ms   change'], slow = [], a = [], b = [];
  let noise = 0;
  for (const { name } of spots) {
    const was = mean([l1[name], l2[name]]), is = mean([n1[name], n2[name]]);
    a.push(was); b.push(is); noise = Math.max(noise, Math.abs(l1[name] - l2[name]));
    const bad = is > LIMIT && is - was > SLIP;
    if (bad) slow.push(name);
    lines.push(`${name.padEnd(12)} ${was.toFixed(1).padStart(8)} ${is.toFixed(1).padStart(8)} ${((is - was > 0 ? '+' : '') + (is - was).toFixed(1)).padStart(8)}${bad ? '  too slow' : ''}`);
  }
  lines.push(`${'average'.padEnd(12)} ${mean(a).toFixed(1).padStart(8)} ${mean(b).toFixed(1).padStart(8)}   (${(1000 / mean(a)).toFixed(0)} and ${(1000 / mean(b)).toFixed(0)} frames a second)`);
  lines.push(`live differed from itself by up to ${noise.toFixed(1)} ms between its two rounds`);
  const why = [];
  if (mean(b) > Math.max(LIMIT, mean(a) + NOISE)) why.push(`the average is over ${LIMIT} ms${mean(a) > LIMIT ? ' and slower than live, which is over it too' : ''}`);
  if (slow.length) why.push(`more than ${SLIP} ms lost at ${slow.join(', ')}`);
  lines.push(why.length ? `TOO SLOW: ${why.join('; ')}` : 'SPEED OK');
  writeFileSync(join(out, 'speed.txt'), lines.join('\n') + '\n');
  console.log(lines.join('\n'));
  process.exit(0);
} catch (err) { console.log(`FAIL  the tour: ${err.message}`); process.exit(1); }
