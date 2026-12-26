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

export function makePlace(box) {
  const canvas = box.querySelector('canvas');
  const numbers = box.querySelector('#place-numbers');
  const g = canvas.getContext('2d');
  let shown = false, last = null, drawn = '';

  function draw() {
    if (!shown || !last) return;
    const turn = heading(last);
    const text = `${compass(turn).padEnd(8)}${whereabouts(last)}`;
    const now = `${turn.toFixed(1)}${text}`;
    if (now === drawn) return; // standing still costs nothing
    drawn = now;
    numbers.textContent = text;
    // A strip of the horizon, 120 degrees of it.
    const { width, height } = canvas;
    g.clearRect(0, 0, width, height);
    g.textAlign = 'center';
    g.shadowColor = '#000';
    g.shadowBlur = 5;
    g.lineWidth = 2;
    for (let mark = Math.ceil((turn - 60) / 15) * 15; mark <= turn + 60; mark += 15) {
      const x = width / 2 + (mark - turn) / 120 * width;
      const at = (mark + 360) % 360;
      g.globalAlpha = Math.max(0, 1 - ((mark - turn) / 60) ** 4);
      const point = at % 45 === 0;
      g.strokeStyle = g.fillStyle = at % 90 === 0 ? '#ffcd75' : '#eceaf6';
      g.beginPath();
      g.moveTo(x, height);
      g.lineTo(x, height - (point ? 16 : 8));
      g.stroke();
      if (point) {
        g.font = `${at % 90 === 0 ? 26 : 20}px ui-monospace, Menlo, Consolas, monospace`;
        g.fillText(LETTERS[at / 45], x, height - 24);
      }
    }
    g.globalAlpha = 1;
    g.fillStyle = '#ffcd75';
    g.beginPath();
    g.moveTo(width / 2 - 7, 0); g.lineTo(width / 2 + 7, 0); g.lineTo(width / 2, 10);
    g.fill();
  }

  return {
    show(on) { shown = on; drawn = ''; box.style.display = on ? 'block' : 'none'; draw(); },
    turnTo(hud) { last = hud; draw(); },
  };
}
