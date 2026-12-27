// Notes left in the world for whoever is building it (N), the board they work
// from (B), and the drawing at the top of the menu. The server keeps the notes:
// scripts/notes reads them. `index.html` hands over what is needed, as `world`.
import { clockFace } from './console.js';
import { signed } from './talk.js';

const el = (tag, kind = '', text = '') => {
  const e = document.createElement(tag);
  if (kind) e.className = kind;
  e.textContent = text; // never as HTML: somebody typed it
  return e;
};
const button = (text, does) => {
  const b = el('button', 'key-btn', `[${text}]`);
  b.addEventListener('click', does);
  return b;
};
const get = async (at) => {
  const reply = await fetch(at, { cache: 'no-store' });
  if (!reply.ok) throw new Error(`the server said ${reply.status}`);
  return reply.json();
};
const post = async (at, what) => {
  const reply = await fetch(at, { method: 'POST', headers: { 'Content-Type': 'application/json', ...signed() }, body: JSON.stringify(what) });
  const said = await reply.json().catch(() => ({}));
  if (!reply.ok) throw new Error(said.error || `the server said ${reply.status}`);
  return said;
};
const day = (iso) => new Date(iso).toLocaleString([], { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', hour12: false });

/** What is on the canvas, as a JPEG. It can only be read in the frame it was drawn. */
export function photograph(canvas, wide = 1280) {
  return new Promise((done) => {
    let tries = 0;
    const take = () => {
      try {
        const to = document.createElement('canvas');
        to.width = Math.min(wide, canvas.width);
        to.height = Math.round((to.width * canvas.height) / canvas.width);
        const paper = to.getContext('2d');
        paper.drawImage(canvas, 0, 0, to.width, to.height);
        // Before the game has drawn this frame there is nothing there, not even
        // the dark of night. Ask for the next one a moment later, or we would
        // stand in front of the game in the queue every time.
        const small = document.createElement('canvas').getContext('2d');
        small.drawImage(to, 0, 0, 16, 16);
        const empty = !small.getImageData(0, 0, 16, 16).data.some((v, k) => k % 4 < 3 && v > 1);
        if (empty && ++tries < 40) return void setTimeout(() => requestAnimationFrame(take), 1 + tries % 5);
        done(empty ? null : to.toDataURL('image/jpeg', 0.82));
      } catch (_) { done(null); }
    };
    requestAnimationFrame(take);
  });
}

export function makeNotes(world) {
  const box = document.getElementById('note');
  const line = document.getElementById('note-line');
  const where = document.getElementById('note-where');
  const says = document.getElementById('note-says');
  const face = document.getElementById('note-picture');
  let here = null, sending = false;
  try { line.value = localStorage.getItem('mindtide_note') || ''; } catch (_) {}
  const keep = () => { try { localStorage.setItem('mindtide_note', line.value); } catch (_) {} };

  const place = () => {
    const hud = world.hud();
    if (!hud) return null;
    const pace = window.mindtidePace ?? {};
    return { area: world.area(), pos: hud.pos, target: hud.target, mode: hud.mode, hour: world.hour(), fps: Math.round(pace.fps || 0), sharp: pace.sharp, ease: pace.ease, near: nearest(hud.pos) };
  };
  // "by the porch" means more to a reader than three numbers.
  const nearest = (pos) => {
    let best = null, least = 40;
    for (const [name, at] of Object.entries(world.places())) {
      const far = Math.hypot(at.pos[0] - pos[0], at.pos[2] - pos[2]);
      if (far < least) [best, least] = [name, far];
    }
    return best;
  };
  const leave = async (text, at) => {
    const { note } = await post('/api/notes', { ...at, text });
    mark();
    return note;
  };

  // A stake stands where each open note was left: src/world/marks.rs.
  const words = document.getElementById('mark-words');
  let marks = [], told = '', shown = null;
  async function mark() {
    let notes;
    try { ({ notes } = await get('/api/notes')); } catch (_) { return; } // the next round will do
    marks = notes.filter((n) => !n.done && n.area === world.area() && n.pos && n.target);
    const at = marks.map(({ id, pos, target }) => ({ id, pos, target }));
    if (JSON.stringify(at) === told) return;
    told = JSON.stringify(at);
    world.send({ type: 'marks', at });
  }
  setInterval(() => { if (told && !document.hidden) mark(); }, 60000);
  /** Another area has been built, or this one again: nothing stands in it yet. */
  const arrived = () => { told = ''; marks = []; pass(null); mark(); };
  /** The words of a note, to whoever comes up to its stake. */
  function pass(pos) {
    let near = null, least = 1.9;
    for (const n of pos ? marks : []) {
      const [x, z] = [n.target[0] - n.pos[0], n.target[2] - n.pos[2]];
      const long = Math.hypot(x, z) || 1;
      const far = Math.hypot(n.pos[0] + x / long - pos[0], n.pos[2] + z / long - pos[2]);
      if (far < least && Math.abs(n.pos[1] - pos[1]) < 2.5) [near, least] = [n, far];
    }
    if (near === shown) return;
    shown = near;
    words.hidden = !near;
    if (near) words.replaceChildren(el('div', 'dim', `Note ${near.id}  ${day(near.left_iso)}`), el('div', '', near.text));
  }

  async function show() {
    here = place();
    if (!here) return;
    box.style.display = 'flex';
    where.textContent = `${here.near ? `near ${here.near}` : here.area}  ${here.pos.map((v) => v.toFixed(1)).join(' ')}  ${clockFace(here.hour)}`;
    says.textContent = 'Enter leaves it here · Shift+Enter new line · Esc closes';
    face.hidden = true;
    line.focus();
    const now = here;
    now.picture = await photograph(world.canvas);
    if (now === here && now.picture) { face.src = now.picture; face.hidden = false; }
  }
  function hide() { box.style.display = 'none'; line.blur(); }

  async function send() {
    const text = line.value.trim();
    if (!text) return world.close();
    if (sending) return;
    sending = true;
    says.textContent = 'Leaving it…';
    try {
      const note = await leave(text, here);
      line.value = '';
      keep();
      world.close();
      world.tell(`Note ${note.id} left here.`);
    } catch (err) {
      // What was written stays in the box.
      says.textContent = `Not left: ${err.message}. Enter tries again.`;
    } finally { sending = false; }
  }

  line.addEventListener('input', keep);
  for (const kind of ['keyup', 'keypress']) line.addEventListener(kind, (e) => e.stopPropagation());
  line.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.isComposing) return;
    if (e.key === 'Escape') { e.preventDefault(); world.close(); }
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send(); }
  });

  /** Straight from the console, without the box. */
  async function quick(text) {
    const at = place();
    if (!at) throw new Error('Not in the world yet.');
    at.picture = await photograph(world.canvas);
    return `Note ${(await leave(text, at)).id} left here.`;
  }

  async function list(into) {
    into.replaceChildren(el('p', 'dim', 'Reading…'));
    let notes;
    try { notes = (await get('/api/notes')).notes; } catch (err) {
      return into.replaceChildren(el('p', 'wrong', `The notes could not be read: ${err.message}.`));
    }
    if (!notes.length) return into.replaceChildren(el('p', 'dim', 'No notes yet. Press N anywhere in the world to leave one.'));
    notes.sort((a, b) => a.done - b.done || b.id - a.id);
    into.replaceChildren(...notes.map((n) => {
      const row = el('article', n.done ? 'note done' : 'note');
      row.append(el('div', 'dim', `${n.done ? '[x]' : '[ ]'} ${n.id}  ${day(n.left_iso)}  ${n.near ? `near ${n.near}` : n.area}  ${clockFace(n.hour)}`), el('p', '', n.text));
      for (const r of n.replies) row.append(el('p', 'reply', `${r.who}: ${r.text}`));
      const does = el('div', 'keys');
      if (n.area === world.area()) does.append(button('go there', () => world.goTo(n)));
      if (n.picture) does.append(button('picture', () => world.enlarge(n.picture, `Note ${n.id}: ${n.text}`)));
      does.append(button(n.done ? 'open again' : 'settled', async () => {
        try { await post(`/api/notes/${n.id}`, { done: !n.done }); mark(); list(into); } catch (err) { world.tell(err.message); }
      }));
      row.append(does);
      return row;
    }));
  }

  return { show, hide, quick, list, arrived, pass, here: place, isOpen: () => box.style.display === 'flex' };
}

