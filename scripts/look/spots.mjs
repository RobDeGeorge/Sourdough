// node spots.mjs <url> <spots.json> [folder for pictures]: tour.mjs once round, with every frame counted.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const [url, spotsFile, pics] = process.argv.slice(2);
const spots = JSON.parse(readFileSync(spotsFile));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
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
      const f = await run(`new Promise((d) => { const f = []; let last = performance.now(); const from = last; const k = () => { const now = performance.now(); f.push(now - last); last = now; if (now - from > 1500) d(f); else requestAnimationFrame(k); }; requestAnimationFrame(k); })`);
      f.sort((a, b) => a - b); const of = (l) => l.reduce((a, b) => a + b, 0) / l.length;
      times[s.name] = of(f);
      console.log('SPOT', s.name, of(f).toFixed(2), of(f.slice(-Math.max(1, Math.floor(f.length / 20)))).toFixed(2), f.at(-1).toFixed(2), f.length);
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

if (pics) mkdirSync(pics, { recursive: true });
try { const t = Object.values(await round(url, pics)); console.log('SPOT average', (t.reduce((a, b) => a + b, 0) / t.length).toFixed(2)); process.exit(0); }
catch (err) { console.log(`FAILED ${err.message}`); process.exit(1); }
