// Hair. A hair is a thin horny tube, not a board: light is mirrored on its outside (white, along a narrow band across the strands), goes
// in, is thrown back from the far wall and comes out again (a second band, in the hair's own colour, a little nearer to the tips), or
// goes right through (hair before a low sun glows at its edge). What wanders on from hair to hair gives the rest its colour.
// Called from painted.wesl, and only for the material "PaintHair": nothing else pays for it.
//
// The ideas and formulas are other people's, written down here anew from their papers:
//   Marschner and others, "Light Scattering from Human Hair Fibers", SIGGRAPH 2003: the three ways, and that they lie apart;
//   Karis, "Physically Based Hair Shading in Unreal", SIGGRAPH 2016 course, slides 18 to 39: the short forms used below;
//   d'Eon and others 2011, Pekelis and others 2015: what those were shortened from.

/// How far the scales of a hair lean, in radians: they push the white band towards the root and the coloured one towards the tip.
const LEANS: f32 = 0.045;
/// Hair is 1.55 times as dense for light as air: so much is mirrored straight on.
const MIRRORS: f32 = 0.0465;

/// Where one edge of a single strand is drawn that came as a ribbon lying on the head: turned toward the eye, and never thinner than `least`.
/// `p`: that edge as it lies; `n`: away from the head; `way`: along the strand; `side`: which edge; `half_wide`: of the strand itself.
/// The ribbon lies 0.3 mm to either side of its middle: `unfolded` in figure.rs, for the shadow it throws.
fn toward_eye(p: vec3<f32>, n: vec3<f32>, way: vec3<f32>, side: f32, half_wide: f32, least: f32, eye: vec3<f32>) -> vec3<f32> {
    let middle = p - cross(n, way) * (0.0003 * side);
    let across = cross(way, eye - middle);
    return middle + across * (inverseSqrt(max(dot(across, across), 1e-12)) * side * max(half_wide, 0.5 * least));
}

/// One place on a strand.
struct Strand {
    along: vec3<f32>, // which way it runs, from root to tip; length 1
    tint: vec3<f32>,  // the hair's own colour
    rough: f32,       // how wide the bands are: about 0.25 for sleek hair, 0.45 for dull
    out: vec3<f32>,   // away from the head: what comes from behind it has the head in its way
    sleek: f32,       // 0 for a picture of a lock, 1 for a single strand: how many of its hairs shine
    own: f32,         // 0 to 1, from hair to hair: how it leans and how it shines, or all would shine in one ruled line
}

/// What is this one hair's own, told by how light its picture has it: `seen` without the shade of the whole lock. The logarithm makes the
/// dye a mere beginning of the count, and the sine keeps it from jumping, for a jump is a hard line across the lock.
fn hairs_own(seen: vec3<f32>) -> f32 {
    return 0.5 + 0.5 * sin(log(max(dot(seen, vec3<f32>(0.3333)), 0.0001)) * 20.0);
}

/// The way that the model itself says, bent off the round normal. Better than `runs`, which jumps where the flat pieces of a lock meet.
fn goes(way: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let on = way - n * dot(way, n);
    return on * inverseSqrt(max(dot(on, on), 0.00001));
}

/// Which way the strands of a lock run here: the way its picture goes down. `p` is the place, `uv` that in the picture.
fn runs(p: vec3<f32>, uv: vec2<f32>, n: vec3<f32>) -> vec3<f32> {
    let px = dpdx(p);
    let py = dpdy(p);
    let ux = dpdx(uv);
    let uy = dpdy(uv);
    var way = (py * ux.x - px * uy.x) * sign(ux.x * uy.y - ux.y * uy.x);
    // A lock is made of flat pieces, and by themselves each would shine as one tile: the way bends with the round normal between them.
    way -= n * dot(way, n);
    let long = dot(way, way);
    // A lock seen on its very edge has no picture to go by: then down, as hair hangs.
    if long < 1e-20 { return normalize(vec3<f32>(0.0, -1.0, 0.0) + n * 0.01); }
    return way * inverseSqrt(long);
}

