// People's skin. Light does not stop where it turns away from a lamp, as on a board: it creeps on under
// the skin for some millimetres, the red furthest. So no crease in a face is ever black.
// Called from painted.wesl, and only for the material "PaintSkin": nothing else pays for it.
// The numbers and their sources: docs/people-facts.md, "Skin".
import bevy_pbr::render::mesh_view_bindings::lights;
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadows::fetch_directional_shadow;

/// How far light runs under a cheek, in metres, for red, green and blue: Weyrich and others 2006.
const RUNS: vec3<f32> = vec3<f32>(0.0018, 0.0010, 0.00065);
/// How much of the fine relief each colour sees in the light that comes out again: red has run past the pores.
const SEES_PORES: vec3<f32> = vec3<f32>(0.35, 0.70, 0.85);

/// Skin at one place. How round it is there decides how far light seems to creep: far on a nose or a finger, hardly on a cheek.
struct Flesh {
    creeps: vec3<f32>,
    strong: f32, // how much shine
    tight: f32,  // how rough, as the papers have it: smaller is a tighter highlight
    thin: f32,   // 1 where light comes through, as at the rim of an ear
}

/// `made` is the blue of the picture of the shine (blender/people/kit/shine.py): up to 0.6 how strong, above that how thin. 0: no picture.
fn skin_here(p: vec3<f32>, smooth_n: vec3<f32>, made: f32) -> Flesh {
    let moved = max(length(dpdx(p)) + length(dpdy(p)), 0.000001);
    let round = min((length(dpdx(smooth_n)) + length(dpdy(smooth_n))) / moved, 300.0);
    let strong = select(mix(0.17, 0.27, min(made / 0.6, 1.0)), 0.21, made < 0.02);
    return Flesh(
        min(RUNS * round * 1.6 + vec3<f32>(0.045, 0.020, 0.012), vec3<f32>(0.42, 0.22, 0.14)),
        strong * 4.0,
        0.278 - 0.044 * smoothstep(0.240, 0.257, strong),
        smoothstep(0.66, 1.0, made),
    );
}

