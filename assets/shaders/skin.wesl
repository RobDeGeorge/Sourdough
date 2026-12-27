// People's skin. Light does not stop where it turns away from a lamp, as on a board: it creeps on under
// the skin for some millimetres, the red furthest. So no crease in a face is ever black.
// Called from painted.wesl, and only for the material "PaintSkin": nothing else pays for it.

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

/// Hollows are not grey either: what light finds its way in comes out red.
fn hollow(open: vec3<f32>) -> vec3<f32> {
    return pow(max(open, vec3<f32>(0.0)), vec3<f32>(0.60, 0.86, 0.96));
}
