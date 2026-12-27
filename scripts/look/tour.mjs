// node tour.mjs <live url> <new url> <spots.json> <out dir>
// Goes round the same spots in both builds, in a real browser: live, new, new, live, so that
// a machine warming up favours neither. Do the two halves disagree by more than is to be judged,
// it goes round again, up to four times in each build. Writes a picture of each spot, and speed.txt.
// Its last line is SPEED OK or TOO SLOW. `scripts/mt speed` and `check` run it.
//
// node tour.mjs --mean <first speed.txt> <second speed.txt> <out file>
// Two measurements of the same build: both tables, and the verdict from the mean of the two.
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const MEAN = process.argv[2] === '--mean';
const [live, fresh, spotsFile, out] = process.argv.slice(2);
// The limit: 60 frames a second, averaged over the spots; and no spot may lose more than
// SLIP ms against live, unless it is within the limit all the same. While live itself is over
// the limit, a new build may not be slower than live, give or take what cannot be measured.
const LIMIT = +(process.env.LIMIT_MS ?? 16.7), SLIP = +(process.env.SLIP_MS ?? 2), NOISE = 0.5;
const mean = (list) => list.reduce((a, b) => a + b, 0) / list.length;
// Of two it is the mean. Of more, one disturbed round does not count: a slow one of live's would flatter the new build.
const middle = (list) => { const l = [...list].sort((a, b) => a - b), n = l.length; return mean(l.slice(Math.ceil(n / 2) - 1, Math.floor(n / 2) + 1)); };
// rows: spot, live, new, in ms. The same rule for one measurement and for the mean of two.
function judge(rows, noise) {
  const lines = ['spot          live ms   new ms   change'], slow = [];
  for (const [name, was, is] of rows) {
    const bad = is > LIMIT && is - was > SLIP;
    if (bad) slow.push(name);
    lines.push(`${name.padEnd(12)} ${was.toFixed(1).padStart(8)} ${is.toFixed(1).padStart(8)} ${((is - was > 0 ? '+' : '') + (is - was).toFixed(1)).padStart(8)}${bad ? '  too slow' : ''}`);
  }
  const a = mean(rows.map((r) => r[1])), b = mean(rows.map((r) => r[2]));
  lines.push(`${'average'.padEnd(12)} ${a.toFixed(1).padStart(8)} ${b.toFixed(1).padStart(8)} ${((b - a > 0 ? '+' : '') + (b - a).toFixed(2)).padStart(8)}   (${(1000 / a).toFixed(0)} and ${(1000 / b).toFixed(0)} frames a second)`);
  lines.push(noise);
  const why = [];
  if (b > Math.max(LIMIT, a + NOISE)) why.push(`the average is over ${LIMIT} ms${a > LIMIT ? ' and slower than live, which is over it too' : ''}`);
  if (slow.length) why.push(`more than ${SLIP} ms lost at ${slow.join(', ')}`);
  lines.push(why.length ? `TOO SLOW: ${why.join('; ')}` : 'SPEED OK');
  return lines;
}
if (MEAN) {
  const [one, two, to] = process.argv.slice(3), texts = [one, two].map((f) => readFileSync(f, 'utf8').trimEnd());
  const tables = texts.map((t) => new Map([...t.matchAll(/^(\S+) +([\d.]+) +([\d.]+) +[+-][\d.]+(?:  too slow)?$/gm)].map((m) => [m[1], [+m[2], +m[3]]])));
  const names = [...tables[0].keys()];
  if (!names.length || names.length !== tables[1].size || names.some((n) => !tables[1].has(n))) { console.log('FAIL  the two tables are not of the same spots'); process.exit(1); }
  const rows = names.map((n) => [n, mean(tables.map((t) => t.get(n)[0])), mean(tables.map((t) => t.get(n)[1]))]);
  // The two verdicts stand behind a mark, so that only the last line counts as one.
  const lines = texts.flatMap((t, i) => [`measurement ${i + 1} of 2:`, ...t.split('\n').map((l) => `  ${i + 1}| ${l}`)]);
  lines.push('the mean of both, which is what counts:', ...judge(rows, 'measured twice; a third time is refused'));
  writeFileSync(to, lines.join('\n') + '\n'); console.log(lines.join('\n')); process.exit(0);
}
const spots = JSON.parse(readFileSync(spotsFile));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// What the game says when it cannot draw something. The walks draw nothing, so this is where a
// broken shader has to be noticed: the thing is only missing from the picture, and no test fails.
const BROKEN = /failed to process|failed to (create|compile|link)|pipeline.*(error|invalid)|validation error|panicked at/i;

// SEE=1: afterwards also a few places the spots do not show and that shaders have broken before. Not measured, and
// not beside live (the sea bed must be 1.6 m below the eye, or it lifts one up): whoever reviews looks at them. They stand in for the browser test when only looks have changed.
const PLACES = [
  { name: 'ship-seat', hour: 17, pos: [-6.9, 2.8, 1.65], target: [-9.5, 2.4, 2.5], aboard: true },
  { name: 'dock-night', hour: 23, pos: [-2, 2.7, -13.5], target: [9, 10.2, 9] },
  // Flying is held half a metre above the sea, so this one swims. A swimmer rises: set down anew just before the picture.
  { name: 'under-water', hour: 12, pos: [3, -1.9, -26], target: [5, -2.6, -16], swims: true },
];

