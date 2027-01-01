"""The bare figure for the game's trial `new_bones`: suit, skin where the suit ends, plain eyes, with their weights. Nothing under the suit is written.
export.py [SKIN.npz] -> assets/things/people/islander-<who>.glb (as the makers posed it) and islander-<who>.json (bones, parents, joints; metres, x right, y up, ahead -z).
SKIN.npz: head and body as one skin, and its suit, from blender/people/kit/oneskin.py; the weights come over by its `of` and `by`."""
import json, os, struct, sys, numpy as np
from pathlib import Path
import figure as f
WHO = os.environ.get('WHO', 'mara'); DYE = dict(fisher=(.86, .83, .78), mara=(.155, .094, .058), sailor=(.040, .030, .026))[WHO]; DYE = tuple(map(float, os.environ['DYE'].split(','))) if 'DYE' in os.environ else DYE; NAME = sys.argv[2] if len(sys.argv) > 2 else f'islander-{WHO}'; BASE = NAME.rstrip('0123456789'); FULL = NAME == BASE; assert BASE in (f'islander-{WHO}', f'islander-{WHO}-b'), BASE  # islander-mara3, 9, 25: the light shapes from so many metres on, no json of their own
OUT = Path(__file__).resolve().parents[3] / 'assets/things/people'; pts, B, I = f.pts, f.B, f.I
# Everybody's eyes are at one height in the game (EYE_HEIGHT, src/player): the body is made to fit.
SIZE = 1.62 / ((f.cube('l-eye') + f.cube('r-eye')) / 2)[1]
LIFT = np.zeros(3); W = f.weights(); lost = W.sum(1) < .5; W[np.isnan(W).any(1) | lost] = 0; W[W.sum(1) < .5, I['head']] = 1
W = f.fingers(W); B = B + f.FINGERS; UP, J = dict(f.UP), dict(f.J)
for b in f.FINGERS: n, i, s = b[1], int(b[3]), b[-1]; UP[b] = f'hand_{s}' if i == 1 else f'f{n}_{i - 1}_{s}'; J[b] = f.cube(f'{s}-finger-{n}-{i}')
held = lambda *n: f.W0[:, [I[b] for b in n]].sum(1)
bare = f.BARE; seen = held('head', 'neck_2', 'neck_1', 'hand_l', 'hand_r') > .45; feet = held('foot_l', 'foot_r', 'toe_l', 'toe_r') > .4
skin, shoes = bare[seen[bare].any(1)], bare[feet[bare].any(1)]; suit = f.SUIT
eyes = np.array(f.tri(f.base.faces['helper-l-eye'] + f.base.faces['helper-r-eye'])); W[np.unique(eyes)] = 0; W[np.unique(eyes), I['head']] = 1
front = np.zeros(len(eyes), bool)
for side in (-1, 1):
    m = pts[eyes].mean(1)[:, 0] * side > 0; c = pts[eyes[m]].mean((0, 1)); d = pts[eyes[m]].mean(1) - c; d /= np.linalg.norm(d, axis=1, keepdims=True); front[m] = d @ [0, 0, -1] > .87
