// Opens the browser build in a real browser, walks with real key presses, and
// checks what the game reports back. No dependencies: Chromium's own protocol.
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [url, shots] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const profile = mkdtempSync(join(tmpdir(), 'mindtide-web-'));
const port = 9500 + Math.floor(Math.random() * 400);
const browser = spawn('chromium', [
  '--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`,
  '--window-size=1280,720', '--use-angle=vulkan', '--ignore-gpu-blocklist', '--disable-features=BackForwardCache', 'about:blank',
], { stdio: 'ignore' });

let failed = 0;
const check = (name, ok, detail = '') => {
  console.log(`${ok ? 'ok  ' : 'FAIL'}  ${name}${detail ? `: ${detail}` : ''}`);
  if (!ok) failed++;
};

try {
  let page;
  for (let i = 0; i < 60 && !page; i++) {
    await sleep(250);
    page = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json())
      .then((l) => l.find((t) => t.type === 'page')).catch(() => null);
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => { ws.onopen = r; });
  let id = 0;
  const waiting = {};
  const problems = [];
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) return waiting[m.id]?.(m.result);
    if (m.method === 'Runtime.exceptionThrown') {
      const text = m.params.exceptionDetails.exception?.description ?? '';
      if (!text.includes('Using exceptions for control flow')) problems.push(text);
    }
    if (m.method === 'Runtime.consoleAPICalled') {
      const text = m.params.args.map((a) => a.value ?? a.description ?? '').join(' ');
      // Bevy lists the optional effects WebGL cannot do. We use none of them.
      const optional = /Plugin not loaded\. GPU lacks support/.test(text);
      if (!optional && (m.params.type === 'error' || /%c(WARN|ERROR)%c/.test(text))) problems.push(text);
    }
  };
  const send = (method, params = {}) => new Promise((r) => {
    waiting[++id] = r;
    ws.send(JSON.stringify({ id, method, params }));
  });
  const run = async (expression) =>
    (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }))?.result?.value;
  const picture = async (name) => {
    const { data } = await send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(join(shots, `${name}.png`), Buffer.from(data, 'base64'));
  };
  const key = async (code, ms) => {
    const k = { code, key: code.startsWith('Key') ? code.slice(3).toLowerCase() : code.replace('Digit', '') };
    await send('Input.dispatchKeyEvent', { type: 'keyDown', ...k });
    await sleep(ms);
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...k });
  };

  const patient = async (what) => { for (let i = 0; i < 30; i++) { if (await run(what)) return true; await sleep(200); } return false; };
  // How bright the picture is, read in the frame it was drawn.
  const brightness = `() => new Promise((done) => requestAnimationFrame(() => {
    const c = document.createElement('canvas'); c.width = c.height = 32; const x = c.getContext('2d');
    x.drawImage(document.getElementById('mindtide-canvas'), 0, 0, 32, 32);
    done(x.getImageData(0, 0, 32, 32).data.reduce((a, b, k) => a + (k % 4 < 3 ? b : 0), 0) / 3072); }))`;
  await send('Runtime.enable');
  await send('Page.enable');
  // Listen in on the game's reports without changing the page.
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `
    window.__seen = {};
    let real;
    Object.defineProperty(window, 'mindtideOnEvent', {
      get: () => real && ((json) => { const e = JSON.parse(json); window.__seen[e.type] = e; real(json); }),
      set: (f) => { real = f; },
    });` });
  const began = Date.now();
  await send('Page.navigate', { url });
  const seen = (type) => run(`JSON.stringify(window.__seen?.${type} ?? null)`).then((t) => JSON.parse(t ?? 'null'));
  while (!(await seen('hud')) && Date.now() - began < 60000) await sleep(200);
  check('the world loads', !!(await seen('ready')), `${((Date.now() - began) / 1000).toFixed(1)} s`);

  await sleep(1500);
  await send('Page.bringToFront');
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: 640, y: 360, button: 'left', clickCount: 1 });
  }
  await sleep(500);
  check('a click captures the mouse', await run(`document.pointerLockElement?.id === 'mindtide-canvas'`));
  await sleep(500);
  const start = (await seen('hud')).pos;
  await picture('1-arrival');
  await key('KeyW', 1500);
  await sleep(300);
  const after = await seen('hud');
  const walked = Math.hypot(after.pos[0] - start[0], after.pos[2] - start[2]);
  check('W walks forward', walked > 1.0, `${walked.toFixed(1)} m`);
  check('feet stay on the dock', after.grounded && Math.abs(after.pos[1] - start[1]) < 0.3, JSON.stringify([start, after.pos, after.grounded]));

  const loud = await run(`import('./sound.js').then(async (s) => { let most = 0; for (let i = 0; i < 20; i++) { most = Math.max(most, s.level()); await new Promise((d) => setTimeout(d, 60)); } return most; })`);
  check('the sea can be heard', loud > 0.003 && loud < 0.5, `level ${loud.toFixed(3)}`);
  // A fire due east is in the right ear facing north, and in the left facing south.
  const ears = JSON.parse(await run(`import('./sound.js').then((s) => s.sides()).then(JSON.stringify)`));
  check('sounds stay where they are when you turn', ears.north > 1.3 && ears.south < 0.77, `right over left ${ears.north.toFixed(2)}, turned round ${ears.south.toFixed(2)}`);

  const speed = await run(`new Promise((done) => {
    let frames = 0; const from = performance.now();
    const tick = () => performance.now() - from > 3000 ? done(frames / 3) : (frames++, requestAnimationFrame(tick));
    tick(); })`);
  check('it runs smoothly', speed > 40, `${speed.toFixed(0)} frames a second`);

  await run(`import('./mindtide.js').then((g) => g.mindtide_send(JSON.stringify(
    { type: 'teleport', pos: [9.6, 8.3, 10.6], target: [11.4, 7.9, 11.6] })))`);
  await sleep(1500);
  const porch = await seen('hud');
  check('notices Mara', !!porch.nearby_id, porch.nearby_id ?? 'nobody nearby');
  await picture('2-porch');
  await key('KeyE', 80);
  await sleep(400);
  check('E starts a conversation',
    (await run(`document.getElementById('dialogue').style.display`)) === 'block');
  await picture('3-dialogue');
  const close = JSON.parse(await run(`(() => {
    const b = document.getElementById('btn-dlg-close').getBoundingClientRect();
    return JSON.stringify([b.x + b.width / 2, b.y + b.height / 2]); })()`));
  for (const type of ['mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: close[0], y: close[1], button: 'left', clickCount: 1 });
  }
  await sleep(1800);
  const talked = (await seen('hud')).pos;
  await key('KeyS', 600);
  await sleep(300);
  const resumed = (await seen('hud')).pos;
  check('closing it hands control back',
    Math.hypot(resumed[0] - talked[0], resumed[2] - talked[2]) > 1);

  // Look across the cove from several sides while the beam turns: lighting
  // limits only show up from some of them.
  for (const [pos, target] of [
    [[-16, 9, 18], [5, 5, -3]], [[-2, 2.7, -14], [14, 10, 14]], [[5, 5, 9], [-2, 1, -12]],
    [[14, 20, 2], [-2, 1, 0]], [[-20, 14, -20], [10, 6, 10]], [[9.6, 8.3, 10.6], [-2, 1, -14]],
  ]) {
    await run(`import('./mindtide.js').then((g) => g.mindtide_send('${JSON.stringify({ type: 'teleport', pos, target })}'))`);
    await sleep(2500);
  }
  await picture('4-across-the-cove');

  await run(`import('./mindtide.js').then((g) => g.mindtide_send(JSON.stringify(
    { type: 'teleport', pos: [-0.8, 2.8, -13], target: [0.6, 0.4, -14] })))`);
  await sleep(600);
  await key('Tab', 60);
  await sleep(700);
  await picture('5-boat');
  await key('KeyE', 80);
  await sleep(700);
  const aboard = await seen('hud');
  check('E takes the oars', aboard.mode === 'Row', aboard.mode);
  await key('KeyW', 7000);
  await picture('6-rowing');
  const rowed = await seen('hud');
  const far = Math.hypot(rowed.pos[0] - aboard.pos[0], rowed.pos[2] - aboard.pos[2]);
  check('W rows', rowed.mode === 'Row' && far > 4, `${far.toFixed(1)} m`);

  // The ship: up the ladder, off the beach, out over the sea, and home.
  await run(`import('./mindtide.js').then((g) => g.mindtide_send(JSON.stringify(
    { type: 'teleport', pos: [-6.9, 2.8, 1.65], target: [-9.5, 2.4, 2.5] })))`);
  await sleep(600);
  await key('Tab', 60);
  await sleep(700);
  const hint = () => run(`(() => { const h = document.getElementById('hands-hint'); return h.style.display === 'none' ? '' : h.textContent; })()`);
  check('the ship offers her ladder', (await hint()).includes('Climb aboard'), await hint());
  await key('KeyE', 80);
  await sleep(4500);
  const seated = await seen('hud');
  check('E climbs into the ship', seated.mode === 'Ship' && (await hint()).includes('Take off'), `${seated.mode}: ${await hint()}`);
  await picture('7-ship-seat');
  // Down at the pedals and the floor, and up again.
  const nod = (y) => send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 640, y });
  await nod(360);
  await nod(700);
  await sleep(400);
  await picture('7-ship-floor');
  await nod(360);
  await sleep(300);
  await key('Space', 3000);
  const up = await seen('hud');
  check('Space takes off', up.pos[1] > seated.pos[1] + 5, `${(up.pos[1] - seated.pos[1]).toFixed(1)} m`);
  await key('KeyV', 60);
  await key('KeyW', 4000);
  await picture('7-ship-flying');
  const flown = await seen('hud');
  const flew = Math.hypot(flown.pos[0] - up.pos[0], flown.pos[2] - up.pos[2]);
  check('W flies ahead', flown.mode === 'Ship' && flew > 15, `${flew.toFixed(1)} m`);
  check('speed and height are shown', /km\/h/.test(await run(`document.getElementById('ship-gauges').textContent`)), await run(`document.getElementById('ship-gauges').textContent`));

  await run(`import('./mindtide.js').then((g) => g.mindtide_send('{"type":"return_to_spawn"}'))`);
  const left = Date.now();
  let back;
  // The boat lies level with the start, so all three count.
  const home = () => back.mode === 'Walk' && Math.hypot(...back.pos.map((v, i) => v - start[i])) < 0.5;
  do { await sleep(100); back = await seen('hud'); } while (!home() && Date.now() - left < 5000);
  check('returns to the start', home(), `${back.mode} at ${back.pos.map((v) => v.toFixed(2))}, start ${start.map((v) => v.toFixed(2))}, ${Date.now() - left} ms`);

  // The console: T, a few lines, and out again.
  const type = async (text) => {
    await send('Input.insertText', { text });
    await send('Input.dispatchKeyEvent', { type: 'keyDown', code: 'Enter', key: 'Enter' });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', code: 'Enter', key: 'Enter' });
    await sleep(700);
    return run(`document.getElementById('console-log').lastElementChild.textContent`);
  };
  const consoleShown = () => run(`document.getElementById('console').style.display === 'flex'`);
  await key('KeyT', 60);
  await sleep(300);
  check('T opens the console, empty', await consoleShown() && (await run(`document.getElementById('console-line').value`)) === '');
  check('it lists its commands', (await type('help')).includes('time ['));
  await picture('11-console');
  check('it says no politely', (await type('dance <b>x</b>')).startsWith('There is no command called dance'));
  await type('time stop');
  const said = await type('time 9pm');
  await sleep(4000);
  check('time 9pm', said.includes('21:00') && Math.abs((await seen('clock')).hour - 21) < 0.1, (await seen('clock')).hour.toFixed(2));
  for (const place of JSON.parse(await run(`fetch('/assets/areas/twinmoon_cove/places.json').then((r) => r.json()).then((l) => JSON.stringify(Object.entries(l.places)))`))) {
    await type(`tp ${place[0]}`);
    await sleep(1500);
    const there = await seen('hud');
    const off = Math.hypot(there.pos[0] - place[1].pos[0], there.pos[2] - place[1].pos[2]);
    check(`tp ${place[0]} lands on its feet`, there.mode === 'Walk' && there.grounded && off < 0.6, `${off.toFixed(2)} m off, dropped ${(place[1].pos[1] - there.pos[1]).toFixed(2)} m`);
  }
  // Spots given by numbers: the porch has a roof, the last is out at sea.
  for (const [line, x, z] of [['tp -4 14', -4, 14], ['tp 9.6, 10.6 west', 9.6, 10.6]]) {
    const answer = await type(line);
    await sleep(1200);
    const there = await seen('hud');
    const off = Math.hypot(there.pos[0] - x, there.pos[2] - z);
    check(line, answer.startsWith('At ') && there.mode === 'Walk' && there.grounded && off < 3.2, `${answer} ${off.toFixed(2)} m off, feet at ${there.feet.toFixed(2)}`);
  }
  const west = await seen('hud');
  check('facing west is facing the sea', west.target[2] - west.pos[2] < -11, (west.target[2] - west.pos[2]).toFixed(1));
  check('tp says no to open water', (await type('tp 0 -50')).startsWith('There is nowhere to stand'));
  await type('mark my spot');
  await type('tp dock');
  await type('tp my spot');
  await sleep(800);
  const again = await seen('hud');
  check('a mark brings you back', Math.hypot(again.pos[0] - west.pos[0], again.pos[2] - west.pos[2]) < 0.3);
  await type('unmark my spot');
  check('the compass shows', await run(`document.getElementById('place').style.display !== 'none' && /^W .*x .*z .*height/s.test(document.getElementById('place').textContent.trim())`), await run(`document.getElementById('place').textContent`));
  await type('time noon');
  await type('tp beach');
  await sleep(4000);
  for (const what of ['barrel', 'crate', 'float']) check(`bring ${what}`, (await type(`bring ${what}`)) === `Here is a ${what}.`);
  await sleep(1500);
  await run(`document.getElementById('console').style.opacity = 0`);
  await picture('12-brought');
  await run(`document.getElementById('console').style.opacity = 1`);
  check('bring knows colours', (await type('bring Amber')) === 'Here is an amber float.');
  check('and what is not here', (await type('bring piano')).startsWith('I can bring: crate, barrel'));
  await type('day 1');
  await type('time noon');
  await sleep(5000);
  const quickly = await type('time');
  check('the clock keeps up with a short day', quickly !== 'It is 12:00.', quickly);
  await type('time STOP');
  check('time go remembers the day', (await type('time go')) === 'A day lasts one minute.');
  await type('day 48');
  const put = await type('tidy');
  check('tidy finds what was brought', parseInt(/^Put (\d+) things/.exec(put)?.[1] ?? 0, 10) >= 3, put);

  await type('fly');
  check('fly', (await seen('hud')).mode === 'Free-Fly', (await seen('hud')).mode);
  await type('walk');
  check('walk', (await seen('hud')).mode === 'Walk', (await seen('hud')).mode);
  await type('spawn');
  await type('speed 2');
  const quick = (await seen('hud')).pos;
  // A click in the log, and Esc still belongs to the console.
  await run(`document.getElementById('console-line').blur()`);
  // Letters typed there must not move the player.
  await key('KeyW', 60);
  await send('Input.insertText', { text: 'www' });
  await run(`document.getElementById('console-line').blur()`);
  await key('Escape', 60);
  await sleep(900);
  const kept = await run(`document.getElementById('console-line').value`);
  check('Esc closes it and gives the mouse back', !(await consoleShown()) && await run(`document.pointerLockElement?.id === 'mindtide-canvas'`));
  await key('KeyT', 60);
  await sleep(200);
  check('and what was half typed is still there', kept.endsWith('www') && (await run(`document.getElementById('console-line').value`)) === kept, kept);
  await run(`document.getElementById('console-line').value = ''`);
  await key('Escape', 60);
  await sleep(700);
  await key('KeyW', 1000);
  await sleep(300);
  const ran = (await seen('hud')).pos;
  const run2 = Math.hypot(ran[0] - quick[0], ran[2] - quick[2]);
  check('speed 2 doubles the walk', run2 > 6.5 && run2 < 12, `${run2.toFixed(1)} m in a second`);
  await key('KeyT', 60);
  await sleep(200);
  await type('speed 1');
  await type('spawn');
  await type('time dusk');
  await type('day 48');
  await key('Escape', 60);
  await sleep(4000);

  // W held while the console opens, and let go inside it.
  const w = { code: 'KeyW', key: 'w' };
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...w });
  await sleep(300);
  await key('KeyT', 60);
  await sleep(200);
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...w });
  await key('Escape', 60);
  await sleep(500);
  const halted = (await seen('hud')).pos;
  await sleep(1000);
  const since = (await seen('hud')).pos;
  const crept = Math.hypot(since[0] - halted[0], since[2] - halted[2]);
  check('a key let go in the console stays let go', crept < 0.05, `${crept.toFixed(2)} m`);
  const compassShown = () => run(`getComputedStyle(document.getElementById('place')).display !== 'none'`);
  const before = await compassShown();
  await key('KeyP', 60);
  await sleep(200);
  check('P hides the compass', before && !(await compassShown()));
  await key('KeyP', 60);
  await sleep(200);
  check('and brings it back', await compassShown());

  // Esc: the menu and back, though the browser keeps the mouse for a while.
  {
  const shown = (id) => run(`getComputedStyle(document.getElementById('${id}')).display !== 'none'`);
  await run(`document.exitPointerLock()`);
  await sleep(500);
  check('losing the mouse opens the menu', await shown('pause-overlay'));
  await run(`{ const c = document.getElementById('mindtide-canvas'); c.requestPointerLock = () => Promise.reject(new Error('too soon')); }`);
  await key('Escape', 60);
  await sleep(500);
  check('Esc goes back to the game and nothing else comes up', !(await shown('pause-overlay')) && !(await shown('enter-overlay')));
  await key('Escape', 60);
  await sleep(200);
  check('and again is the menu', await shown('pause-overlay'));
  await key('Escape', 60);
  await run(`{ delete document.getElementById('mindtide-canvas').requestPointerLock; }`);
  await key('KeyW', 300);
  await sleep(500);
  check('walking takes the mouse again', await run(`document.pointerLockElement?.id === 'mindtide-canvas'`) && !(await shown('pause-overlay')));
  const mid = await run(`(() => { const p = document.getElementById('place').getBoundingClientRect(); return (p.left + p.right - innerWidth) / 2; })()`);
  check('the compass is in the middle', Math.abs(mid) < 1, `${mid}`);
  }

  // Talking to Claude: the passcode, a word, an answer on screen, a setting, a version.
  {
  const { writeFileSync, appendFileSync, readdirSync, readFileSync: slurp } = await import('node:fs');
  const talked = () => slurp('target/talk/talk.jsonl', 'utf8').trim().split('\n').map((l) => JSON.parse(l));
  const claudeShown = () => run(`document.getElementById('claude').style.display === 'flex'`);
  const tell = async (text) => { await type(text); return run(`document.getElementById('claude-log').lastElementChild.textContent`); };
  await key('Enter', 60);
  await sleep(200);
  check('Enter opens the Claude terminal, not the console', await claudeShown() && !(await consoleShown()));
  check('talking needs the passcode', (await run(`document.getElementById('claude-log').textContent`)).startsWith('Type the passcode once'));
  check('a wrong one is refused', (await tell('hello')) === 'That is not the passcode.');
  check('the right one is not', (await tell('314159')).startsWith('This browser knows you'));
  check('and it is not kept among old lines, nor shown', !(await run(`localStorage.getItem('mindtide_claude') + document.getElementById('claude-log').textContent`)).includes('314159'));
  const sent = await tell('Make it <b>hazy</b>');
  // The page takes a photograph before it sends, which may be slow: wait for it, but not for ever.
  const sentAt = Date.now();
  const written = () => { try { return slurp('target/talk/talk.jsonl', 'utf8').includes('\n'); } catch { return false; } };
  while (!written() && Date.now() - sentAt < 5000) await sleep(100);
  check('what is said is sent within five seconds', written(), `${Date.now() - sentAt} ms more, ${sent}`);
  check('what is said arrives, with its place', talked()[0].text === 'Make it <b>hazy</b>' && talked()[0].who === 'owner' && talked()[0].pos.length === 3, sent);
  check('with its picture', readdirSync('target/talk').includes('1.jpg'));
  appendFileSync('target/talk/talk.jsonl', ['typed', 'step', 'said'].map((kind, i) => JSON.stringify({ id: 2 + i, who: 'claude', kind, text: `a **${kind}** line`, at_iso: new Date().toISOString() }) + '\n').join(''));
  check('it mirrors the session', await patient(`document.getElementById('claude-log').textContent.endsWith('> a typed line· a step linea said line')`));
  await picture('18-claude');
  await key('Escape', 60);
  await sleep(700);
  check('Esc closes it', !(await claudeShown()));
  await key('KeyT', 60);
  await sleep(200);
  await type('claude from the console');
  check('claude in the console goes over to it', await claudeShown() && !(await consoleShown()) && talked().at(-1).text === 'from the console');
  await key('Escape', 60);
  await sleep(700);
  appendFileSync('target/talk/talk.jsonl', `${JSON.stringify({ id: 9, who: 'claude', text: 'As <b>you</b> like', at_iso: new Date().toISOString() })}\n`);
  check('the answer comes on screen', await patient(`document.getElementById('said').textContent === 'claude As <b>you</b> like'`));
  const clear = await run(`(${brightness})()`);
  writeFileSync('target/talk/live.json', JSON.stringify({ numbers: { light: 0.2, sky_light: 0.3 }, sounds: { all: 0 } }));
  await sleep(3500);
  const hazy = await run(`(${brightness})()`);
  check('a setting changes the world at once', Math.abs(hazy - clear) > 3, `${clear.toFixed(1)} to ${hazy.toFixed(1)}`);
  const quiet = await run(`import('./sound.js').then((s) => s.level())`);
  check('and the sounds', quiet < 0.004, `level ${quiet.toFixed(4)}`);
  await picture('18-said');
  writeFileSync('target/talk/live.json', '{}');
  await sleep(1500);
  }

  // Turn the clock to noon with the slider, then on an hour with a key.
  const dusk = (await seen('clock'))?.hour;
  check('time goes by', dusk > 19 && dusk < 19.8, `${dusk?.toFixed(3)}`);
  await run(`(() => { const s = document.getElementById('opt-hour'); s.value = 12; s.dispatchEvent(new Event('input')); s.dispatchEvent(new Event('change')); })()`);
  await sleep(5000);
  const noon = (await seen('clock'))?.hour;
  check('the slider turns the clock', Math.abs(noon - 12) < 0.2, noon?.toFixed(2));
  await picture('9-noon');
  await key('BracketRight', 60);
  await sleep(3000);
  const on = (await seen('clock'))?.hour;
  check('] is an hour on', Math.abs(on - 13) < 0.2, on?.toFixed(2));
  await run(`(() => { document.getElementById('pause-overlay').style.display = 'flex'; document.querySelector('[data-ptab="settings"]')?.click(); })()`);
  await sleep(400);
  await picture('10-settings');
  await run(`document.getElementById('pause-overlay').style.display = 'none'`);

  // A note, left where you stand, then read in the menu.
  await sleep(1500);
  const shown = (what) => run(`getComputedStyle(document.getElementById('${what}')).display !== 'none'`);
  await key('KeyN', 60);
  await sleep(900);
  check('N opens a note, empty', await shown('note') && (await run(`document.getElementById('note-line').value`)) === '');
  await send('Input.insertText', { text: 'the step is <b>too high</b>' });
  await picture('13-note');
  await key('Enter', 60);
  await sleep(1500);
  const { notes } = JSON.parse(await run(`fetch('/api/notes').then((r) => r.text())`));
  const stood = (await seen('hud')).pos;
  check('the note is kept with its place', notes.length === 1 && notes[0].text === 'the step is <b>too high</b>'
    && notes[0].area === 'twinmoon_cove' && Math.hypot(notes[0].pos[0] - stood[0], notes[0].pos[2] - stood[2]) < 0.5, JSON.stringify(notes.map((n) => [n.text, n.pos])));
  const light = await run(`new Promise((done) => { const i = new Image(); i.onerror = () => done(-1); i.onload = () => {
    const c = document.createElement('canvas'); c.width = c.height = 32; const x = c.getContext('2d'); x.drawImage(i, 0, 0, 32, 32);
    done(x.getImageData(0, 0, 32, 32).data.reduce((a, b, k) => a + (k % 4 < 3 ? b : 0), 0) / 3072); }; i.src = '/api/notes/1.jpg'; })`);
  check('and a picture of what was seen', light > 12, `mean brightness ${light}`);
  check('and the box closes', !(await shown('note')));
  const words = () => run(`(({ hidden, textContent }) => hidden ? '' : textContent)(document.getElementById('mark-words'))`);
  check('its words show beside the stake', (await words()).includes('the step is <b>too high</b>'), await words());
  await picture('13-stake');
  await key('KeyB', 60);
  await sleep(1200);
  check('B shows the board', await shown('pane-board') && (await run(`document.querySelectorAll('#pane-board details').length`)) >= 5);
  await picture('14-board');
  await key('Digit5', 60); // by number, as a player would
  await run(`document.querySelector('[data-ptab="notes"]').click()`);
  await sleep(900);
  check('the note can be read there', (await run(`document.querySelector('#pane-notes article p')?.textContent`)) === 'the step is <b>too high</b>');
  await picture('15-notes');
  await run(`document.querySelector('[data-ptab="main"]').click()`);
  await sleep(200);
  await picture('16-menu');
  await run(`document.querySelector('[data-ptab="controls"]').click()`);
  await sleep(200);
  await picture('17-keys');
  await key('Escape', 60);
  await sleep(700);
  check('the words are back when the menu closes', !(await shown('pause-overlay')) && (await words()).includes('too high'));
  await run(`[...document.querySelectorAll('#pane-notes .key-btn')].find((b) => b.textContent === '[settled]').click()`);
  await sleep(1200);
  check('and gone once the note is settled', (await words()) === '');
  await picture('18-settled');

  // Through the pause menu to the other area, and back.
  for (const [area, name] of [['workshop', '7-workshop'], ['twinmoon_cove', '8-back-in-the-cove']]) {
    await run(`window.__seen.ready = null`);
    await run(`import('./mindtide.js').then((g) => g.mindtide_send('${JSON.stringify({ type: 'travel', area })}'))`);
    const from = Date.now();
    while ((await seen('ready'))?.area !== area && Date.now() - from < 30000) await sleep(100);
    const took = ((Date.now() - from) / 1000).toFixed(1);
    check(`travels to ${area}`, (await seen('ready'))?.area === area, `${took} s`);
    await sleep(1500);
    await picture(name);
  }

  check('no errors or warnings', problems.length === 0, problems.slice(0, 4).join('\n      '));

  // A day of a length that is not in the list, after coming back.
  // Travelling let go of the mouse: click in first.
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: 640, y: 360, button: 'left', clickCount: 1 });
  }
  await sleep(700);
  await key('KeyT', 60);
  await sleep(300);
  const ownDay = await type('day 33');
  check('a day of any length', ownDay === 'A day lasts 33 minutes.', ownDay);
  await key('Escape', 60);
  await sleep(1200);
  await send('Page.navigate', { url });
  await sleep(1500);
  const reloaded = Date.now();
  while (!(await seen('hud')) && Date.now() - reloaded < 60000) await sleep(200);
  check('the length of a day is kept', (await run(`document.getElementById('opt-day').value`)) === '33', await run(`document.getElementById('opt-day').value`));

  // A version to try is offered, and Y goes there and to the same spot.
  {
  const { writeFileSync, mkdirSync, cpSync } = await import('node:fs');
  mkdirSync('target/preview', { recursive: true });
  for (const part of ['dist', 'assets']) cpSync(part, `target/preview/${part}`, { recursive: true });
  await sleep(1500);
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: 640, y: 360, button: 'left', clickCount: 1 });
  }
  await sleep(700);
  await key('KeyT', 60);
  await sleep(200);
  await type('tp beach');
  await key('Escape', 60);
  await sleep(1200);
  const left = (await seen('hud')).pos;
  writeFileSync('target/preview/preview.json', JSON.stringify({ words: 'nothing at all', commit: '' }));
  check('a new version is offered', await patient(`document.getElementById('offer').textContent === 'To try: nothing at all. Y goes there'`));
  await picture('19-offer');
  await key('KeyY', 60);
  await sleep(2500);
  const gone = Date.now();
  while (!(await seen('hud')) && Date.now() - gone < 60000) await sleep(200);
  await sleep(1500);
  const landed = await seen('hud');
  check('Y goes there', (await run('location.pathname')) === '/preview/' && !!landed, `${((Date.now() - gone) / 1000).toFixed(1)} s`);
  const wrote = await run(`document.getElementById('console-log').textContent + document.getElementById('claude-log').textContent`);
  check('and the console remembers, but not the passcode', wrote.includes('tp beach') && wrote.includes('a said line') && !wrote.includes('314159'));
  check('and to the same spot', Math.hypot(landed.pos[0] - left[0], landed.pos[2] - left[2]) < 0.5);
  }

  ws.close();
} catch (err) {
  check('the test itself ran', false, err.stack);
} finally {
  browser.kill();
  await sleep(500);
  rmSync(profile, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed` : 'browser build is good');
process.exit(failed ? 1 : 0);
