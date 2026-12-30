// Puts the warehouse of Last Boat together out of the slimmed models: scene.glb, layout.json, orders.json and the credits.
//   node build.mjs <folder with the slimmed models> <assets/areas/last_boat>
// x runs north, z east, y up, as everywhere here. Afterwards reach.py works out the shadows of the lamps.
import fs from 'fs';
import path from 'path';
import { Document, NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import { dedup, getBounds, mergeDocuments, prune, transformPrimitive, unpartition } from '@gltf-transform/functions';

const [, , from, to] = process.argv;
const here = path.dirname(new URL(import.meta.url).pathname);
const models = JSON.parse(fs.readFileSync(path.join(here, 'models.json')));
const io = new NodeIO().registerExtensions(ALL_EXTENSIONS);

/** How high the floor lies above the middle level of the sea: the slab is 1.3 m thick and stands in the water. */
const FLOOR = 1.6;
const doc = new Document();
const scene = doc.createScene('Scene');
const meshes = {}, box = {};
const solids = {}, solid_as = {}, shells = {}, lights = [];
const round = (v) => Math.round(v * 1e4) / 1e4;

for (const { name } of models) {
  const one = await io.read(path.join(from, `${name}.glb`));
  const { min, max } = getBounds(one.getRoot().listScenes()[0]);
  box[name] = { min, max, size: max.map((v, i) => v - min[i]) };
  // Names of materials mean something to the game (painted.rs): these mean nothing.
  one.getRoot().listMaterials().forEach((m, i) => {
    m.setName(`NV_${name}_${i}`);
    for (const extra of ['KHR_materials_transmission', 'KHR_materials_ior', 'KHR_materials_volume']) m.setExtension(extra, null);
  });
  const nodes = one.getRoot().listNodes().filter((n) => n.getMesh());
  // One mesh with all its pieces, where they belong.
  const mesh = one.createMesh(name);
  for (const node of nodes) for (const piece of node.getMesh().listPrimitives()) {
    const own = piece.clone();
    for (const kind of own.listSemantics()) own.setAttribute(kind, own.getAttribute(kind).clone());
    transformPrimitive(own, node.getWorldMatrix());
    mesh.addPrimitive(own);
  }
  // Each part of a rack is solid as one shelf or one end, and there are fewer materials than that.
  const parts = { rack2: 4, rack3: 5 }[name] ?? 0;
  while (mesh.listPrimitives().length < parts) {
    const whole = mesh.listPrimitives().sort((a, b) => b.getIndices().getCount() - a.getIndices().getCount())[0];
    const all = whole.getIndices().getArray(), cut = Math.floor(all.length / 6) * 3, rest = whole.clone();
    const index = (array) => one.createAccessor().setType('SCALAR').setArray(array).setBuffer(one.getRoot().listBuffers()[0]);
    whole.setIndices(index(all.slice(0, cut)));
    mesh.addPrimitive(rest.setIndices(index(all.slice(cut))));
  }
  meshes[name] = mergeDocuments(doc, one).get(mesh);
}
for (const s of doc.getRoot().listScenes()) if (s !== scene) s.dispose();
for (const n of doc.getRoot().listNodes()) n.dispose();

const used = {};
/** Stands a model somewhere: x, height over the floor, z, degrees round the upright. */
function put(model, x, y, z, turn = 0, { name, solid, shell, size = 1, tilt } = {}) {
  used[model] = (used[model] ?? 0) + 1;
  name ??= `${model}_${used[model]}`;
  const h = (turn * Math.PI) / 360;
  const node = doc.createNode(name).setMesh(meshes[model]).setTranslation([x, y + FLOOR, z]).setRotation(tilt ?? [0, Math.sin(h), 0, Math.cos(h)]);
  if (size !== 1) node.setScale([size, size, size]);
  scene.addChild(node);
  if (solid) solids[name] = solid;
  if (shell) solid_as[name] = shell;
  return name;
}

/** Boxes that are solid right through, one to each part of the model: with `HULL`. A shell of triangles lets small things
 *  fall through once they are quick. */
const blocks = (name, ...boxes) => shells[name] = boxes.map((one) => shell(name, one)[0]);
/** A plain shape to be solid as: boxes, each from one corner to the other. */
function shell(name, ...boxes) {
  const points = [], faces = [];
  for (const [[x0, y0, z0], [x1, y1, z1]] of boxes) {
    const n = points.length;
    for (let i = 0; i < 8; i++) points.push([i & 1 ? x1 : x0, i & 2 ? y1 : y0, i & 4 ? z1 : z0].map(round));
    faces.push(...[[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]].map((f) => f.map((k) => k + n)));
  }
  return shells[name] = [{ points, faces }];
}
const NONE = { shape: 'none' }, HULL = { shape: 'hull' };

/** Something to carry, of so many kilograms: `let_go` in loose.rs reckons a thing as two thirds of its box. */
function loose(model, x, y, z, turn, kg, more = {}) {
  const [a, b, c] = box[model].size.map((v) => v * (more.size ?? 1));
  return put(model, x, y + 0.015, z, turn, { ...more, solid: { shape: 'loose', density: Math.round(kg / (a * b * c * 0.66)) } });
}

// The building: six bays by five, a pillar in some of them.
blocks('Plain_Bay', [[0, -1.3, 0], [5, 0, 5]], [[0, 4.5, 0], [5, 5.58, 5]]);
blocks('Plain_Pillar', [[0, -1.3, 0], [5, 0, 5]], [[0, 4.5, 0], [5, 5.58, 5]], [[2.19, 0, 2.19], [2.79, 4.5, 2.79]]);
for (let i = 0; i < 6; i++) for (let j = 0; j < 5; j++) {
  const pillar = j % 2 === 0 && (i === 1 || i === 3 || (i === 5 && j !== 2));
  put(pillar ? 'bay_column' : 'bay', -15 + i * 5, 0, -12.5 + j * 5, 0, { solid: HULL, shell: pillar ? 'Plain_Pillar' : 'Plain_Bay' });
}

// Wire mesh all round, but for the gate where the boat lies.
blocks('Plain_Fence', [[-0.07, 0, -0.05], [2.61, 3.07, 0.05]]);
const WIDE = 2.61;
for (const side of [-12.1, 12.1]) for (let k = 0; k < 11; k++) put('fence', -14.45 + k * WIDE, 0, side, 0, { solid: HULL, shell: 'Plain_Fence' });
for (const [side, gate] of [[-14.4, false], [14.4, true]]) for (let k = 0; k < 9; k++) {
  if (gate && k >= 3 && k <= 5) continue;
  put('fence', side, 0, -11.75 + (k + 1) * WIDE, 90, { solid: HULL, shell: 'Plain_Fence' });
}
blocks('Plain_Rail', [[-1.39, 0, -0.08], [1.39, 1.01, 0.08]]);
for (const z of [-2.45, 0.35 + 2.1]) put('guardrail', 14.4, 0, z, 90, { solid: HULL, shell: 'Plain_Rail' });

// Four rows of racks, A to D, with a way through B and C.
const LEVELS = { rack2: [0.5, 2.51], rack3: [0.5, 1.63, 2.38] };
for (const [model, deep] of [['rack2', 0.53], ['rack3', 1.03]]) {
  const shelves = LEVELS[model].map((y) => [[-1.95, y - 0.12, -deep + 0.05], [1.95, y, deep - 0.05]]);
  blocks(`Plain_${model}`, ...shelves, [[-2, 0, -deep], [-1.92, 3.01, deep]], [[1.92, 0, -deep], [2, 3.01, deep]]);
}
const ROWS = { A: [-7, 'rack3'], B: [-3.5, 'rack2'], C: [3.5, 'rack2'], D: [7, 'rack3'] };
const ALONG = [-11.5, -7.4, -3.3, 0.8];
const racks = {};
for (const [row, [z, model]] of Object.entries(ROWS)) ALONG.forEach((x, k) => {
  const name = `${row}${k + 1}`;
  if (name === 'B3' || name === 'C2') return;
  racks[name] = { x, z, model };
  put(model, x, 0, z, 0, { name: `Rack_${name}`, solid: HULL, shell: `Plain_${model}` });
});
/** A place on a rack: which shelf from below, so far from its middle, and how far to the aisle, -1 to 1. */
function on(rack, level, dx, side = 0) {
  const { x, z, model } = racks[rack];
  return [x + dx, LEVELS[model][level], z + side * (model === 'rack3' ? 0.8 : 0.3)];
}

// What stands on them and stays there.
for (const [rack, model, level, dx, turn] of [
  ['A1', 'load_big', 0, -1.1, 0], ['A1', 'load_strapped', 2, 0.9, 90], ['A2', 'load_strapped', 0, 0.9, 0], ['A3', 'load_big', 0, -1.0, 90], ['A3', 'load_strapped', 1, 1.1, 0],
  ['A4', 'load_strapped', 0, 1.1, 90], ['A4', 'load_big', 2, 1.0, 0], ['B1', 'load_cartons', 0, 1.1, 0], ['B2', 'load_cartons', 0, -1.1, 180], ['B4', 'load_strapped', 1, 1.2, 0],
  ['C1', 'load_cartons', 0, -1.1, 0], ['C1', 'load_big', 1, -1.1, 90], ['C3', 'load_cartons', 0, 1.1, 90], ['C4', 'load_strapped', 0, 1.2, 0],
  ['D1', 'load_strapped', 0, 0.9, 90], ['D1', 'load_big', 2, -0.9, 0], ['D2', 'load_big', 0, -1.1, 0], ['D3', 'load_strapped', 0, -1.1, 0], ['D3', 'load_big', 2, 1.0, 0], ['D4', 'load_big', 0, 1.0, 90],
]) {
  const [x, y, z] = on(rack, level, dx);
  put(model, x, y, z, turn, { solid: HULL });
}

// Ways up: each of these stands against a rack whose top shelf holds something.
shell('Plain_Steps', [[-0.33, 0, 0.13], [0.33, 0.25, 0.39]], [[-0.33, 0, -0.11], [0.33, 0.5, 0.13]], [[-0.33, 0, -0.38], [0.33, 0.76, -0.11]]);
put('steps', -7.4, 0, -2.5, 0, { shell: 'Plain_Steps' });
put('steps', -3.3, 0, 2.5, 180, { shell: 'Plain_Steps' });
put('load_cartons', -11.4, 0, 4.6, 0, { solid: HULL });
put('load_cartons', 3.45, 0, -3.5, 90, { solid: HULL });
put('load_cartons', -13.75 + 0.4, 0, -10.2, 0, { solid: HULL });

// The dock.
// Six of them, edge to edge: wide enough to throw at.
for (const x of [8.17, 9, 9.83]) for (const z of [-0.615, 0.615]) put('pallet', x, 0, z, 90, { solid: HULL });
for (const [x, z, turn] of [[5, -4, 0], [5, 4, 0], [5, 4, 90], [12.85, 4, 90]]) put('tape', x, 0.004, z, turn, { solid: NONE });
put('order_picker', 7.6, 0, -8.6, 60);
put('pallet_jack', 7.2, 0, 7.4, 215, { solid: HULL });
put('load_big', 11.9, 0, 8.6, 0, { solid: HULL });
put('load_cartons', 10.3, 0, 10.6, 90, { solid: HULL });
put('load_strapped', 11.8, 0, 10.7, 90, { solid: HULL });
put('load_strapped', 11.9, 0.68, 8.6, 90, { solid: HULL });
put('dumpster', 13.3, 0, -10.4, -90, { solid: HULL });
put('bench', 13.7, 0, -6.6, 90);
put('crate', 13.65, 0.99, -7.3, 95, { solid: HULL });
put('crate', 13.7, 0.35, -6.2, 80, { solid: HULL });
put('wall_clock', 13.75, 0.985, -5.85, 200, { solid: NONE });
for (const [x, z] of [[5.0, 11.2], [5.5, 11.35], [5.25, 10.75]]) put('drum', x, 0, z, x * 90, { solid: HULL });
for (const [x, z, n] of [[-13.6, 10.8, 3], [-10.2, -11.2, 4], [1.2, 11.2, 5]]) for (let k = 0; k < n; k++) put('pallet', x, k * 0.209, z, k * 3 - 4, { solid: HULL });
for (const z of [-2.0, 2.0]) put('exit_sign', 2.8 - 0.01, 2.6, z / 20, 0, { solid: NONE });
put('siren', 2.79, 3.3, 0, 0, { solid: NONE });
put('siren', 12.79, 3.0, -10, 0, { solid: NONE });

// Boxes one can knock over, carry and throw. Nobody has ordered them.
const CARTONS = [[4.2, 0, 6.0, 10], [4.25, 0.195, 6.02, 24], [4.7, 0, 6.2, 80], [-13.2, 0, 1.0, 5], [-13.2, 0.195, 1.0, 12], [-13.25, 0.39, 1.02, 3], [-12.7, 0, 1.2, 60], [6.0, 0, -5.0, 30], [6.5, 0, -5.2, 75], [12.0, 0, 5.3, 15], [12.02, 0.195, 5.3, 20]];
for (const [x, y, z, turn] of CARTONS) loose('carton_flat', x, y, z, turn, 3.5, { size: 1.6 });
for (const [rack, level, dx, side, turn] of [['A1', 1, 1.2, 0.8, 90], ['A1', 1, 0.8, 0.8, 84], ['A2', 1, -1.3, 0.7, 95], ['A4', 1, -1.4, 0.8, 90], ['B1', 0, -1.4, 0.2, 90], ['B4', 0, 1.4, 0, 88], ['C3', 0, -1.4, 0, 92], ['C4', 1, 1.4, 0, 90], ['D2', 1, 1.3, -0.8, 90], ['D3', 1, -1.4, -0.7, 93], ['D4', 1, 1.4, -0.8, 88], ['D4', 1, 1.0, -0.8, 90]]) loose('carton_label', ...on(rack, level, dx, side), turn, 3, { size: 1.9 });
for (const [x, z] of [[4.6, -4.4], [4.6, 4.4], [13.2, 3.0], [13.2, -3.0]]) loose('cone', x, 0, z, x * 40, 1.5, { size: 2 });

// The stock: what may be ordered, and what looks very much like it.
const STOCK = {
  corn_flakes: ['Heartwood corn flakes', 0.5, ['B4', 0, -0.9, -1], 90],
  milk: ['Yellow milk carton', 1.0, ['B4', 0, 0.3, 1], 20],
  orange_juice: ['Orange juice', 1.0, ['C4', 0, -0.6, -1], 100],
  green_kettle: ['Green kettle', 1.4, ['A2', 1, 0.4, 1], 40],
  teapot: ['White teapot', 0.8, ['D3', 1, 0.7, -1], 120],
  bread_book: ['The World of Bread (book)', 0.9, ['C3', 0, -0.4, -0.6], 90],
  tire: ['Car tire', 9, ['D2', 1, -0.6, -0.3], 90],
  hammer: ['Claw hammer', 0.6, ['A3', 1, -0.7, 1], 15],
  vise: ['Blue bench vise', 11, ['C1', 0, 1.0, -0.4], 200],
  extinguisher: ['Fire extinguisher', 6, ['D1', 1, -0.5, -1], 0],
  headphones: ['Headphones', 0.3, ['A1', 2, -0.9, 0.9], 70],
  puzzle_cube: ['Puzzle cube', 0.15, ['C1', 0, 0.2, 0.9], 30],
  alarm_clock: ['Brass alarm clock', 0.6, ['D4', 2, -0.4, -1], 90],
  nvidia_cube: ['NVIDIA cube', 0.4, ['B2', 1, 0.7, 0], 25],
  chips: ['Bag of red chips', 0.2, ['B1', 0, -0.5, -0.9], 90],
  sourdough: ['Round sourdough loaf', 0.8, ['C3', 1, 0.0, 0], 60],
  tin_loaf: ['Tin-baked sourdough', 0.8, ['B1', 1, 0.6, 0], 10],
  tomato_soup: ['Blue can of tomato soup', 0.45, ['A4', 1, 0.2, 1], 200],
  frying_pan: ['Green frying pan', 1.2, ['D2', 1, 0.7, 0.9], 160],
  toaster: ['Toaster', 1.8, ['B2', 0, 0.8, 0.7], 5],
  berry_cereal: ['WildBerry cereal', 0.4, ['B4', 0, -0.3, -1], 90],
  noodle_soup: ['Chicken noodle soup', 0.45, ['A4', 1, 0.6, 1], 170],
  ketchup: ['Ketchup', 0.5, ['C4', 0, 0.0, -1], 90],
  black_kettle: ['Black kettle', 1.4, ['A2', 1, 0.95, 1], 300],
  mallet: ['Rubber mallet', 0.7, ['A3', 1, 0.0, 1], 10],
  paddle: ['Table tennis bat', 0.2, ['D3', 1, 0.1, -1], 30],
  wheel: ['Steering wheel', 2.2, ['D1', 1, 0.6, -0.8], 0],
};
for (const [model, [, kg, place, turn]] of Object.entries(STOCK)) loose(model, ...on(...place), turn, kg, { name: `Stock_${model}` });

// Lamps, one of them tired.
let k = 0;
const lamp = (x, z, watts, color = [1.0, 0.93, 0.8]) => {
  put('lamp', x, 4.2, z, 0, { solid: NONE });
  lights.push({ name: `ceiling_${++k}`, pos: [x, FLOOR + 3.8, z], color, watts: watts * 1.8, embers: 0, flicker: k === 7 ? 0.8 : 0, fixed: true, swings: false, electric: true });
};
for (const x of [-11.5, -5.35, 0.8]) for (const z of [-10.4, -5.25, 0, 5.25, 10.4]) lamp(x, z, z ? 74 : 60);
lamp(9, 0, 130);
lamp(7.5, -8.4, 74);
lamp(12.4, -5.6, 60);
lamp(7.5, 8.4, 74);
lamp(12.5, 9.5, 50);

// The sea: only a net of points that know how deep it is; the game makes water of it.
{
  const cuts = [];
  for (let v = -360; v < 360; v += Math.abs(v) < 60 ? 3 : 12) cuts.push(v);
  cuts.push(360);
  const n = cuts.length, points = [], normals = [], colours = [], faces = [];
  for (const z of cuts) for (const x of cuts) (points.push(x, 0, z), normals.push(0, 1, 0), colours.push(65535, 65535, 0, 65535));
  for (let j = 0; j + 1 < n; j++) for (let i = 0; i + 1 < n; i++) {
    const a = j * n + i;
    faces.push(a, a + n, a + 1, a + 1, a + n, a + n + 1);
  }
  const buffer = doc.getRoot().listBuffers()[0];
  const list = (type, array, normal = false) => doc.createAccessor().setType(type).setArray(array).setNormalized(normal).setBuffer(buffer);
  const water = doc.createPrimitive().setMaterial(doc.createMaterial('Sea').setDoubleSided(true)).setIndices(list('SCALAR', new Uint32Array(faces)))
    .setAttribute('POSITION', list('VEC3', new Float32Array(points))).setAttribute('NORMAL', list('VEC3', new Float32Array(normals))).setAttribute('COLOR_0', list('VEC4', new Uint16Array(colours), true));
  scene.addChild(doc.createNode('Sea_Far').setMesh(doc.createMesh('Sea_Far').addPrimitive(water)));
  solids.Sea_Far = NONE;
}

for (const e of doc.getRoot().listExtensionsUsed()) if (/transmission|ior|volume/.test(e.extensionName)) e.dispose();
await doc.transform(dedup(), prune({ keepAttributes: true }), unpartition());
fs.mkdirSync(to, { recursive: true });
await io.write(path.join(to, 'scene.glb'), doc);

const eye = FLOOR + 1.68;
const layout = {
  bounds: { min_x: -15, max_x: 15, min_z: -12.5, max_z: 12.5 },
  spawns: { start: { pos: [12.4, FLOOR, 0.9], facing: [-1, -0.08, -0.12] } },
  lights, beacons: [], interactables: [], solids, shells, solid_as,
};
const write = (file, value) => fs.writeFileSync(path.join(to, file), JSON.stringify(value, null, file === 'layout.json' ? 0 : 1) + '\n');
write('layout.json', layout);
write('places.json', { places: {
  gate: { pos: [12.4, eye, 0.9], target: [6, eye - 0.5, 0] },
  bench: { pos: [11.6, eye, -5], target: [13.7, eye - 0.7, -6.6] },
  racks: { pos: [3.6, eye, 0.2], target: [-8, eye, -2] },
} });
write('area.json', {
  name: 'Last Boat', water_level_y: 0, edge_margin: 0.8, own_body: false, hour: 23,
  look: { lamp_glow: 0.006, haze: 0.003 },
  house: { middle: [0, 0], turn: 0, size: [30, 25], floor: FLOOR - 0.1, ceiling: FLOOR + 4.55, rooms: [[0, 30, 0, 25]] },
});
const items = (...names) => names.map((n) => {
  if (!STOCK[n]) throw new Error(n);
  return `Stock_${n}`;
});
write('orders.json', {
  _about: 'What the boat wants, order by order: src/world/last_boat.rs. Change a number and start the game again; nothing is compiled. scripts/last_boat/build.mjs writes this file.',
  pallet: { middle: [9, FLOOR + 0.8, 0], half: [1.24, 0.75, 1.22] },
  wrong: 8, item: 10, second: 1,
  says: Object.fromEntries(Object.entries(STOCK).map(([n, [says]]) => [`Stock_${n}`, says])),
  orders: [
    { name: 'Breakfast for the crew', seconds: 90, items: items('corn_flakes', 'milk', 'orange_juice') },
    { name: 'Tea for two', seconds: 90, items: items('green_kettle', 'teapot', 'bread_book') },
    { name: 'The engine room', seconds: 110, items: items('hammer', 'tire', 'vise', 'extinguisher') },
    { name: 'The night watch', seconds: 120, items: items('headphones', 'puzzle_cube', 'alarm_clock', 'nvidia_cube', 'chips') },
    { name: 'Sourdough, or no breakfast', seconds: 130, items: items('sourdough', 'tin_loaf', 'tomato_soup', 'frying_pan', 'toaster') },
  ],
});
fs.writeFileSync(path.join(to, 'CREDITS.md'), `# Where the things in Last Boat come from

Every model here is by **NVIDIA**, from [SimReady Assets](https://huggingface.co/datasets/nvidia/simready-assets), under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). They came as GLB files from [horrd.com/nvidia](https://horrd.com/nvidia), which had
turned them from OpenUSD into glTF, thinned out the meshes and brought the materials to glTF's.
**Changed here:** fewer triangles, smaller pictures (JPEG), materials renamed and see-through ones made solid, cartons and cones made larger, all put
together in one scene. No endorsement by NVIDIA or Horrd is implied.

| model | package | revision |
|---|---|---|
${models.filter((m) => used[m.name]).map((m) => `| [${m.title}](https://horrd.com/nvidia/?asset=${m.id}) | [${m.package}](https://huggingface.co/datasets/nvidia/simready-assets/tree/${m.revision}/${m.package}) | ${m.revision.slice(0, 12)} |`).join('\n')}

The sea, the sky, the light and every sound are made by the engine while one plays. Nothing in this folder comes from anywhere else.
`);
const idle = models.filter((m) => !used[m.name]).map((m) => m.name);
console.log(Object.values(used).reduce((a, b) => a + b), 'things,', (fs.statSync(path.join(to, 'scene.glb')).size / 1e6).toFixed(1), 'MB', idle.length ? `not used: ${idle}` : '');