far = np.abs(pts[:, 0]) > .3  # what is skin out there is a hand
parts = [('Suit', suit, (.07, .13, .30), .9), ('Skin', skin[~far[skin].all(1)], (.60, .35, .24), .6), ('Hands', skin[far[skin].all(1)], (.60, .35, .24), .55), ('Shoes', shoes, (.045, .035, .03), .8), ('White', eyes[~front], (.75, .73, .70), .3), ('Iris', eyes[front], (.05, .03, .02), .3)]
shade_of = lambda c: c if c.ndim == 2 else c[:, None]  # how light a lock is, or with a tint of its own
normals = None; runs = None; sees = None; face = None; places = np.c_[pts[:, 0] + pts[:, 2], pts[:, 1]] * SIZE; head = None
if len(sys.argv) > 1:
    d = np.load(sys.argv[1]); n = n_skin = len(d['P']); take = lambda of, by: (by[:, :, None] * W[of]).sum(1); low = d['P'][:, 1] < 1.2
    if FULL:
        shift = np.median((d['P'] - (d['by'][:, :, None] * pts[d['of']]).sum(1))[low], 0)  # the head is Jr's, hands and neck are shaped by a few millimetres, the rest is the makers'
        off = np.linalg.norm(d['P'] - shift - (d['by'][:, :, None] * pts[d['of']]).sum(1), axis=1); assert np.median(off[low]) < 1e-6 and off[low].max() < .022, 'made for another body'
    else: shift = np.array(json.load(open(OUT / f'{BASE}.json'))['head'])  # a light shape of the same person lies as the full one does
    of_feet = [I[b] for b in ('foot_l', 'foot_r', 'toe_l', 'toe_r')]; ends = len(pts); 
    # What this one wears, Jr's pieces: CLOTHES=folder. Each says which skin, suit and cloth beneath it nobody sees, and which skin shows where the suit's collar was.
    folder = os.environ.get('CLOTHES'); worn = {q.stem.split('-', 1)[1] + '': np.load(q) for q in sorted(Path(folder).glob(f'{WHO}-*.npz'))} if folder and FULL else {}
    drawn = d['bare'].copy() if 'bare' in d.files else np.ones(len(d['F']), bool); there = np.ones(len(d['suit_F']), bool)
    for c in worn.values(): drawn |= c['show_F']
    for c in worn.values(): drawn &= ~c['hide_F']; there &= ~c['hide_suit_F']
    F = d['F'][drawn]; at = d['hand_U'][drawn]
    shod = (d['by'][:, :, None] * f.W0[d['of']]).sum(1)[:, of_feet].sum(1)[F].max(1) > .4; hand = ~np.isnan(at).any((1, 2))
    # Along the edge of the palm a corner has two places in the picture of the hand: two points then.
    corner = np.c_[F[hand].reshape(-1), np.round(at[hand].reshape(-1, 2) * 16384)]; two, back = np.unique(corner, axis=0, return_inverse=True); palm = two[:, 0].astype(int)
    suit = ends + n; hands = suit + len(d['suit_P']); W = np.r_[W, take(d['of'], d['by']), take(d['suit_of'], d['suit_by'])]; W = np.r_[W, W[ends + palm]]
    pts = np.r_[pts, d['P'] - shift, d['suit_P'] - shift, d['P'][palm] - shift]; normals = np.r_[np.zeros((ends, 3)), d['N'], d['suit_N'], d['N'][palm]]
    own = d['suit_F'][there] + suit; foot = W[own][:, :, of_feet].sum(2).min(1) > .5  # this suit has its feet on
    # Afar everything this one wears is one body, Jr's too: FAR=folder. It takes the place of the suit, and what of it is on the feet is shoes.
    whole_of = Path(os.environ.get('FAR', '')) / f'worn-{WHO}-{NAME[len(BASE):]}.npz'; whole = np.load(whole_of) if not FULL and whole_of.is_file() else None
    parts[:4] = [('Suit', own[~foot], *parts[0][2:]), ('Skin', F[~hand & ~shod] + ends, *parts[1][2:]), ('Hands', back.reshape(-1, 3) + hands, *parts[2][2:]), ('Shoes', np.r_[F[shod] + ends, own[foot]], *parts[3][2:])]
    dyes = []; cloth, boots = [], []
    for name, c in worn.items():
        seen = np.ones(len(c['F']), bool)
        for o in worn.values(): seen &= ~o[f'hide_{name}'] if f'hide_{name}' in o.files else True
        (boots if name.startswith('Feet') else cloth).append(c['F'][seen] + len(pts)); dyes.append((len(pts), c['C'])); pts = np.r_[pts, c['P'] - shift]; normals = np.r_[normals, c['N']]; W = np.r_[W, take(c['of'], c['by'])]
        print(f'{name}: {len(c["F"])} triangles, {seen.sum()} of them seen')
    if whole is not None:
        W = np.r_[W, take(whole['of'], whole['by'])]; faces = whole['F'] + len(pts); foot = W[faces][:, :, of_feet].sum(2).min(1) > .5; dyes = [(len(pts), whole['C'])]
        pts = np.r_[pts, whole['P'] - shift]; normals = np.r_[normals, whole['N']]; parts[0], parts[3] = ('Suit', faces[~foot], (1, 1, 1), .92), ('Shoes', faces[foot], (1, 1, 1), .5)
    # In boots one stands higher, by their soles; and as everybody's eyes are at one height, the whole body is that much smaller. A light shape does as the full one.
    LIFT = np.array([0, -min(c['P'][:, 1].min() - shift[1] for n, c in worn.items() if n.startswith('Feet')) if any(n.startswith('Feet') for n in worn) else 0, 0], float)
    if not FULL: LIFT[1] = json.load(open(OUT / f'{BASE}.json')).get('lift', 0)
    SIZE = 1.62 / (((f.cube('l-eye') + f.cube('r-eye')) / 2)[1] + LIFT[1])
    if worn: parts[0], parts[3] = ('Suit', np.vstack([parts[0][1], *cloth]), (1, 1, 1), .92), ('Shoes', np.vstack([parts[3][1], *boots]), (1, 1, 1), .5)
    # Its place in the picture of the head. That ends at the neck: chest and collarbones go to and fro over plain skin there.
    low, high = float(os.environ.get("CHEST_LOW", ".84")), .95; v = d['U'][:, 1]; v = np.where(v > high, high - np.abs((v - high + (high - low)) % (2 * (high - low)) - (high - low)), v)
    places = np.r_[places, np.c_[d['U'][:, 0], v], np.c_[d['suit_P'][:, 0] + d['suit_P'][:, 2], d['suit_P'][:, 1]] * SIZE, two[:, 1:] / 16384]; places = np.r_[places, np.zeros((len(pts) - len(places), 2))]
    head = [round(float(x), 5) for x in shift]
    if FULL and len(sys.argv) > 3:
        # The bones of the face, Jr's: each point gives them what they ask for, and the rest stays with the bones it had.
        z = np.load(sys.argv[3]); names = [str(b) for b in z['names']]; share = z['W']; whole = share.sum(1)
        wrong = (whole > .02) & (d['P'][:, 1] < z['middle'][0][1] - .16); assert not wrong.any(), f'{wrong.sum()} points below the neck hang on the face'
        for b, m, on in zip(names, z['middle'], z['hangs']): UP[b] = 'head' if on < 0 else names[on]; J[b] = m - shift
        many = len(pts); W = np.c_[W, np.zeros((many, len(names)))]; W[ends:ends + n_skin] *= 1 - np.minimum(whole, 1)[:, None]; W[ends:ends + n_skin, len(B):] = share; W[hands:hands + len(palm)] = W[ends + palm]
        # Teeth and tongue in one piece: their colour is in the corners.
        on = np.zeros((len(z['more_P']), W.shape[1])); on[:, len(B):] = z['more_W']; on[:, I['head']] = 1 - z['more_W'].sum(1); tint = np.ones((many + len(on), 4)); tint[many:, :3] = (.62, .55, .44); tint[many + np.unique(z['more_F'][z['more_kind'] == 2]), :3] = (.62, .17, .13); tint[many + np.unique(z['more_F'][z['more_kind'] > 2]), :3] = (.50, .20, .17); flesh = np.ones(len(on)); flesh[np.unique(z['more_F'][z['more_kind'] >= 2])] = 0; tint[many:, :3] *= (1 - (.55 + .30 * flesh) * z['more_inside'])[:, None]; tint[many + np.unique(z['more_F'][z['more_kind'] == 5]), :3] = (.13, .022, .016)
        N = np.zeros((len(on), 3)); q = z['more_P'][z['more_F']]; c = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
        for k in range(3): np.add.at(N, z['more_F'][:, k], c)
        pts = np.r_[pts, z['more_P'] - shift]; W = np.r_[W, on]; normals = np.r_[normals, N]; places = np.r_[places, np.zeros((len(on), 2))]; tints = tint; pouch = np.zeros(many); pouch[ends:ends + n_skin] = z['inside']; deep = (pouch > .4)[parts[1][1]].all(1)
        # Behind the lips skin turns into the lining, colour and all: as skin it mirrored the sky at the corners of an open mouth.
        lips = parts[1][1][deep]; parts[1] = ('Skin', parts[1][1][~deep], *parts[1][2:]); seen = np.unique(lips); tints[seen, :3] = np.array((.50, .20, .17)) * (1 - .55 * pouch[seen])[:, None]; print('inside of the lips:', deep.sum(), 'triangles')
        # What light there is in a mouth has come through flesh and off it: under a blue sky the plain colours were lilac. And the sun, which shines right in here, made the tongue glow red.
        inner = np.r_[seen, np.arange(many, len(tints))]; teeth = tints[inner, 2] > .6 * tints[inner, 0]; tints[inner, :3] *= np.where(teeth[:, None], (.78, .71, .60), (.20, .155, .135))
        parts.append(('Mouth', np.r_[lips, z['more_F'] + many], (1, 1, 1), 1.0))  # matt: no sky gets in there to be mirrored
        if len(sys.argv) > 4:
            # Hair, brows and beard of this one, Jr's strips: a strip hangs on the head and goes with the face beneath it.
            g = np.load(sys.argv[4]); assert [str(b) for b in g['names']] == names; on = np.c_[take(g['of'], g['by'])[:, :len(B)] * (1 - g['face_W'].sum(1))[:, None], g['face_W']]
            strands = len(pts); pts = np.r_[pts, g['P'] - shift]; W = np.r_[W, on]; normals = np.r_[normals, g['N']]; places = np.r_[places, g['U']]; tints = np.r_[tints, np.c_[shade_of(g['C']) * DYE, np.ones(len(on))]]; parts.append(('Strands', g['F'] + strands, (1, 1, 1), .6)); runs = np.r_[np.zeros((strands, 3)), g['G']] if 'G' in g.files else None  # which way the hairs run, for the light on them
        B = B + names; face = dict(bones=names, ride=round(float(z['ride']), 4), lashes=[[*(round(float(x), 5) for x in (p - shift + LIFT) * SIZE), *(round(float(x), 3) for x in (1 - w.sum(), *np.sort(w)[:-3:-1])), *(names[int(i)] for i in np.argsort(-w)[:2])] for p, w in zip(z['lash_P'], z['lash_W'])], shut=[round(float(np.radians(z['turn'][names.index(f'lid_{s}')])), 5) for s in 'lr'])
    # Where the eyes of the page's head are on this one: by them the game puts eyes, lashes and hair in their places.
    page = (OUT / f'page/{WHO}.glb').read_bytes(); n = struct.unpack('<I', page[12:16])[0]; g = json.loads(page[20:20 + n]); box = [g['accessors'][g['meshes'][i]['primitives'][0]['attributes']['POSITION']] for i in (1, 2)]
    sees = [[round(float(x), 5) for x in ((np.array(b['min']) + b['max']) / 2 - shift + LIFT) * SIZE] for b in box]
