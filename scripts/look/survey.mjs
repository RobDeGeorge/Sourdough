// node survey.mjs <base url> <area> <speed> <high>: the measuring flight in the real browser (src/world/survey.rs)
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os'; import { join } from 'node:path';
const [base, area, speed, high] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const profile = mkdtempSync(join(tmpdir(), 'mt-')); const port = 9500 + Math.floor(Math.random() * 400);
const b = spawn('chromium', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--window-size=1280,720', '--use-angle=vulkan', '--ignore-gpu-blocklist', '--disable-gpu-vsync', '--disable-frame-rate-limit', 'about:blank'], { stdio: 'ignore' });
let page; for (let i = 0; i < 60 && !page; i++) { await sleep(250); page = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).then((l) => l.find((t) => t.type === 'page')).catch(() => null); }
const ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => { ws.onopen = r; });
let id = 0, said; const w = {}, last = [];
ws.onmessage = ({ data }) => { const m = JSON.parse(data); if (m.id) return w[m.id]?.(m.result);
  if (m.method === 'Runtime.consoleAPICalled') { const t = m.params.args.map((a) => a.value ?? a.description ?? '').join(' '); const f = t.match(/SURVEY[^\n]*/); if (f) said = f[0]; else { last.push(t.slice(0, 300)); if (/panicked/.test(t)) said = t.slice(0, 600); } }
  if (m.method === 'Runtime.exceptionThrown') { const e = m.params.exceptionDetails; said = 'FAILED ' + (e.exception?.description ?? e.text).slice(0, 600); }
  if (m.method === 'Inspector.targetCrashed') said = 'FAILED the page itself crashed'; };
const send = (method, params = {}) => new Promise((r) => { w[++id] = r; ws.send(JSON.stringify({ id, method, params })); });
await send('Runtime.enable'); await send('Page.enable'); await send('Inspector.enable');
if (process.env.SLOW) await send('Emulation.setCPUThrottlingRate', { rate: +process.env.SLOW });
// Full sharpness, held: the page would otherwise draw less when frames run late.
await send('Page.navigate', { url: `${base}?area=${area}&sharp=1&survey=${speed}&high=${high}` });
for (let i = 0; i < 480 && !said; i++) await sleep(250);
// What the page gave up by itself, if anything: both versions must draw the same.
const pace = await Promise.race([send('Runtime.evaluate', { expression: 'JSON.stringify(window.mindtidePace)' }), sleep(3000)]);
console.log('browser ', (said ?? `FAILED no answer in two minutes; it last said: ${last.slice(-3).join(' | ')}`).replace(/ color: red.*/, ''), pace?.result?.value ?? '');
b.kill(); await sleep(400); rmSync(profile, { recursive: true, force: true }); process.exit(said?.startsWith('SURVEY') ? 0 : 1);
