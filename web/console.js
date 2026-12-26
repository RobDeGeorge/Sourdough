// The console: T opens it, Enter runs a line, Esc or an empty line closes it.
// `index.html` hands over what the commands may touch, as `world`.

import { POINTS, compass, heading, lookTo, whereabouts } from './place.js';

const HOURS = { midnight: 0, night: 23, dawn: 5.5, sunrise: 6, morning: 8, day: 11, noon: 12, midday: 12, afternoon: 15, evening: 18, sunset: 18.5, dusk: 19 };

/** "7", "7:30", "7pm", "noon", "+2" or "-1". Returns 0..24, or null. */
export function readHour(text, now = 0) {
  const t = text.trim().toLowerCase().replace(/\s+/g, '');
  if (t in HOURS) return HOURS[t];
  const by = /^([+-]\d+(?:\.\d+)?)h?$/.exec(t);
  if (by) return (((now + parseFloat(by[1])) % 24) + 24) % 24;
  const at = /^(\d{1,2}(?:\.\d+)?)(?::([0-5]\d))?(am|pm)?$/.exec(t);
  if (!at) return null;
  let h = parseFloat(at[1]);
  if (at[3]) {
    if (h < 1 || h >= 13) return null;
    h = (h % 12) + (at[3] === 'pm' ? 12 : 0);
  }
  h += at[2] ? parseInt(at[2], 10) / 60 : 0;
  return h >= 0 && h <= 24 ? h % 24 : null;
}

export const clockFace = (h) => {
  const minutes = Math.round(h * 60) % 1440;
  return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
};