if not FULL:
    # Eyes are the game's own, or painted. Hair hangs on the head, in one closed piece with its colour in the corners.
    h = np.load(sys.argv[3])
    if 'shadow_P' in h.files:
        # From 25 m on a sixth of it will do: far-<who>.npz beside it.
        less = Path(sys.argv[3]).with_name(f'far-{WHO}.npz'); less = np.load(less) if NAME.endswith('25') and less.exists() else None; SP, SF = (less['P'], less['F']) if less is not None else (h['shadow_P'], h['shadow_F'])
        q = SP[SF]; n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]); N = np.zeros_like(SP)
        for c in range(3): np.add.at(N, SF[:, c], n)
        # As dark as the strands nearest to it.
        near = np.array([np.argsort(((h['P'] - x) ** 2).sum(1))[:24] for x in SP]); h = dict(hood_P=SP, hood_N=N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12), hood_U=np.zeros((len(N), 2)), hood_F=SF, hood_C=shade_of(h['C'][near].mean(1)) * DYE)
    many = len(pts); pts = np.r_[pts, h['hood_P'] - shift]; normals = np.r_[normals, h['hood_N']]; places = np.r_[places, h['hood_U']]; on_head = np.zeros((len(h['hood_P']), W.shape[1])); on_head[:, I['head']] = 1; W = np.r_[W, on_head]
    tints = np.ones((len(pts), 4)); tints[many:, :3] = h['hood_C'][:, :3]
    if whole is not None: tints[dyes[0][0]:dyes[0][0] + len(dyes[0][1]), :3] = dyes[0][1][:, :3]
    parts[4:] = [('Hair', h['hood_F'] + many, (1, 1, 1), .7)]
