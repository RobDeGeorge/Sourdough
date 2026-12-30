#!/usr/bin/env node
// The sound bench for an agent that speaks MCP over stdin and stdout, such as Claude Code. It joins the bench that is open, so that
// agent and owner have the same sound before them; if none is open it opens one, for as long as the agent is there.
import readline from 'node:readline';
import { PORT, serve } from './server.js';

const port = +(process.env.SOUND_BENCH_PORT ?? PORT), at = `http://127.0.0.1:${port}/mcp`;
const post = line => fetch(at, { method: 'POST', body: line, headers: { 'content-type': 'application/json' } });
let mine = null;

async function pass(line) {
  try { return await post(line); }
  catch {
    // Nobody there, or whoever opened it has gone. Of two that try at once, one wins and the other joins it.
    mine = await serve({ port }).then(s => { console.error(`sound bench: http://localhost:${port}/`); return s; }, e => { if (e.code !== 'EADDRINUSE') throw e; });
    return post(line);
  }
}

let last = Promise.resolve(), open = 0, over = false;
const end = () => { if (over && !open) { mine?.server.close(); mine?.server.closeAllConnections(); process.exit(0); } };
readline.createInterface({ input: process.stdin }).on('line', line => {
  if (!line.trim()) return;
  open++;
  // One after another: what is asked first is done first.
  last = last.then(async () => {
    try {
      const r = await pass(line);
      if (r.status !== 202) process.stdout.write((await r.text()).trim() + '\n');
    } catch (e) {
      let id = null;
      try { id = JSON.parse(line).id ?? null; } catch { /* not JSON: no number to answer to */ }
      if (id !== null) process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, error: { code: -32603, message: `the bench does not answer: ${e.message}` } }) + '\n');
    }
    open--; end();
  });
}).on('close', () => { over = true; end(); });
