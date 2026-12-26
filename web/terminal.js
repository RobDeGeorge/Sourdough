// A box to type in, with a log above it: the console (T) and the Claude terminal
// (Enter) are one each. What was typed, half typed and answered is still there
// after closing it, and after going to a new version.

/** `run(text)` may answer with words, or throw to say what is wrong. */
export function makeTerminal({ id, hello, idle, run, close, use = () => undefined, endings = () => [], secret = () => false, follow = false }) {
  const box = document.getElementById(id);
  const log = document.getElementById(`${id}-log`);
  const line = document.getElementById(`${id}-line`);
  const hint = document.getElementById(`${id}-hint`);

  // What is secret goes into neither memory.
  const remember = () => {
    const rows = [...log.children].slice(-80).map((r) => [r.className, r.textContent]).filter(([kind]) => kind !== 'asked hidden');
    try { sessionStorage.setItem(`mindtide_${id}_was`, JSON.stringify({ rows, draft: secret(line.value) ? '' : line.value })); } catch (_) {}
  };
  const say = (text, kind = '') => {
    // Somebody reading further up is left there.
    const below = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
    const row = document.createElement('div');
    row.className = kind;
    row.textContent = text; // never as HTML: it repeats what was typed
    log.append(row);
    while (log.childElementCount > 200) log.firstElementChild.remove();
    if (follow) { if (below || kind.startsWith('asked')) log.scrollTop = log.scrollHeight; return; }
    // A long answer is read from its top.
    const asked = [...log.children].findLast((r) => r.classList.contains('asked'));
    log.scrollTop = Math.min(log.scrollHeight, asked?.offsetTop ?? log.scrollHeight);
    if (log.scrollHeight - log.scrollTop > log.clientHeight + 4) hint.textContent = 'There is more: PageDown and PageUp scroll';
  };
  let past = [];
  try {
    const kept = JSON.parse(localStorage.getItem(`mindtide_${id}`) || '[]');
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
    if (!text) { hint.textContent = idle(); return; }
    const found = endings(text).filter((e) => e !== text);
    const known = use(text.replace(/^\//, '').split(/\s+/)[0]);
    hint.textContent = found.length ? found.slice(0, SHOWN).map(brief).join('   ') + (found.length > SHOWN ? ' …' : '') : known ?? '';
  }

  line.addEventListener('input', () => { cycle = null; back = 0; showHint(); });
  // Keys typed here are not for the game or the menus.
  for (const kind of ['keyup', 'keypress']) line.addEventListener(kind, (e) => e.stopPropagation());
  const onKey = (e) => {
    e.stopPropagation();
    if (e.isComposing) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const text = line.value.trim();
      if (!text) return close();
      const hidden = secret(text);
      line.value = '';
      back = 0; cycle = null;
      if (past.at(-1) !== text && !hidden) past = [...past, text].slice(-50);
      try { localStorage.setItem(`mindtide_${id}`, JSON.stringify(past)); } catch (_) {}
      submit(text, hidden);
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
    const was = JSON.parse(sessionStorage.getItem(`mindtide_${id}_was`));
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

  async function submit(text, hidden) {
    say(`> ${hidden ? '••••••' : text}`, hidden ? 'asked hidden' : 'asked');
    try {
      const answer = await run(text);
      if (answer) say(answer);
    } catch (err) {
      say(err.message, 'wrong');
    }
  }

  return {
    say,
    submit: (text) => submit(text, secret(text)),
    empty: () => log.replaceChildren(),
    isOpen: () => box.style.display === 'flex',
    show() {
      if (!log.childElementCount) say(hello);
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