if FULL and len(sys.argv) > 1:
    # What the clothes have in the fourth place is how rough they are; the game takes it for how much sky gets there.
    for start, c in dyes: tints[start:start + len(c), :3] = c[:, :3]
    if worn: tints[ends:suit + len(d["suit_P"]), :3] = (.05, .045, .04)   # what is left of the suit looks like a shadow under the clothes
blob, views, acc, prims = bytearray(), [], [], []
def put(a, kind, comp, target, **more):
    while len(blob) % 4: blob.append(0)
    views.append(dict(buffer=0, byteOffset=len(blob), byteLength=a.nbytes, target=target)); blob.extend(a.tobytes()); acc.append(dict(bufferView=len(views) - 1, componentType=comp, count=len(a) if kind != 'SCALAR' else a.size, type=kind, **more)); return len(acc) - 1
for i, (name, faces, colour, rough) in enumerate(parts):
    N = np.zeros_like(pts); q = pts[faces]; n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    # The makers' own order of corners counts; turned once if it looks inwards. A mouth does, and shall: turned, one saw the backs of the teeth.
    if name != 'Mouth' and (n * (q.mean(1) - q.mean((0, 1)))).sum() < 0: faces = faces[:, ::-1]; n = -n
    for c in range(3): np.add.at(N, faces[:, c], n)
    if normals is not None and (i < 4 or name in ('Hair', 'Mouth', 'Strands')): N = normals.copy()  # made on head and body together: no seam
    # Triangles without a surface show nothing, and a point without a direction shines white: it takes that of its nearest neighbour that has one.
    area = np.linalg.norm(np.cross(pts[faces[:, 1]] - pts[faces[:, 0]], pts[faces[:, 2]] - pts[faces[:, 0]]), axis=1); faces = faces[area > 1e-13]
    lost_way = np.unique(faces)[np.linalg.norm(N[np.unique(faces)], axis=1) < 1e-9]; known = np.setdiff1d(np.unique(faces), lost_way)
    for v in lost_way: N[v] = N[known[((pts[known] - pts[v]) ** 2).sum(1).argmin()]]
    use, tri = np.unique(faces, return_inverse=True); V = ((pts[use] + LIFT) * SIZE).astype('f4'); N = N[use]; N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
    top = np.argsort(-W[use], 1)[:, :4]; w = np.take_along_axis(W[use], top, 1); w /= w.sum(1, keepdims=True)
    more = {}
    if normals is not None and name in ('Skin', 'Hands'):
        # Which way the picture runs over the skin, or its relief is not seen. Its second axis is up in the picture, as glTF has it.
        p, t = V[tri.reshape(-1, 3)], places[use][tri.reshape(-1, 3)]; e, u = p[:, 1:] - p[:, :1], t[:, 1:] - t[:, :1]; det = u[:, 0, 0] * u[:, 1, 1] - u[:, 0, 1] * u[:, 1, 0]; det = np.where(np.abs(det) < 1e-12, 1e-12, det)[:, None]
        along, down = (e[:, 0] * u[:, 1, 1:] - e[:, 1] * u[:, 0, 1:]) / det, (e[:, 1] * u[:, 0, :1] - e[:, 0] * u[:, 1, :1]) / det; big = np.linalg.norm(np.cross(e[:, 0], e[:, 1]), axis=1)[:, None]; A, D = np.zeros_like(N), np.zeros_like(N)
        for c in range(3): np.add.at(A, tri.reshape(-1, 3)[:, c], along / (np.linalg.norm(along, axis=1)[:, None] + 1e-12) * big); np.add.at(D, tri.reshape(-1, 3)[:, c], down / (np.linalg.norm(down, axis=1)[:, None] + 1e-12) * big)
        A -= N * (A * N).sum(1, keepdims=True); length = np.linalg.norm(A, axis=1, keepdims=True); A = np.where(length > 1e-9, A / np.maximum(length, 1e-9), np.cross(N, [0, 1, 0]) + [1e-6, 0, 0]); A /= np.linalg.norm(A, axis=1, keepdims=True)
        more = dict(TANGENT=put(np.c_[A, np.where((np.cross(N, A) * -D).sum(1) < 0, -1, 1)].astype('f4'), 'VEC4', 5126, 34962))
    if name in ('Hair', 'Mouth', 'Strands') or len(sys.argv) > 1 and (worn or whole is not None) and name in ('Suit', 'Shoes'): more = dict(COLOR_0=put(tints[use].astype('f4'), 'VEC4', 5126, 34962))
    if name == 'Strands' and runs is not None: t = runs[use]; t = t - N * (t * N).sum(1, keepdims=True); more |= dict(TANGENT=put(np.c_[t / np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9), np.ones(len(t))].astype('f4'), 'VEC4', 5126, 34962))
    at = dict(**more, POSITION=put(V, 'VEC3', 5126, 34962, min=V.min(0).tolist(), max=V.max(0).tolist()), NORMAL=put(N.astype('f4'), 'VEC3', 5126, 34962), TEXCOORD_0=put(places[use].astype('f4'), 'VEC2', 5126, 34962), JOINTS_0=put(top.astype('u2'), 'VEC4', 5123, 34962), WEIGHTS_0=put(w.astype('f4'), 'VEC4', 5126, 34962))
    prims.append(dict(attributes=at, indices=put(tri.reshape(-1).astype('u4'), 'SCALAR', 5125, 34963), material=i)); print(f'{name}: {len(faces)} triangles')
