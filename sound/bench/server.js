#!/usr/bin/env node
// The sound bench: the page with the knobs, and what agents reach over MCP, on one sound that both see. Nothing to install: Node 20 or newer.
//   node server.js [--port 8811] [--listen 127.0.0.1] [--data folder]
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { Bench, fileName } from './web/bench.js';
import { render } from './web/engine.js';
import { fromWav, toWav } from './web/wav.js';
import { match } from './web/match.js';
import { HERE, Store, core, dress } from './store.js';
import { answer, tools } from './tools.js';

/** Whether only this computer can reach that address. */
const alone = listen => listen === 'localhost' || listen === '::1' || /^127\./.test(listen);

export const PORT = 8811;
const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', wasm: 'application/wasm', json: 'application/json', svg: 'image/svg+xml', ttf: 'font/ttf' };

export function serve({ port = PORT, listen = '127.0.0.1', data = HERE } = {}) {
  const store = new Store(data), first = store.has('thruster') ? 'thruster' : store.list().find(s => !s.tags.includes('broken'))?.file;
  const bench = new Bench(core, first ? store.read(first) : { name: 'New sound', knobs: { '1.kind': 'tone' } }, first ?? null);
  const pages = new Set();
  const tell = o => { const line = `data: ${JSON.stringify(o)}\n\n`; for (const p of pages) p.write(line); };
  let by = null;
  bench.heard = () => tell({ type: 'state', by, state: bench.state() });
  const all = tools({ bench, store, tell, pages: () => pages.size, near: alone(listen) });
  const beat = setInterval(() => { for (const p of pages) p.write(': still here\n\n'); }, 20000);

  /** Only this page may talk to it: another site open in the same browser could try to. A name could be pointed here by anybody, a number cannot. */
  const ours = req => {
    const host = req.headers.host ?? '', name = host.replace(/:\d+$/, '').replace(/^\[|\]$/g, '');
    if (name !== 'localhost' && !net.isIP(name)) return false;
    // A picture or a script on a foreign page asks without an origin, but the browser says where it comes from. A link to the page itself may be followed.
    const from = req.headers['sec-fetch-site'] ?? 'none', link = req.method === 'GET' && req.headers['sec-fetch-mode'] === 'navigate' && req.headers['sec-fetch-dest'] === 'document' && req.url.split('?')[0] === '/';
    if (from !== 'none' && from !== 'same-origin' && !link) return false;
    return !req.headers.origin || req.headers.origin === `http://${host}`;
  };
  const body = (req, most = 1 << 21) => new Promise((yes, no) => {
    const parts = [];
    let n = 0;
    req.on('data', d => { n += d.length; if (n > most) { no(new Error('too large')); req.destroy(); } else parts.push(d); }).on('end', () => yes(Buffer.concat(parts))).on('error', no);
  });

  const server = http.createServer(async (req, res) => {
    const send = (code, v, type = 'application/json', more = {}) => { res.writeHead(code, { 'content-type': type, 'cache-control': 'no-cache', 'x-content-type-options': 'nosniff', ...more }); res.end(typeof v === 'string' || v instanceof Uint8Array ? v : JSON.stringify(v)); };
    try {
      if (!ours(req)) return send(403, { error: 'open the bench by its number or as localhost' });
      const url = new URL(req.url, 'http://bench'), at = url.pathname;
      if (at === '/mcp') {
        if (req.method !== 'POST') return send(405, { error: 'POST only' }, 'application/json', { allow: 'POST' });
        let m;
        try { m = JSON.parse(await body(req)); } catch { return send(400, { jsonrpc: '2.0', id: null, error: { code: -32700, message: 'no JSON' } }); }
        by = null;
        const a = await answer(all, m);
        return a ? send(200, a) : (res.writeHead(202), res.end());
      }
      if (req.method === 'GET') {
        if (at === '/api/events') {
          res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache', 'x-accel-buffering': 'no' });
          pages.add(res);
          res.on('close', () => pages.delete(res)).on('error', () => pages.delete(res));
          res.write(`data: ${JSON.stringify({ type: 'state', state: bench.state() })}\n\n`);
          return;
        }
        if (at === '/sounds.json') return send(200, store.all());
        if (at === '/api/sounds') return send(200, store.light());
        if (at.startsWith('/api/sound/')) return send(200, store.read(decodeURIComponent(at.slice(11))));
        if (at === '/songs.json') return send(200, store.songs());
        if (at === '/api/references') return send(200, store.referenceNames());
        if (at.startsWith('/api/reference/')) return send(200, toWav(store.reference(at.slice(15))), 'audio/wav');
        if (at === '/api/wav') return send(200, toWav(render(core, bench.sound, { inputs: JSON.parse(url.searchParams.get('inputs') ?? '{}') })), 'audio/wav', { 'content-disposition': `attachment; filename="${bench.file || fileName(bench.sound.name)}.wav"` });
        const file = path.join(HERE, 'web', at === '/' ? 'index.html' : path.normalize(decodeURIComponent(at)));
        if (!file.startsWith(path.join(HERE, 'web') + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) return send(404, { error: 'not here' });
        return send(200, fs.readFileSync(file), TYPES[path.extname(file).slice(1)] ?? 'application/octet-stream');
      }
      if (req.method !== 'POST') return send(405, { error: 'not that way' });
      if (at === '/api/reference') {
        const name = store.addReference(url.searchParams.get('name') || 'reference', await body(req, 1 << 26));
        tell({ type: 'references' });
        return send(200, { name });
      }
      if (at === '/api/recording') {
        const q = url.searchParams, n = k => q.get(k) == null ? undefined : +q.get(k), way = q.get('way') ?? undefined, file = q.get('file');
        if (file) store.changeRecording(file, { bpm: n('bpm'), first: n('first'), way });
        const made = file ?? store.addRecording(fromWav(await body(req, 1 << 28)), { name: q.get('name') || 'Recording', bpm: n('bpm'), first: n('first'), way });
        tell({ type: 'sounds' });
        return send(200, { file: made });
      }
      if (at !== '/api/do') return send(404, { error: 'not here' });
      const o = JSON.parse(await body(req)), who = 'You';
      by = String(o.page ?? '');
      try {
        if (o.act === 'open') bench.open(store.read(o.file), o.file, who);
        else if (o.act === 'new') bench.open(o.sound ?? { name: 'New sound', knobs: { '1.kind': 'tone' } }, null, who);
        else if (o.act === 'save') {
          const file = o.file ? fileName(o.file) : bench.file ?? fileName(bench.sound.name);
          if (store.has(file) && file !== bench.file && !o.over) return send(409, { error: `There is a sound “${file}” already.`, exists: file });
          store.write(file, bench.sound); bench.kept(file, who);
          tell({ type: 'sounds' });
        } else if (o.act === 'song') {
          const file = fileName(o.file || o.song.name);
          if (store.hasSong(file) && !o.over) return send(409, { error: `There is a song “${file}” already.`, exists: file });
          store.writeSong(file, o.song);
          tell({ type: 'songs' });
          return send(200, { file });
        } else if (o.act === 'tune') {
          const before = JSON.stringify(bench.sound);
          const r = await match(core, bench.sound, store.reference(o.reference), { seconds: Math.min(60, o.seconds ?? 20), told: p => { tell({ type: 'tuning', ...p }); return !req.destroyed || !res.destroyed; } });
          tell({ type: 'tuning', over: true });
          if (JSON.stringify(bench.sound) !== before) throw new Error('the sound was changed meanwhile, so nothing was turned');
          by = null;
          if (r.after > r.before) bench.knobs(r.knobs, who, `tuned to “${o.reference}”: ${r.before} → ${r.after}`);
          return send(200, { before: r.before, after: r.after, tries: r.tries });
        } else bench.act(o, who);
      } finally { by = null; }
      return send(200, { rev: bench.rev });
    } catch (e) { if (!res.headersSent) send(400, { error: e.message }); else res.end(); }
  });
  server.on('close', () => clearInterval(beat));
  const close = server.close.bind(server);
  server.close = done => { for (const p of pages) p.end(); return close(done); };
  return new Promise((yes, no) => server.once('error', no).listen(port, listen, () => yes({ server, bench, store, port: server.address().port, text: () => dress(bench.sound) })));
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fs.realpathSync(path.join(HERE, 'server.js'))) {
  const { values: v } = parseArgs({ options: { port: { type: 'string', default: String(PORT) }, listen: { type: 'string', default: '127.0.0.1' }, data: { type: 'string' } } });
  serve({ port: +v.port, listen: v.listen, data: v.data }).then(
    ({ port }) => console.log(`The sound bench is open: http://${v.listen === '0.0.0.0' ? 'localhost' : v.listen}:${port}/\nAgents reach it at /mcp, or by mcp.js.`),
    e => { console.error(e.code === 'EADDRINUSE' ? `Port ${v.port} is taken: the bench is probably open already, at http://localhost:${v.port}/` : e.message); process.exit(1); });
}
