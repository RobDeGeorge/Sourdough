// Where you are and which way you look. One set of axes for everything: x runs
// north, z runs east (the hills, where the sun comes up), y is height. The sea
// is west.

/** Degrees clockwise from north. */
export const POINTS = { north: 0, northeast: 45, east: 90, southeast: 135, south: 180, southwest: 225, west: 270, northwest: 315,
  n: 0, ne: 45, e: 90, se: 135, s: 180, sw: 225, w: 270, nw: 315 };
const LETTERS = ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'];

export const heading = (hud) => {
  const turn = Math.atan2(hud.target[2] - hud.pos[2], hud.target[0] - hud.pos[0]) * 180 / Math.PI;
  return (turn + 360) % 360;
};
export const compass = (turn) => `${LETTERS[Math.round(turn / 45) % 8]} ${Math.round(turn) % 360}°`;
/** Twelve metres that way, level. */
export const lookTo = (turn) => [12 * Math.cos(turn * Math.PI / 180), 0, 12 * Math.sin(turn * Math.PI / 180)];
const tidy = (v) => (Math.abs(v) < 0.05 ? 0 : v).toFixed(1);
export const whereabouts = (hud) => `x ${tidy(hud.pos[0])}  z ${tidy(hud.pos[2])}  height ${tidy(hud.feet)}`;

// How much of the horizon shows at once, in degrees.
const SEEN = 130;

export function makePlace(box) {
  const strip = box.querySelector('canvas');
  const numbers = box.querySelector('#place-numbers');
  const point = box.querySelector('#place-point');
  const band = strip.parentElement;
  let shown = false, turn = 0, wide = 0, told = '';

  // The whole way round is drawn once, and half as much again on both sides of
  // it. From then on it only slides, which the browser does without drawing.
  function paint() {
    wide = band.clientWidth;
    if (!wide) return;
    const length = (360 + 2 * SEEN) / SEEN * wide, tall = band.clientHeight;
    const fine = Math.min(window.devicePixelRatio || 1, 8000 / length);
    strip.width = Math.round(length * fine);
    strip.height = Math.round(tall * fine);
    strip.style.width = `${length}px`;
    strip.style.height = `${tall}px`;
    const g = strip.getContext('2d');
    g.scale(fine, fine);
    g.textAlign = 'center';
    g.shadowColor = '#000';
    g.shadowBlur = 4 * fine;
    for (let mark = -SEEN; mark <= 360 + SEEN; mark += 5) {
      const at = (mark + 360) % 360;
      const x = (mark + SEEN) / SEEN * wide;
      const main = at % 90 === 0, letter = at % 45 === 0;
      g.fillStyle = main ? '#ffcd75' : '#f4f2fb';
      const high = letter ? 14 : at % 15 === 0 ? 10 : 5;
      g.fillRect(x - 1, tall - high, 2, high);
      if (letter) {
        g.font = `600 ${main ? 27 : 21}px ui-monospace, Menlo, Consolas, monospace`;
        g.fillText(LETTERS[at / 45], x, tall - 21);
      } else if (at % 15 === 0 && wide > 600) {
        g.font = '15px ui-monospace, Menlo, Consolas, monospace';
        g.fillText(at, x, tall - 21);
      }
    }
    slide();
  }

  function slide() {
    if (!shown || !wide) return;
    strip.style.transform = `translate3d(${(wide / 2 - (turn + SEEN) / SEEN * wide).toFixed(2)}px, 0, 0)`;
    const now = compass(turn);
    if (now !== point.textContent) point.textContent = now;
  }

  new ResizeObserver(() => { if (shown && band.clientWidth !== wide) paint(); }).observe(band);

  return {
    show(on) { shown = on; box.style.display = on ? 'block' : 'none'; if (on) paint(); },
    /** Every frame that the view turns. */
    face(degrees) { turn = degrees; slide(); },
    turnTo(hud) {
      const text = whereabouts(hud);
      if (text !== told) numbers.textContent = told = text;
    },
  };
}