// What matters most to the owner comes first.
const ORDER = ['Needs the owner', 'Doing now', 'Next', 'Done', 'Decided', 'Ideas', 'Where I left off'];
const OPEN = ORDER.slice(0, 3);

/** The board's text as sections: [title, [{ text, who, latest }]]. */
export function readBoard(text) {
  const parts = [];
  for (const row of text.split('\n')) {
    if (row.startsWith('## ')) { parts.push([row.slice(3).trim(), []]); continue; }
    const items = parts.at(-1)?.[1];
    if (!items || !row.trim()) continue;
    const point = /^(?:-|\d+\.) (.*)/.exec(row);
    if (point) {
      const claim = /^(.*) \[(\S+), since [^\]]*\]$/.exec(point[1]);
      items.push({ text: claim?.[1] ?? point[1], who: claim?.[2], latest: '' });
    } else if (row.startsWith('  Latest: ') && items.length) items.at(-1).latest = row.trim();
    else if (items.length) items.at(-1).text += ` ${row.trim()}`;
    else items.push({ text: row.trim(), latest: '' });
  }
  const rank = ([title]) => (ORDER.indexOf(title) + 1 || ORDER.length + 1);
  return parts.sort((a, b) => rank(a) - rank(b));
}

export async function showBoard(into) {
  into.replaceChildren(el('p', 'dim', 'Reading…'));
  let board;
  try { board = await get('/api/board'); } catch (err) {
    return into.replaceChildren(el('p', 'wrong', `The board could not be read: ${err.message}.`));
  }
  into.replaceChildren(el('p', 'dim', `changed ${day(board.updated_iso)}`), ...readBoard(board.text).map(([title, items]) => {
    const part = el('details');
    part.open = OPEN.includes(title);
    part.append(el('summary', '', `${title} (${items.filter((i) => i.text !== 'Nothing right now.').length})`));
    for (const i of items) {
      const row = el('div', 'item', i.text.replaceAll('`', ''));
      if (i.who) row.append(el('span', 'who', ` ${i.who}`));
      if (i.latest) row.append(el('div', 'dim', i.latest));
      part.append(row);
    }
    return part;
  }));
}

/** The horizon in the menu: the sun or a moon where it stands at this hour. */
export function drawSky(hour) {
  const by_day = hour >= 6 && hour < 18.5;
  const along = by_day ? (hour - 6) / 12.5 : ((hour - 18.5 + 24) % 24) / 11.5;
  const x = 40 + along * 520, y = 84 - Math.sin(along * Math.PI) * 66;
  const it = document.getElementById('sky-light');
  it.setAttribute('transform', `translate(${x.toFixed(1)} ${y.toFixed(1)})`);
  document.getElementById('sky-sun').style.display = by_day ? '' : 'none';
  document.getElementById('sky-moon').style.display = by_day ? 'none' : '';
  document.getElementById('sky-beam').style.display = by_day ? 'none' : '';
}