fn falls(facing: vec3<f32>, creeps: vec3<f32>) -> vec3<f32> {
    return pow(clamp((facing + creeps) / (1.0 + creeps), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0 + creeps * 1.6);
}

/// The edge of a shadow on skin, for red, green and blue. Only the edge: hardly any light must not turn into much red.
fn red_edge(lit: f32) -> vec3<f32> {
    let dim = lit * (1.0 - lit);
    return vec3<f32>(lit + 0.55 * dim, lit, lit - 0.25 * dim);
}

/// Skin by one light, sun or lamp. `gives` is its light here, whichever way the skin faces; `open` is what no shadow takes of it.
fn skin_by(gives: vec3<f32>, open: vec3<f32>, s: Flesh, body: vec3<f32>, n: vec3<f32>, smooth_n: vec3<f32>, l: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let fine = dot(n, l);
    let broad = dot(smooth_n, l);
    var back = falls(mix(vec3<f32>(broad), vec3<f32>(fine), SEES_PORES), s.creeps);
    // Through an ear, from its far side, comes what blood lets by.
    back += vec3<f32>(0.40, 0.10, 0.045) * s.thin * clamp(0.25 - broad, 0.0, 1.0);
    let h = normalize(l + v + vec3<f32>(0.0, 0.00001, 0.0));
    let nh = max(dot(n, h), 0.0);
    let lh = max(dot(l, h), 0.0);
    let a2 = s.tight * s.tight;
    let k = nh * nh * (a2 - 1.0) + 1.0;
    let gloss = a2 / (3.14159 * k * k) / (4.0 * max(lh * lh, 0.1) * (sqrt(s.tight) + 0.5)) * (0.028 + 0.35 * pow(1.0 - lh, 5.0)); // rough as it is, it never becomes a mirror, not even at a glancing angle
    return gives * open * (body / 3.14159 * back + vec3<f32>(s.strong * gloss * max(fine, 0.0)));
}

/// Sun or moon on skin. `deep`: how far in front of the eye; `fades`: 1 where the shadows have ended. The exposure is not in it.
fn skin_by_sun(p: vec4<f32>, at: vec2<f32>, deep: f32, fades: f32, s: Flesh, body: vec3<f32>, n: vec3<f32>, smooth_n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let l = lights.directional_lights[0].direction_to_light.xyz;
    let broad = dot(smooth_n, l);
    // Nothing gets round this far.
    if broad < -0.45 && s.thin <= 0.0 { return vec3<f32>(0.0); }
    // Where it just turns away it lies in its own shadow, and that is not to count: asked a little nearer to the sun.
    let asked = p.xyz + l * (0.012 * (1.0 - smoothstep(-0.05, 0.25, broad)));
    var lit = 1.0;
    if fades < 1.0 && (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        lit = mix(fetch_directional_shadow(0u, vec4<f32>(asked, 1.0), smooth_n, deep, at), 1.0, fades);
    }
    // The edge of a shadow is red: that light has come in beside it.
    return skin_by(lights.directional_lights[0].color.rgb, red_edge(lit), s, body, n, smooth_n, l, v);
}

/// How far round light creeps, for red, green and blue: 0 is not at all.
const CREEPS: vec3<f32> = vec3<f32>(0.42, 0.18, 0.11);
/// Turned further away than this from a lamp, skin gets nothing of it.
const DARK: f32 = -0.42;

/// What skin that faces a light this much gets of it.
fn falls_on_skin(facing: f32) -> vec3<f32> {
    let lit = clamp((vec3<f32>(facing) + CREEPS) / (1.0 + CREEPS), vec3<f32>(0.0), vec3<f32>(1.0));
    // Fading out softly at its end, and no more light in all than a board would get.
    return pow(lit, 1.0 + CREEPS * 1.6);
}

/// The sheen: a broad one of the skin itself, and a narrow, weak one of what is on it.
fn sheen(nh: f32, lh: f32) -> f32 {
    let broad = pow(nh, 14.0) * 0.36;
    let narrow = pow(nh, 70.0) * 0.55;
    // More of it at a glancing angle, as on everything.
    return (broad + narrow) * (0.028 + 0.972 * pow(1.0 - clamp(lh, 0.0, 1.0), 5.0));
}

/// Skin by one lamp. `gives` is the lamp's light at this place, whichever way the skin faces.
fn skin_by_lamp(gives: vec3<f32>, facing: f32, body: vec3<f32>, n: vec3<f32>, l: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let h = normalize(l + v);
    return gives * (body / 3.14159 * falls_on_skin(facing) + vec3<f32>(sheen(max(dot(n, h), 0.0), dot(l, h)) * max(facing, 0.0)));
}

/// How much of a light from `l` reaches an eyeball past brow, nose and cheek. `ahead` and `up`: the way the face looks and its
/// crown; `nose`: from this eye to the nose. Where the lids are, their picture says.
fn into_socket(l: vec3<f32>, ahead: vec3<f32>, up: vec3<f32>, nose: vec3<f32>) -> f32 {
    return smoothstep(0.0, 0.6, dot(l, ahead)) * (1.0 - 0.9 * smoothstep(0.40, 0.85, dot(l, up))) * (1.0 - 0.85 * smoothstep(0.35, 0.75, dot(l, nose)));
}

/// An eyeball by one light: the white lets it creep a little, and what is wet mirrors the lamp as a small sharp point.
fn eye_by(gives: vec3<f32>, body: vec3<f32>, n: vec3<f32>, l: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let facing = dot(n, l);
    let h = normalize(l + v + vec3<f32>(0.0, 0.00001, 0.0));
    let nh = max(dot(n, h), 0.0);
    let k = nh * nh * (0.0002 - 1.0) + 1.0;
    let point = min(0.0002 / (3.14159 * k * k), 90.0) * 0.25 * 0.025;
    return gives * (body / 3.14159 * max((facing + 0.12) / 1.12, 0.0) + vec3<f32>(point * max(facing, 0.0)));
}

/// Hollows are not grey either: what light finds its way in comes out red.
fn hollow(open: vec3<f32>) -> vec3<f32> {
    return pow(max(open, vec3<f32>(0.0)), vec3<f32>(0.60, 0.86, 0.96));
}
