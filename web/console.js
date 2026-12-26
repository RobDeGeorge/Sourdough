// The console: T opens it, Enter runs a line, Esc or an empty line closes it.
// `index.html` hands over what the commands may touch, as `world`.

const HOURS = { midnight: 0, night: 23, dawn: 5.5, sunrise: 6, morning: 8, day: 11, noon: 12, midday: 12, afternoon: 15, evening: 18, sunset: 18.5, dusk: 19 };
const THINGS = ['crate', 'barrel', 'bucket', 'lantern', 'float', 'stick'];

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

  const say = (text, kind = '') => {
    const row = document.createElement('div');
    row.className = kind;
    row.textContent = text; // never as HTML: it repeats what was typed
    log.append(row);
    while (log.childElementCount > 200) log.firstElementChild.remove();
    // A long answer is read from its top.
    const asked = [...log.children].findLast((r) => r.className === 'asked');
    log.scrollTop = Math.min(log.scrollHeight, asked?.offsetTop ?? log.scrollHeight);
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

  const commands = {
    help: { does: 'list the commands, or explain one', use: 'help [command]', offers: () => Object.keys(commands),
      run: ([name]) => {
        if (name) {
          const [found, c] = find(name) ?? wrong(`There is no command called ${name}.`);
          return `${c.use}\n  ${c.does}${c.also ? `\n  also: ${c.also.join(', ')}` : ''}${found === 'time' ? `\n  names: ${Object.keys(HOURS).join(', ')}` : ''}`;
        }
        const wide = Math.max(...Object.values(commands).map((c) => c.use.length)) + 2;
        return Object.values(commands).map((c) => c.use.padEnd(wide) + c.does).join('\n');
      } },
    time: { does: 'see or set the time of day', use: 'time [noon | 7:30 | 9pm | +2]', offers: () => [...Object.keys(HOURS), 'stop', 'go'],
      run: (words) => {
        if (words[0] === 'set') words = words.slice(1);
        if (!words.length) return `It is ${clockFace(world.hour())}.`;
        if (words[0] === 'stop') return commands.day.run(['stop']);
        if (words[0] === 'go') return commands.day.run(['48']);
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
        return n ? `A day lasts ${n} minutes.` : 'Time stands still.';
      } },
    night: { does: 'which night it is, or go to it: the moons differ every night', use: 'night [1 to 9999]', offers: () => ['1', '7', '10'],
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
    tp: { does: 'go to a place, or to x y z', use: 'tp <place | x y z>', also: ['go', 'goto', 'teleport'], offers: () => Object.keys(world.places()),
      run: (words) => {
        if (!words.length) return `Places: ${Object.keys(world.places()).join(', ') || 'none here'}.`;
        const place = world.places()[words.join(' ').toLowerCase()];
        if (place) {
          world.send({ type: 'teleport', pos: place.pos, target: place.target, walk: true });
          return `At the ${words.join(' ').toLowerCase()}.`;
        }
        if (words.length !== 3) wrong(`I know these places: ${Object.keys(world.places()).join(', ') || 'none here'}. Or give x y z.`);
        const hud = world.hud() ?? wrong('Not in the world yet.');
        // ~ is where you are, ~5 is five metres on.
        const pos = words.map((w, i) => (w[0] === '~' ? hud.pos[i] + (w.length > 1 ? number(w.slice(1), 'Each') : 0) : number(w, 'Each')));
        const target = pos.map((v, i) => v + hud.target[i] - hud.pos[i]);
        world.send({ type: 'teleport', pos, target, walk: hud.mode !== 'Free-Fly' });
        return `At ${pos.map((v) => v.toFixed(1)).join(' ')}.`;
      } },
    pos: { does: 'where you are', use: 'pos', also: ['where'], run: () => {
      const hud = world.hud() ?? wrong('Not in the world yet.');
      return `${hud.pos.map((v) => v.toFixed(1)).join(' ')}, ${hud.mode}`;
    } },
    spawn: { does: 'back to where you arrived', use: 'spawn', also: ['home'], run: () => { world.send({ type: 'return_to_spawn' }); return 'Back at the start.'; } },
    travel: { does: 'go to another area', use: 'travel <area>', offers: () => Object.keys(world.areas()),
      run: ([id]) => {
        const all = Object.keys(world.areas());
        if (!all.includes(id)) wrong(`Areas: ${all.join(', ')}.`);
        world.close();
        world.send({ type: 'travel', area: id });
      } },
    bring: { does: `fetch a ${THINGS.slice(0, -1).join(', ')} or ${THINGS.at(-1)}`, use: 'bring <thing>', also: ['give', 'summon'], offers: () => THINGS,
      run: ([what]) => {
        const name = what?.toLowerCase().replace(/s$/, '');
        if (!THINGS.includes(name)) wrong(`I can bring: ${THINGS.join(', ')}.`);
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
    note: { does: 'leave a note here for whoever is building', use: 'note <words>', run: (words) => (words.length ? world.note(words.join(' ')) : wrong('Write something after it: note this step is too high')) },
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
      const [, command] = find(name) ?? wrong(`There is no command called ${name}. Try help.`);
      const answer = await command.run(words);
      if (answer) say(answer);
    } catch (err) {
      say(err.message, 'wrong');
    }
  }

  /** What the line could become: whole lines, best first. */
  function endings(text) {
    const slash = text.startsWith('/') ? '/' : '';
    const words = text.slice(slash.length).split(/\s+/);
    const last = words.at(-1).toLowerCase();
    if (words.length === 1) return Object.keys(commands).filter((n) => n.startsWith(last)).map((n) => slash + n);
    if (words.length > 2) return [];
    return (find(words[0])?.[1].offers?.() ?? []).filter((o) => o.toLowerCase().startsWith(last)).map((o) => `${slash}${words[0]} ${o}`);
  }

  let past = [];
  try {
    const kept = JSON.parse(localStorage.getItem('mindtide_console') || '[]');
    if (Array.isArray(kept)) past = kept.filter((t) => typeof t === 'string');
  } catch (_) {}
  let back = 0, draft = '', cycle = null;

  function showHint() {
    const text = line.value;
    if (!text.trim()) { hint.textContent = 'help lists the commands · Tab completes · Esc closes'; return; }
    const found = endings(text).filter((e) => e !== text);
    const known = find(text.replace(/^\//, '').split(/\s+/)[0]);
    hint.textContent = found.length ? found.slice(0, 9).map((e) => e.split(' ').at(-1)).join('   ') : known ? known[1].use : '';
  }

  line.addEventListener('input', () => { cycle = null; back = 0; showHint(); });
  // Keys typed here are not for the game or the menus.
  for (const kind of ['keyup', 'keypress']) line.addEventListener(kind, (e) => e.stopPropagation());
  line.addEventListener('keydown', (e) => {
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
      if (past.at(-1) !== text) past = [...past, text].slice(-50);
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
        if (cycle.all.length === 1) { line.value += ' '; cycle = null; showHint(); }
      }
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      if (back === 0) draft = line.value;
      back = Math.min(past.length, Math.max(0, back + (e.key === 'ArrowUp' ? 1 : -1)));
      line.value = back ? past.at(-back) : draft;
      cycle = null;
      showHint();
    }
  });

  return {
    say,
    isOpen: () => box.style.display === 'flex',
    show() {
      if (!log.childElementCount) say('Type a command and press Enter. Try: time noon');
      box.style.display = 'flex';
      line.value = '';
      back = 0; cycle = null;
      showHint();
      log.scrollTop = log.scrollHeight;
      line.focus();
    },
    hide() { box.style.display = 'none'; line.blur(); },
  };
}