said = dict(asset=dict(version='2.0', generator='Mindtide'), buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=acc, materials=[dict(name=n, pbrMetallicRoughness=dict(baseColorFactor=[*c, 1], metallicFactor=0, roughnessFactor=r)) for n, _, c, r in parts], meshes=[dict(name='Bare', primitives=prims)], nodes=[dict(name='Bare', mesh=0, skin=0)] + [dict(name=b, **({'children': c} if (c := [i + 1 for i, o in enumerate(B) if UP.get(o) == b]) else {})) for b in B], skins=[dict(joints=list(range(1, len(B) + 1)))], scenes=[dict(nodes=[0, 1])], scene=0)
j = json.dumps(said, separators=(',', ':')).encode(); j += b' ' * (-len(j) % 4); blob += b'\0' * (-len(blob) % 4)
# Without a skin on the node the engine throws the weights away.
(OUT / f'{NAME}.glb').write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(j) + len(blob)) + struct.pack('<II', len(j), 0x4E4F534A) + j + struct.pack('<II', len(blob), 0x004E4942) + blob)
def quat(R):
    a = R - R.T; w = np.sqrt(max(0, 1 + np.trace(R))) / 2; return [round(float(x), 5) for x in (a[2, 1] / 4 / w, a[0, 2] / 4 / w, a[1, 0] / 4 / w, w)]
