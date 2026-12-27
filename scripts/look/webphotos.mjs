// node webphotos.mjs <base url> <views.json> <outdir> <area>: the photo set, in the real browser
// FLAGS: more for the browser (rhea needs --enable-features=Vulkan). CARD: what the graphics card's name must contain.
// Views are grouped by their "hour", with one page load for each. An hour in QUERY ("&hour=17") overrides them all.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os'; import { join } from 'node:path';
const [base, viewsFile, out, area] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// On the disk: /tmp is memory on kora. Broken off, it takes its browser and this folder along.
const DISK = '/home/kora/mindtide-work/.tmp';
const profile = mkdtempSync(join(process.env.TMPDIR ?? (existsSync(DISK) ? DISK : tmpdir()), 'mt-')); const port = 9500 + Math.floor(Math.random() * 400);
const b = spawn('chromium', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--window-size=1280,720', '--use-angle=vulkan', '--ignore-gpu-blocklist', '--disable-features=BackForwardCache', ...(process.env.FLAGS?.split(' ') ?? []), ...(process.env.UNCAPPED ? ['--disable-gpu-vsync', '--disable-frame-rate-limit'] : []), 'about:blank'], { stdio: 'ignore', detached: true });
// The whole group, and a moment: its helpers write a last file after the browser itself is gone.
const tidy = () => { try { process.kill(-b.pid, 'SIGKILL'); } catch {} Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 400); rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); };
for (const sign of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(sign, () => process.exit(143));
process.on('exit', tidy);
let page; for (let i = 0; i < 60 && !page; i++) { await sleep(250); page = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).then((l) => l.find((t) => t.type === 'page')).catch(() => null); }
const ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => { ws.onopen = r; });
let id = 0; const w = {}; const seen = new Set();
ws.onmessage = ({ data }) => { const m = JSON.parse(data); if (m.id) return w[m.id]?.(m.result);
  if (m.method === 'Runtime.exceptionThrown') { const t = m.params.exceptionDetails.exception?.description ?? ''; if (!t.includes('control flow')) console.log('EXC', t.slice(0, 1500)); }
  if (m.method === 'Runtime.consoleAPICalled') { const t = m.params.args.map((a) => a.value ?? a.description ?? '').join(' '); if (/WARN|ERROR|error/i.test(t) && !/lacks support/.test(t) && !seen.has(t.slice(0, 90))) { seen.add(t.slice(0, 90)); console.log('LOG', t.slice(0, 1500)); } } };
const send = (method, params = {}) => new Promise((r) => { w[++id] = r; ws.send(JSON.stringify({ id, method, params })); });
const run = async (e) => (await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }))?.result?.value;
await send('Runtime.enable'); await send('Page.enable');
const card = await run(`(() => { const g = document.createElement('canvas').getContext('webgl2'); const e = g?.getExtension('WEBGL_debug_renderer_info'); return e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'no WebGL2'; })()`);
console.log('card:', card); if (!String(card).includes(process.env.CARD ?? 'NVIDIA')) { console.log('FAIL  wrong graphics card'); b.kill(); process.exit(1); }
const query = process.env.QUERY ?? '', forced = /[?&]hour=/.test(query);
const groups = new Map();
for (const v of JSON.parse(readFileSync(viewsFile))) { const h = forced ? undefined : v.hour; if (!groups.has(h)) groups.set(h, []); groups.get(h).push(v); }
for (const [hour, views] of groups) {
await send('Page.navigate', { url: 'about:blank' });
const t0 = Date.now(); await send('Page.navigate', { url: `${base}?area=${area}${query}${hour === undefined ? '' : `&hour=${hour}`}` });
while ((await run(`document.getElementById('loader')?.dataset.hidden`)) !== '1' && Date.now() - t0 < 60000) await sleep(200);
if ((await run(`document.getElementById('loader')?.dataset.hidden`)) !== '1') { console.log('FAIL  did not finish loading'); b.kill(); process.exit(1); }
console.log(forced ? `${query}:` : `hour ${hour ?? 'not set'}:`, 'loaded in', ((Date.now() - t0) / 1000).toFixed(1), 's'); await sleep(1500); if (process.env.SLOW) await send("Emulation.setCPUThrottlingRate", { rate: +process.env.SLOW });
await run(`document.querySelectorAll('body *').forEach((e) => { if (!e.contains(document.getElementById('mindtide-canvas'))) e.style.visibility = 'hidden'; })`);
const speed = `new Promise((d) => { let n = 0; const a = performance.now(); const k = () => performance.now() - a > 1200 ? d((n / 1.2).toFixed(0)) : (n++, requestAnimationFrame(k)); k(); })`;
for (const v of views) {
  await run(`import('./mindtide.js').then((g) => g.mindtide_send('${JSON.stringify({ type: 'teleport', pos: v.pos, target: v.target })}'))`);
  await sleep(600); const fps = await run(speed);
  const { data } = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(join(out, `${v.name}.png`), Buffer.from(data, 'base64')); console.log(v.name, fps, 'fps');
}
}
process.exit(0);