// Every picture's own time, for scripts/look/late.py: a mean hides the late ones.
const frames = { live: [], new: [] };
async function round(base, pictures, see) {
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
    const overlays = (how) => run(`document.querySelectorAll('body *').forEach((e) => { if (!e.contains(document.getElementById('mindtide-canvas'))) e.style.visibility = '${how}'; })`);
    await overlays('hidden');
    const times = {}, each = {};
    for (const s of spots) {
      await say({ type: 'teleport', pos: s.pos, target: s.target });
      await say({ type: 'ease', level: 0 });
      await run(`document.getElementById('stage').style.setProperty('--sharp', 1)`);
      await sleep(1500);
      const seen = await run(`new Promise((d) => { let n = 0; const all = []; const a = performance.now(); const k = () => { const t = performance.now() - a; all.push(t); if (t > 1500) d({ mean: t / n, each: all.slice(1).map((v, i) => +(v - all[i]).toFixed(2)) }); else { n++; requestAnimationFrame(k); } }; k(); })`);
      times[s.name] = seen?.mean; each[s.name] = seen?.each;
      if (!(times[s.name] > 0)) throw new Error(`no speed at ${s.name}`);
      if (pictures) {
        const { data } = await send('Page.captureScreenshot', { format: 'png' });
        writeFileSync(join(pictures, `${s.name}.png`), Buffer.from(data, 'base64'));
      }
    }
    if (see) {
      // From the seat last, for one has to climb out again.
      for (const p of [...PLACES].sort((a, b) => !!a.aboard - !!b.aboard)) {
        await say({ type: 'clock', hour: p.hour, minutes: 0, day: 0 });
        const go = () => say({ type: 'teleport', pos: p.pos, target: p.target, walk: !!(p.aboard || p.swims) });
        await go();
        await sleep(p.aboard ? 2500 : 4000); // the surfaces are told the hour by turns
        if (p.swims) { await go(); await sleep(600); }
        if (p.aboard) {
          const hint = () => run(`document.getElementById('hands-hint').textContent`);
          await overlays(''); // a click on the page as it is hands the keys to the game
          await send('Page.bringToFront');
          for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x: 640, y: 360, button: 'left', clickCount: 1 });
          await sleep(1000);
          const e = { code: 'KeyE', key: 'e' };
          await send('Input.dispatchKeyEvent', { type: 'keyDown', ...e }); await sleep(80); await send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
          await sleep(4500);
          if (!String(await hint()).includes('Take off')) throw new Error(`E did not climb into the ship: ${await hint()}`);
          await overlays('hidden');
          await sleep(300);
        }
        const { data } = await send('Page.captureScreenshot', { format: 'png' });
        writeFileSync(join(see, `${p.name}.png`), Buffer.from(data, 'base64'));
      }
    }
    if (broken.size) throw new Error(`${base} could not draw everything:\n${[...broken].join('\n')}`);
    frames[base === live ? 'live' : 'new'].push(each);
    return times;
  } finally {
    browser.kill(); await sleep(500);
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  }
}

try {
  for (const d of ['live', 'new']) mkdirSync(join(out, d), { recursive: true });
  const was = [await round(live, join(out, 'live'))], is = [await round(fresh, join(out, 'new'))];
  if (process.env.SEE) mkdirSync(join(out, 'see'), { recursive: true });
  is.push(await round(fresh, null, process.env.SEE && join(out, 'see'))); was.push(await round(live));
  // How much slower the new build is on average, by each pair of rounds. Whether to go on hangs on how
  // far the pairs lie apart and never on what they say: else it would measure until the answer pleased.
  const all = (times) => mean(spots.map(({ name }) => times[name]));
  const apart = () => { const d = was.map((t, i) => all(is[i]) - all(t)), m = mean(d); return 2 * Math.sqrt(mean(d.map((v) => (v - m) ** 2)) / (d.length - 1)); };
  while (apart() > NOISE && was.length < 4) {
    console.log(`the rounds lie too far apart to judge ${NOISE} ms (give or take ${apart().toFixed(2)}): once more round both`);
    if (was.length % 2) { is.push(await round(fresh)); was.push(await round(live)); } else { was.push(await round(live)); is.push(await round(fresh)); }
  }
  // Two pairs that happen to agree prove little: it said 0.08 to 0.41 for the same kind of run. Over the seven checks
  // of 26 December one pair is off by 0.15 on average, so no result is called surer than that allows.
  const sure = Math.max(apart(), 0.36 / Math.sqrt(was.length));
  let noise = 0;
  for (const { name } of spots) { const t = was.map((l) => l[name]); noise = Math.max(noise, Math.max(...t) - Math.min(...t)); }
  const lines = judge(spots.map(({ name }) => [name, middle(was.map((t) => t[name])), middle(is.map((t) => t[name]))]),
    `${was.length} rounds of each; the average is sure to about ${sure.toFixed(2)} ms${apart() > NOISE ? ', too little to judge by: something disturbed it, and the middle rounds count' : ''}; live differed from itself by up to ${noise.toFixed(1)} ms at one spot`);
  writeFileSync(join(out, 'speed.txt'), lines.join('\n') + '\n');
  writeFileSync(join(out, 'frames.json'), JSON.stringify(frames));
  console.log(lines.join('\n'));
  process.exit(0);
} catch (err) { console.log(`FAIL  the tour: ${err.message}`); process.exit(1); }
