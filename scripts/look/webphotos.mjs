// node webphotos.mjs <base url> <views.json> <outdir> <area>: the photo set, in the real browser
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os'; import { join } from 'node:path';
const [base, viewsFile, out, area] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const profile = mkdtempSync(join(tmpdir(), 'mt-')); const port = 9500 + Math.floor(Math.random() * 400);
const b = spawn('chromium', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--window-size=1280,720', '--use-angle=vulkan', '--ignore-gpu-blocklist', ...(process.env.UNCAPPED ? ['--disable-gpu-vsync', '--disable-frame-rate-limit'] : []), 'about:blank'], { stdio: 'ignore' });
let page; for (let i = 0; i < 60 && !page; i++) { await sleep(250); page = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).then((l) => l.find((t) => t.type === 'page')).catch(() => null); }
const ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => { ws.onopen = r; });
let id = 0; const w = {}; const seen = new Set();
ws.onmessage = ({ data }) => { const m = JSON.parse(data); if (m.id) return w[m.id]?.(m.result);
  if (m.method === 'Runtime.exceptionThrown') { const t = m.params.exceptionDetails.exception?.description ?? ''; if (!t.includes('control flow')) console.log('EXC', t.slice(0, 1500)); }
  if (m.method === 'Runtime.consoleAPICalled') { const t = m.params.args.map((a) => a.value ?? a.description ?? '').join(' '); if (/WARN|ERROR|error/i.test(t) && !/lacks support/.test(t) && !seen.has(t.slice(0, 90))) { seen.add(t.slice(0, 90)); console.log('LOG', t.slice(0, 1500)); } } };
const send = (method, params = {}) => new Promise((r) => { w[++id] = r; ws.send(JSON.stringify({ id, method, params })); });
const run = async (e) => (await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }))?.result?.value;
await send('Runtime.enable'); await send('Page.enable');
const t0 = Date.now(); await send('Page.navigate', { url: `${base}?area=${area}${process.env.QUERY ?? ""}` });
while ((await run(`document.getElementById('loader')?.dataset.hidden`)) !== '1' && Date.now() - t0 < 60000) await sleep(200);
console.log('loaded in', ((Date.now() - t0) / 1000).toFixed(1), 's'); await sleep(1500); if (process.env.SLOW) await send("Emulation.setCPUThrottlingRate", { rate: +process.env.SLOW });
await run(`document.querySelectorAll('body *').forEach((e) => { if (!e.contains(document.getElementById('mindtide-canvas'))) e.style.visibility = 'hidden'; })`);
const speed = `new Promise((d) => { let n = 0; const a = performance.now(); const k = () => performance.now() - a > 1200 ? d((n / 1.2).toFixed(0)) : (n++, requestAnimationFrame(k)); k(); })`;
for (const v of JSON.parse(readFileSync(viewsFile))) {
  await run(`import('./mindtide.js').then((g) => g.mindtide_send('${JSON.stringify({ type: 'teleport', pos: v.pos, target: v.target })}'))`);
  await sleep(600); const fps = await run(speed);
  const { data } = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(join(out, `${v.name}.png`), Buffer.from(data, 'base64')); console.log(v.name, fps, 'fps');
}
b.kill(); await sleep(400); rmSync(profile, { recursive: true, force: true }); process.exit(0);