/// The paint says what colour a head of hair is seen to be; the sums below want what one hair does to the light, and by them dark hair
/// would come out twice too bright.
fn one_hair(seen: vec3<f32>) -> vec3<f32> {
    let c = clamp(seen, vec3<f32>(0.004), vec3<f32>(0.92));
    return max(c * min(4.0 * dot(c, vec3<f32>(0.3333)), 1.0), vec3<f32>(0.0008));
}

fn bell(wide: f32, x: f32) -> f32 {
    return exp(-0.5 * x * x / (wide * wide)) * 0.39894 / wide;
}

fn mirrored(x: f32) -> f32 {
    let y = 1.0 - clamp(x, 0.0, 1.0);
    let two = y * y;
    return MIRRORS + (1.0 - MIRRORS) * two * two * y;
}

/// Hair by one light. `gives`: its light here, whichever way the lock faces; `lit`: what no shadow takes of it; `deep`: how open the place
/// is, 0 at the roots of thick hair; `l` and `v`: to the light and to the eye.
fn hair_by(gives: vec3<f32>, lit: f32, deep: f32, s: Strand, l: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    // Only at the rim does light from behind get through; no shadow map knows of the head so near under the hair.
    let reached = lit * deep * smoothstep(-0.35, 0.45, dot(s.out, l));
    if reached <= 0.0 { return vec3<f32>(0.0); }
    let sl = clamp(dot(s.along, l), -1.0, 1.0);
    let sv = clamp(dot(s.along, v), -1.0, 1.0);
    // Half the angle between the two as seen from the side of the hair, and the angle between them round it.
    let half_way = max(sqrt(clamp(0.5 + 0.5 * (sqrt((1.0 - sl * sl) * (1.0 - sv * sv)) + sl * sv), 0.0, 1.0)), 0.05);
    let round_l = l - s.along * sl;
    let round_v = v - s.along * sv;
    let turned = dot(round_l, round_v) * inverseSqrt(dot(round_l, round_l) * dot(round_v, round_v) + 0.0001);
    let half_turned = sqrt(clamp(0.5 + 0.5 * turned, 0.0, 1.0));
    let wide = s.rough * s.rough + 0.02;
    let x = sl + sv + (s.own - 0.5) * mix(0.24, 0.14, s.sleek);
    // On the outside. A picture of a lock is smoother than a lock: all its hairs shone at once, and brown came out gray. So a few do, and most hardly.
    let shines = mix(0.10 + 0.55 * s.own * s.own * s.own, 0.14 + 0.62 * s.own * s.own, s.sleek);
    var sum = vec3<f32>(shines * bell(wide, x + 2.0 * LEANS) * 0.25 * half_turned * mirrored(sqrt(clamp(0.5 + 0.5 * dot(v, l), 0.0, 1.0))));
    // Right through, once coloured.
    let bends = 1.0 / (1.19 / half_way + 0.36 * half_way);
    let beside = half_turned * (1.0 + bends * (0.6 - 0.8 * turned));
    let enters = 1.0 - mirrored(half_way * sqrt(clamp(1.0 - beside * beside, 0.0, 1.0)));
    let once = pow(s.tint, vec3<f32>(0.5 * sqrt(max(1.0 - beside * beside * bends * bends, 0.0)) / half_way));
    sum += once * (bell(wide * 0.5 + 0.01, x - LEANS) * enters * enters * exp(-3.65 * turned - 3.98));
    // Back from the far wall, twice coloured.
    let out_of = mirrored(half_way * 0.5);
    let twice = pow(s.tint, vec3<f32>(0.8 / half_way));
    sum += twice * (bell(wide * 2.0, x - 4.0 * LEANS) * (1.0 - out_of) * (1.0 - out_of) * out_of * exp(17.0 * turned - 16.78));
    // From hair to hair: the deeper, the more of it is the hair's own colour.
    let faces = round_v * inverseSqrt(max(dot(round_v, round_v), 0.0001));
    let grey = max(dot(s.tint, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.001);
    sum += sqrt(s.tint) * pow(s.tint / grey, vec3<f32>(1.0 - reached)) * (max(dot(faces, l) + 1.0, 0.0) * 0.0795775);
    return gives * sum * reached;
}
