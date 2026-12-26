// Talking to Claude without leaving the game: `claude` in the console, the
// answers on screen, settings that change while you play, and the way to a new
// version and back to the same spot. The server holds one question open and
// answers when there is news (/api/live). `scripts/talk` is the other end.
import { photograph } from './notes.js';

const box = (id) => document.getElementById(id);
const kept = (name) => { try { return localStorage.getItem(name); } catch (_) { return null; } };
const keep = (name, value) => { try { localStorage.setItem(name, value); } catch (_) {} };

/** The passcode, for whatever goes to an agent. */
export const signed = () => { const key = kept('mindtide_key'); return key ? { 'X-Mindtide-Key': key } : {}; };

/** This page is a build that is being tried, not the live one. */
export const trying = location.pathname.startsWith('/preview/');

export function makeTalk(world) {
  const said = box('said'), offer = box('offer');
  let rev = '', news = null, first = null, waiting = null, seen = parseInt(kept('mindtide_heard'), 10) || 0;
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
      row.append(name, text.length > 600 ? `${text.slice(0, 560)}… T shows the rest` : text);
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
      if (one.kind === 'typed') { world.say(`> ${text}`, 'asked'); continue; } // at the terminal
      if (one.kind === 'step') world.say(`· ${text}`, 'step');
      else world.say(one.kind === 'said' ? text : `${one.who}: ${text}`);
      // What is old was for another time.
      const old = Date.parse(one.at_iso) < Date.now() - 90000;
      if (!old && !world.consoleOpen()) show('claude', text, one.kind);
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
      const { numbers = {}, objects = {}, sounds = {} } = news.settings;
      const all = JSON.stringify([numbers, objects]);
      if (all !== ask.last) world.send({ type: 'tune', numbers, objects });
      ask.last = all;
      world.tuneSounds(sounds);
      consider();
    }
    hear(news.said);
  }
  ask.last = '[{},{}]';

  (async () => {
    for (;;) {
      const from = Date.now();
      let rest = 1000;
      try { await ask(); } catch (err) { rest = err.name === 'AbortError' ? 0 : 8000; }
      await new Promise((r) => setTimeout(r, Math.max(50, rest - (Date.now() - from))));
    }
  })();

  async function command(words) {
    if (words[0]?.toLowerCase() === 'passcode') {
      const key = words.slice(1).join('');
      if (!key) throw new Error('claude passcode, then the passcode.');
      const reply = await fetch('/api/live', { cache: 'no-store', headers: { 'X-Mindtide-Key': key } });
      const { key: known } = await reply.json();
      if (known === 'wait') throw new Error('Too many wrong passcodes. Try again in ten minutes.');
      if (known !== 'ok') throw new Error('That is not the passcode.');
      keep('mindtide_key', key);
      rev = '';
      waiting?.abort();
      return 'This browser knows you now. From now on just type; what is not a command goes to Claude.';
    }
    if (!words.length) return `${news?.listening ? 'Claude is listening' : 'Nobody is listening just now; what you say is kept until somebody is'}. Say something: claude the stars are too bright`;
    if (!kept('mindtide_key')) throw new Error('First tell it who you are: claude passcode, then the passcode.');
    const at = world.here();
    if (!at) throw new Error('Not in the world yet.');
    at.picture = await photograph(world.canvas);
    const reply = await fetch('/api/talk', { method: 'POST', headers: { 'Content-Type': 'application/json', ...signed() }, body: JSON.stringify({ ...at, text: words.join(' ') }) });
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

  /** Whether words that are no command may go to Claude. */
  const known = () => !!kept('mindtide_key');

  return { command, version, go, comeBack, known };
}
