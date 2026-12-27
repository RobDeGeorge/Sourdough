// Talking to Claude without leaving the game: a terminal (Enter), the answers
// on screen, settings that change while you play, and the way to a new
// version and back to the same spot. The server holds one question open and
// answers when there is news (/api/live). `scripts/talk` is the other end.
import { photograph } from './notes.js';
import { makeTerminal } from './terminal.js';

const box = (id) => document.getElementById(id);
const kept = (name) => { try { return localStorage.getItem(name); } catch (_) { return null; } };
const keep = (name, value) => { try { localStorage.setItem(name, value); } catch (_) {} };

/** The passcode, for whatever goes to an agent. */
export const signed = () => { const key = kept('mindtide_key'); return key ? { 'X-Mindtide-Key': key } : {}; };

/** This page is a build that is being tried, not the live one. */
export const trying = location.pathname.startsWith('/preview/');

export function makeTalk(world) {
  const said = box('said'), offer = box('offer');
  let tellFirst;
  const told = new Promise((r) => { tellFirst = r; }); // the settings have been passed on once
  let rev = '', news = null, first = null, waiting = null, seen = parseInt(kept('mindtide_heard'), 10) || 0;
  const known = () => !!kept('mindtide_key');
  let going = null; // the version on offer: 'live' or 'preview'

  // The terminal shows bold and code; here they are only stars and ticks.
  const plain = (text) => text.replace(/\*\*(.+?)\*\*/g, '$1').replace(/`([^`\n]+)`/g, '$1');

  function show(who, text, kind) {
    const row = document.createElement('div');
    if (kind === 'step') {
      // One line that says what is being done, not a pile of them.
      said.querySelector('.step')?.remove();
      row.className = 'step';
      row.textContent = text; // never as HTML
    } else {
      const name = document.createElement('b');
      name.textContent = `${who} `;
      row.append(name, text.length > 600 ? `${text.slice(0, 560)}… Enter shows the rest` : text);
    }
    said.append(row);
    while (said.childElementCount > 3) said.firstElementChild.remove();
    // Long enough to read while doing something else.
    setTimeout(() => row.remove(), Math.min(40000, 7000 + 75 * text.length));
  }

  function hear(all) {
    for (const one of all) {
      if (one.id <= seen) continue;
      seen = one.id;
      if (one.who === 'owner') continue;
      const text = plain(one.text);
      if (one.kind === 'typed') { terminal.say(`> ${text}`, 'asked'); continue; } // at the terminal
      if (one.kind === 'step') terminal.say(`· ${text}`, 'step');
      else terminal.say(one.kind === 'said' ? text : `${one.who}: ${text}`);
      // What is old was for another time.
      const old = Date.parse(one.at_iso) < Date.now() - 90000;
      if (!old && !world.reading()) show('claude', text, one.kind);
    }
    keep('mindtide_heard', String(seen));
  }

  function consider() {
    going = null;
    let text = '';
    if (trying) {
      if (!news.preview) [going, text] = ['live', 'What you were trying is over. Y goes back to the live version'];
      else if (news.preview.id !== first.preview) [going, text] = ['preview', `Newer: ${news.preview.words}. Y goes there`];
    } else if (news.live !== first.live) [going, text] = ['live', 'A new version is live. Y goes there'];
    else if (news.preview) [going, text] = ['preview', `To try: ${news.preview.words}. Y goes there`];
    offer.textContent = text;
    offer.style.display = text ? 'block' : 'none';
  }

  function go(to = going) {
    if (!to) return false;
    const hud = world.hud();
    try {
      if (hud) sessionStorage.setItem('mindtide_back', JSON.stringify({ when: Date.now(), area: world.area(), pos: hud.pos, target: hud.target, walk: hud.mode !== 'Free-Fly' }));
    } catch (_) {}
    location.assign(`${to === 'preview' ? '/preview/' : '/'}?area=${encodeURIComponent(world.area())}`);
    return true;
  }

  /** On arriving: back to where you were in the other version. */
  function comeBack(area) {
    let at = null;
    try { at = JSON.parse(sessionStorage.getItem('mindtide_back')); sessionStorage.removeItem('mindtide_back'); } catch (_) {}
    if (at?.area === area && Date.now() - at.when < 180000) world.send({ type: 'teleport', pos: at.pos, target: at.target, walk: at.walk });
  }

  async function ask() {
    waiting = new AbortController();
    const reply = await fetch(`/api/live?rev=${encodeURIComponent(rev)}&after=${seen}`, { cache: 'no-store', headers: signed(), signal: waiting.signal });
    if (!reply.ok) throw new Error(`the server said ${reply.status}`);
    news = await reply.json();
    first ??= { live: news.live, preview: news.preview?.id };
    if (rev !== news.rev) {
      rev = news.rev;
      const { numbers = {}, objects = {}, switches = {}, sounds = {} } = news.settings;
      const all = JSON.stringify([numbers, objects, switches]);
      if (all !== ask.last) world.send({ type: 'tune', numbers, objects, switches });
      ask.last = all;
      tellFirst();
      world.tuneSounds(sounds);
      consider();
    }
    hear(news.said);
  }
  ask.last = '[{},{},{}]';

  (async () => {
    for (;;) {
      const from = Date.now();
      let rest = 1000;
      try { await ask(); } catch (err) { rest = err.name === 'AbortError' ? 0 : 8000; }
      await new Promise((r) => setTimeout(r, Math.max(50, rest - (Date.now() - from))));
    }
  })();

  async function passcode(key) {
    key = key.replace(/^(\/?claude\s+)?passcode\s*/i, '').replace(/\s/g, '');
    if (!key) throw new Error('Type the passcode.');
    const reply = await fetch('/api/live', { cache: 'no-store', headers: { 'X-Mindtide-Key': key } });
    const { key: known } = await reply.json();
    if (known === 'wait') throw new Error('Too many wrong passcodes. Try again in ten minutes.');
    if (known !== 'ok') throw new Error('That is not the passcode.');
    keep('mindtide_key', key);
    rev = '';
    waiting?.abort();
    return 'This browser knows you now. Type anything and press Enter: it goes straight to Claude, with what you see.';
  }

  async function tell(text) {
    if (!known() || /^passcode\b/i.test(text)) return passcode(text);
    const at = world.here();
    if (!at) throw new Error('Not in the world yet.');
    at.picture = await photograph(world.canvas);
    const reply = await fetch('/api/talk', { method: 'POST', headers: { 'Content-Type': 'application/json', ...signed() }, body: JSON.stringify({ ...at, text }) });
    const answer = await reply.json().catch(() => ({}));
    if (!reply.ok) throw new Error(answer.error || `the server said ${reply.status}`);
    return news?.listening ? undefined : 'Kept. Nobody is listening just now.';
  }

  function version([to]) {
    if (to === undefined) return `This is ${trying ? 'a version to try' : 'the live version'}.${news?.preview ? ` To try: ${news.preview.words}.` : ''}`;
    if (to !== 'live' && to !== 'preview') throw new Error('version live, or version preview.');
    if (to === 'preview' && !news?.preview) throw new Error('There is nothing to try just now.');
    go(to);
  }

  // Its own terminal: what Claude writes and does in the session on the server,
  // as it happens, and a line to answer on.
  const terminal = makeTerminal({
    id: 'claude',
    hello: known() ? 'This is the Claude session that is building the world. Type anything.' : 'Type the passcode once, and this browser can talk to Claude.',
    idle: () => (!known() ? 'the passcode · Esc closes' : `${news?.listening ? 'Claude is listening' : 'nobody is listening just now; what you say is kept'} · Enter sends · Esc closes`),
    run: tell,
    follow: true,
    secret: (text) => !known() || /^\/?(claude\s+)?passcode\b/i.test(text),
    close: world.close,
  });

  return { terminal, version, go, comeBack, told };
}