said = json.load(open(Path(__file__).with_name('hands-mara.json'))); rod = np.array(said['rods']['grip']['middle']) - np.array(head) - f.cube('r-hand') if head else np.array([.036, -.062, -.012]) / SIZE; said = said['poses']; rod = rod if WHO == 'mara' else np.array(json.load(open(OUT / 'islander-mara.json'))['rod']) / SIZE; hands = {n: [quat(R) for R in f.shaped(said[n])] for n in ('hanging', 'flat', 'grip')}
if FULL: (OUT / f'{BASE}.json').write_text(json.dumps(dict(far=[n for n in (3, 9, 25) if (OUT / f'{BASE}{n}.glb').exists()], hands=hands, rod=[round(float(x), 5) for x in rod * SIZE], size=round(float(SIZE), 5), lift=round(float(LIFT[1]), 6), sees=sees, head=head, face=face, muscle=round(float(f.LIFT / f.HELD * SIZE), 5), bones=B, parents=[B.index(UP[b]) if b in UP else 0 for b in B], made=[[round(float(x), 5) for x in (J[b] + LIFT) * SIZE] for b in B], eyes=[round(float(x), 5) for x in ((f.cube('l-eye') + f.cube('r-eye')) / 2 + LIFT) * SIZE])))
print('size', round(float(SIZE), 4), len(B), 'bones; sum of triangles', sum(len(p[1]) for p in parts))