export function makeConsole(world) {
  const box = document.getElementById('console');
  const log = document.getElementById('console-log');
  const line = document.getElementById('console-line');
  const hint = document.getElementById('console-hint');

  // What was said and what was half typed are still there after closing it, and
  // after a new version. Not the passcode.
  const secret = (text) => /^\s*\/?claude\s+passcode/i.test(text);
  const remember = () => {
    const rows = [...log.children].slice(-80).map((r) => [r.className, r.textContent]).filter(([, text]) => !secret(text.replace(/^>\s*/, '')));
    try { sessionStorage.setItem('mindtide_console_was', JSON.stringify({ rows, draft: secret(line.value) ? '' : line.value })); } catch (_) {}
  };
  const say = (text, kind = '') => {
    const row = document.createElement('div');
    row.className = kind;
    row.textContent = text; // never as HTML: it repeats what was typed
    log.append(row);
    while (log.childElementCount > 200) log.firstElementChild.remove();
    // A long answer is read from its top.
    const asked = [...log.children].findLast((r) => r.className === 'asked');
    log.scrollTop = Math.min(log.scrollHeight, asked?.offsetTop ?? log.scrollHeight);
    if (log.scrollHeight - log.scrollTop > log.clientHeight + 4) hint.textContent = 'There is more: PageDown and PageUp scroll';
  };
  const wrong = (text) => { throw new Error(text); };
  const number = (text, what) => {
    const n = Number(text);
    return text !== undefined && text !== '' && Number.isFinite(n) ? n : wrong(`${what} should be a number.`);
  };
  /** A setting with a slider: show it, or change it. */
  const slider = (what, low, high, get, set, unit = '') => ([text]) => {
    if (text === undefined) return `${what} is ${get()}${unit}.`;
    const n = number(text, what);
    if (n < low || n > high) wrong(`${what} goes from ${low} to ${high}.`);
    set(n);
    return `${what} is now ${get()}${unit}.`;
  };

  // Your own names for spots, kept by this browser, a set for each area.
  const marksOf = () => `mindtide_marks_${world.area()}`;
  const marks = () => {
    try { return JSON.parse(localStorage.getItem(marksOf()) || '{}') ?? {}; } catch (_) { return {}; }
  };
  const keepMarks = (all) => { try { localStorage.setItem(marksOf(), JSON.stringify(all)); } catch (_) { wrong('This browser will not keep marks.'); } };
  const spots = () => ({ ...marks(), ...world.places() });

  const commands = {
    help: { does: 'list the commands, or explain one', use: 'help [command]', offers: () => Object.keys(commands),
      run: ([name]) => {
        if (name) {
          const [found, c] = find(name) ?? wrong(`There is no command called ${name}.`);
          return `${c.use}\n  ${c.does}${c.more ? `\n  ${c.more}` : ''}${c.also ? `\n  also: ${c.also.join(', ')}` : ''}${found === 'time' ? `\n  names: ${Object.keys(HOURS).join(', ')}` : ''}`;
        }
        const wide = Math.max(...Object.values(commands).map((c) => c.use.length)) + 2;
        return Object.values(commands).map((c) => c.use.padEnd(wide) + c.does).join('\n');
      } },
    time: { does: 'see or set the time of day', use: 'time [noon | 7:30 | 9pm | +2]', offers: () => [...Object.keys(HOURS), 'stop', 'go'],
      run: (words) => {
        if (words[0] === 'set') words = words.slice(1);
        if (!words.length) return `It is ${clockFace(world.hour())}.`;
        if (words[0] === 'stop') return commands.day.run(['stop']);
        if (words[0] === 'go') return commands.day.run([String(world.usualDay())]);
        const h = readHour(words.join(''), world.hour()) ?? wrong('Try time noon, time 7:30, time 9pm or time +2.');
        world.goToHour(h);
        return `Turning to ${clockFace(h)}.`;
      } },
    day: { does: 'how many real minutes a day lasts', use: 'day [minutes | stop]', offers: () => ['stop', '12', '48', '180', 'real'],
      run: ([text]) => {
        if (text !== undefined) {
          const n = text === 'stop' ? 0 : text === 'real' ? 1440 : number(text, 'Minutes');
          if (n !== 0 && (n < 1 || n > 1440)) wrong('A day lasts from 1 to 1440 minutes, or stop.');
          world.setDay(n);
        }
        const n = world.day();
        return n ? `A day lasts ${n === 1 ? 'one minute' : `${n} minutes`}.` : 'Time stands still.';
      } },
    night: { does: 'which night it is, or go to it', use: 'night [1 to 9999]', offers: () => ['1', '7', '10'],
      run: ([text]) => {
        if (text === undefined) return `It is night ${world.night()}.`;
        const n = number(text, 'The night');
        if (!Number.isInteger(n) || n < 1 || n > 9999) wrong('Nights are counted from 1 to 9999.');
        world.goToNight(n);
        return `It is now night ${n}.`;
      } },
    fly: { does: 'fly: Space up, Q down', use: 'fly', run: () => { world.send({ type: 'mode', fly: true }); return 'Flying.'; } },
    walk: { does: 'come back to the ground', use: 'walk', run: () => {
      if (world.hud()?.mode === 'Row') wrong('You are in the boat: step out with E, or fly.');
      world.send({ type: 'mode', fly: false });
      return 'Walking.';
    } },
    speed: { does: 'how fast you go: 1 is usual', use: 'speed [0.1 to 10]', offers: () => ['1', '2', '5'],
      run: slider('Speed', 0.1, 10, () => pace, (n) => { pace = n; world.send({ type: 'pace', times: n }); }, ' times the usual') },
    tp: { does: 'go somewhere: help tp tells more', use: 'tp <place | x z | x y z> [north | 90]', also: ['go', 'goto', 'teleport'],
      more: 'to a named place, to x z on the ground, or to x y z\n  x runs north, z runs east, y is height\n  ~ is where you are, ~5 is five metres on: tp ~ ~-10\n  end with a direction to face it: tp dock west\n  mark names the spot you are on', offers: () => Object.keys(spots()),
      run: (words) => {
        words = words.flatMap((w) => w.split(',')).filter(Boolean).map((w) => w.toLowerCase());
        const known = `I know these places: ${Object.keys(spots()).join(', ') || 'none here'}.`;
        if (!words.length) return known;
        // Which way to face: a compass point, or degrees after a full set of numbers or a name.
        let face = null;
        const whole = spots()[words.join(' ')];
        if (!whole && words.length > 1 && words.at(-1) in POINTS) face = POINTS[words.pop()];
        else if (!whole && words.length > 1 && spots()[words.slice(0, -1).join(' ')] && Number.isFinite(Number(words.at(-1)))) face = Number(words.pop());
        const spot = whole ?? spots()[words.join(' ')];
        const hud = world.hud() ?? wrong('Not in the world yet.');
        const ahead = face === null ? null : lookTo(face);
        if (spot) {
          const target = ahead ? spot.pos.map((v, i) => v + ahead[i]) : spot.target;
          world.send({ type: 'teleport', pos: spot.pos, target, walk: !spot.flying });
          return `At ${words.join(' ')}.`;
        }
        if (words.length < 2 || words.length > 3 || words.every((w) => /^[a-z]/.test(w))) wrong(`${known} Or give x z, or x y z.`);
        const here = words.length === 2 ? [hud.pos[0], hud.pos[2]] : [hud.pos[0], hud.feet, hud.pos[2]];
        const to = words.map((w, i) => (w[0] === '~' ? here[i] + (w.length > 1 ? number(w.slice(1), 'Each') : 0) : number(w, 'Each')));
        if (to.length === 2) {
          world.send({ type: 'stand', x: to[0], z: to[1], look: ahead });
          return; // the game says where it found ground
        }
        const eye = [to[0], to[1] + hud.pos[1] - hud.feet, to[2]];
        const target = eye.map((v, i) => v + (ahead ? ahead[i] : hud.target[i] - hud.pos[i]));
        world.send({ type: 'teleport', pos: eye, target, walk: hud.mode !== 'Free-Fly' });
        return `At ${to.map((v) => v.toFixed(1)).join(' ')}.`;
      } },
    pos: { does: 'where you are, and which way you look', use: 'pos [on | off]', also: ['where', 'coords'], offers: () => ['on', 'off'], run: ([text]) => {
      if (text === 'on' || text === 'off') {
        world.showPlace(text === 'on');
        return text === 'on' ? 'The compass is showing. P hides it.' : 'The compass is hidden. P shows it.';
      }
      const hud = world.hud() ?? wrong('Not in the world yet.');
      return `${whereabouts(hud)}, facing ${compass(heading(hud))}, ${hud.mode}`;
    } },
    mark: { does: 'name the spot you are on, for tp', use: 'mark <name>', run: (words) => {
      const name = words.join(' ').toLowerCase();
      if (!name) return `Your marks: ${Object.keys(marks()).join(', ') || 'none yet'}.`;
      if (!/^[a-z][a-z0-9 '-]{0,30}$/.test(name) || name in POINTS) wrong('A name starts with a letter, and is not a direction.');
      if (world.places()[name]) wrong(`There is a place called ${name} already.`);
      const hud = world.hud() ?? wrong('Not in the world yet.');
      keepMarks({ ...marks(), [name]: { pos: hud.pos, target: hud.target, flying: hud.mode === 'Free-Fly' } });
      return `Marked. tp ${name} brings you back.`;
    } },
    unmark: { does: 'forget a mark', use: 'unmark <name>', offers: () => Object.keys(marks()), run: (words) => {
      const name = words.join(' ').toLowerCase();
      const { [name]: gone, ...rest } = marks();
      if (!gone) wrong(`Your marks: ${Object.keys(marks()).join(', ') || 'none yet'}.`);
      keepMarks(rest);
      return `Forgot ${name}.`;
    } },
    spawn: { does: 'back to where you arrived', use: 'spawn', also: ['home'], run: () => { world.send({ type: 'return_to_spawn' }); return 'Back at the start.'; } },
    travel: { does: 'go to another area', use: 'travel <area>', offers: () => Object.keys(world.areas()),
      run: ([id]) => {
        const all = Object.keys(world.areas());
        if (!all.includes(id)) wrong(`Areas: ${all.join(', ')}.`);
        world.close();
        world.send({ type: 'travel', area: id });
      } },
    bring: { does: 'fetch one of the things lying about', use: 'bring <thing>', also: ['give', 'summon'], offers: () => world.things(),
      run: (words) => {
        const asked = words.join(' ').replace(/^an? /, '').replace(/s$/, '');
        const name = [asked, `${asked} float`].find((n) => world.things().includes(n));
        if (!name) wrong(world.things().length ? `I can bring: ${world.things().join(', ')}.` : 'There is nothing here to bring.');
        world.send({ type: 'bring', what: name });
      } },
    tidy: { does: 'put everything back where it began', use: 'tidy', also: ['reset'], run: () => { world.send({ type: 'tidy_up' }); } },
    fov: { does: 'how wide you see', use: 'fov [48 to 88]', run: slider('Field of view', 48, 88, ...world.setting('fov'), '°') },
    sens: { does: 'mouse sensitivity', use: 'sens [0.3 to 2.5]', run: slider('Sensitivity', 0.3, 2.5, ...world.setting('sens')) },
    volume: { does: 'how loud it is', use: 'volume [0 to 100]', run: slider('Volume', 0, 100, ...world.setting('volume'), '%') },
    fps: { does: 'measure frames a second', use: 'fps', run: async () => {
      const from = performance.now();
      let frames = 0;
      await new Promise((done) => {
        const tick = () => (performance.now() - from > 1500 ? done() : (frames++, requestAnimationFrame(tick)));
        requestAnimationFrame(tick);
      });
      return `${Math.round((frames * 1000) / (performance.now() - from))} frames a second.`;
    } },
    claude: { asTyped: true, does: 'talk to Claude; answers come on screen', use: 'claude <words>', more: 'it sees where you are and what you see\n  claude passcode, then the passcode: once in each browser', run: (words) => world.talk.command(words) },
    version: { does: 'go to a version to try, or back', use: 'version [live | preview]', offers: () => ['live', 'preview'], run: (words) => world.talk.version(words) },
    note: { asTyped: true, does: 'leave a note here for whoever is building', use: 'note <words>', run: (words) => (words.length ? world.note(words.join(' ')) : wrong('Write something after it: note this step is too high')) },
    notes: { does: 'the notes you have left', use: 'notes', run: () => { world.openPage('notes'); } },
    board: { does: 'what is being worked on', use: 'board', run: () => { world.openPage('board'); } },
    clear: { does: 'empty this console', use: 'clear', run: () => { log.replaceChildren(); } },
  };
  let pace = 1;

  function find(name) {
    name = name.toLowerCase();
    return Object.entries(commands).find(([n, c]) => n === name || c.also?.includes(name));
  }

  async function run(text) {
    say(`> ${text}`, 'asked');
    const [name, ...words] = text.replace(/^\//, '').trim().split(/\s+/);
    try {
      // Plain words are for Claude, once this browser has the passcode.
      if (!find(name) && !text.startsWith('/') && world.talk?.known()) {
        const answer = await world.talk.command(text.split(/\s+/));
        if (answer) say(answer);
        return;
      }
      const [, command] = find(name) ?? wrong(`There is no command called ${name}. Try help.`);
      const answer = await command.run(command.asTyped ? words : words.map((w) => w.toLowerCase()));
      if (answer) say(answer);
    } catch (err) {
      say(err.message, 'wrong');
      if (words.length > 3 && name.toLowerCase() !== 'claude' && world.talk?.known()) say('Meant for Claude? Put claude in front.');
    }
  }

  /** What the line could become: whole lines, best first. */
  function endings(text) {
    text = text.trimStart();
    const slash = text.startsWith('/') ? '/' : '';
    const words = text.slice(slash.length).split(/\s+/);
    const last = words.at(-1).toLowerCase();
    if (words.length === 1) return Object.keys(commands).filter((n) => n.startsWith(last)).map((n) => slash + n);
    // Some names have more than one word.
    const rest = words.slice(1).join(' ').toLowerCase();
    return (find(words[0])?.[1].offers?.() ?? []).filter((o) => o.toLowerCase().startsWith(rest)).map((o) => `${slash}${words[0]} ${o}`);
  }

  let past = [];
  try {
    const kept = JSON.parse(localStorage.getItem('mindtide_console') || '[]');
    if (Array.isArray(kept)) past = kept.filter((t) => typeof t === 'string');
  } catch (_) {}
  let back = 0, draft = '', cycle = null;

  const SHOWN = 9;
  function showHint() {
    const text = line.value.trimStart();
    // Names may have several words: show all but the command.
    const brief = (e) => e.replace(/^\/?\S+ (?=.)/, '');
    if (cycle?.all.length) {
      const from = cycle.at - (cycle.at % SHOWN);
      hint.textContent = (from ? '… ' : '') + cycle.all.slice(from, from + SHOWN).map((e, i) => (from + i === cycle.at ? `[${brief(e)}]` : brief(e))).join('   ') + (cycle.all.length > from + SHOWN ? ' …' : '');
      return;
    }
    if (!text) { hint.textContent = 'help lists the commands · Tab completes · Esc closes'; return; }
    const found = endings(text).filter((e) => e !== text);
    const known = find(text.replace(/^\//, '').split(/\s+/)[0]);
    hint.textContent = found.length ? found.slice(0, SHOWN).map(brief).join('   ') + (found.length > SHOWN ? ' …' : '') : known ? known[1].use : '';
  }

  line.addEventListener('input', () => { cycle = null; back = 0; showHint(); });
  // Keys typed here are not for the game or the menus.
  for (const kind of ['keyup', 'keypress']) line.addEventListener(kind, (e) => e.stopPropagation());
  const onKey = (e) => {
    e.stopPropagation();
    if (e.isComposing) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      world.close();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const text = line.value.trim();
      if (!text) return world.close();
      line.value = '';
      back = 0; cycle = null;
      if (past.at(-1) !== text && !/^\/?claude\s+passcode/i.test(text)) past = [...past, text].slice(-50);
      try { localStorage.setItem('mindtide_console', JSON.stringify(past)); } catch (_) {}
      run(text);
      showHint();
    } else if (e.key === 'Tab') {
      e.preventDefault();
      cycle ??= { all: endings(line.value), at: -1 };
      if (cycle.all.length) {
        cycle.at = (cycle.at + (e.shiftKey ? cycle.all.length - 1 : 1)) % cycle.all.length;
        line.value = cycle.all[cycle.at];
        // One match: the next word can follow at once.
        if (cycle.all.length === 1) { line.value += ' '; cycle = null; }
        showHint();
      }
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      if (back === 0) draft = line.value;
      back = Math.min(past.length, Math.max(0, back + (e.key === 'ArrowUp' ? 1 : -1)));
      line.value = back ? past.at(-back) : draft;
      cycle = null;
      showHint();
    } else if (e.key === 'PageUp' || e.key === 'PageDown') {
      e.preventDefault();
      log.scrollBy(0, (e.key === 'PageUp' ? -1 : 1) * Math.max(40, log.clientHeight - 40));
    }
  };
  try {
    const was = JSON.parse(sessionStorage.getItem('mindtide_console_was'));
    for (const [kind, text] of was?.rows ?? []) say(text, kind);
    line.value = was?.draft ?? '';
  } catch (_) {}
  window.addEventListener('pagehide', remember);
  line.addEventListener('keydown', onKey);
  // A click in the log is for copying from it; a plain one goes on typing.
  box.addEventListener('mouseup', () => { if (getSelection().isCollapsed) line.focus(); });
  // Clicked away from the line? Keys are still for it, except those that copy.
  window.addEventListener('keydown', (e) => {
    if (box.style.display !== 'flex' || document.activeElement === line) return;
    if (e.ctrlKey || e.metaKey || e.altKey || e.key === 'Shift') return;
    line.focus();
    if (e.key.length > 1) onKey(e);
    else e.stopPropagation();
  }, true);

  return {
    say,
    isOpen: () => box.style.display === 'flex',
    show() {
      if (!log.childElementCount) say('Type a command and press Enter. Try: time noon');
      box.style.display = 'flex';
      document.body.classList.add('console-open');
      cycle = null;
      showHint();
      log.scrollTop = log.scrollHeight;
      line.focus();
      line.setSelectionRange(line.value.length, line.value.length);
    },
    hide() { box.style.display = 'none'; document.body.classList.remove('console-open'); line.blur(); },
  };
}
