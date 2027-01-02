// The plate of light one pushes off in the air: src/world/air_step.rs. It comes up under the sole, takes the kick, and breaks.
// Its light is in the picture's own units, not the world's, so it is as bright by night as by day and blinds nobody.
import bevy_pbr::render::forward_io::VertexOutput;
import super::air::hash2;

struct Plate {
    // w: how old it is, in seconds.
    colour: vec4<f32>,
    // Where the sole pushes on it, in metres from its middle; how far out the sheet goes; which one it is, so that no two break alike.
    kick: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> plate: Plate;

const SIDES: f32 = 7.0;
// From the middle to a side, in metres. `WIDE` in air_step.rs is twice this.
const HALF: f32 = 0.225;
// In seconds: until it is whole, when it begins to break, when the last of it is gone. `air_step.rs` has the last one too.
const WHOLE: f32 = 0.045;
const BREAKS: f32 = 0.5;
const GONE: f32 = 0.9;
// How fast the ripple runs, in metres a second.
const RUNS: f32 = 2.2;

// How far outside a pane with straight sides this is.
fn beyond(p: vec2<f32>, half: f32) -> f32 {
    let part = 6.2831853 / SIDES;
    let turn = atan2(p.y, p.x);
    return length(p) * cos(turn - part * round(turn / part)) - half;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let age = plate.colour.w;
    if plate.kick.w < -1.5 {
        // The ring for one's own eye by day (`Ring`): a white edge with a blue breath behind it. It covers what is under it, for no
        // light shows on sunlit grass. x: how far out it is, y: how much of it there is, z: how far the sheet goes.
        let r = length((in.uv - 0.5) * 2.0 * plate.kick.z);
        let off = r - plate.kick.x;
        let dot = fwidth(r) + 1e-5;
        // Never thinner than a dot and a half of the picture.
        let wide = max(0.035, dot * 1.5);
        let edge = exp(-(off / wide) * (off / wide));
        let trail = step(off, 0.0) * exp(off / 0.35);
        let cover = clamp(edge * 0.85 + trail * 0.30, 0.0, 0.9) * plate.kick.y;
        let colour = mix(plate.colour.rgb * 0.45, vec3<f32>(0.90, 0.97, 1.0), edge);
        return vec4<f32>(colour * cover, cover);
    }
    if plate.kick.w < 0.0 {
        // What it throws on the ground below: `Pool` in air_step.rs, which also says how much of it is left. With a 1 in kick.y it
        // is spread softly, for one's own eye (`Glow`).
        let r = clamp(length(in.uv - 0.5) * 2.0, 0.0, 1.0);
        return vec4<f32>(plate.colour.rgb * plate.kick.x * (1.0 - r * r) * (1.0 - r * r) / (1.0 + 7.0 * (1.0 - plate.kick.y) * r * r), 0.0);
    }
    let broken = clamp((age - BREAKS) / (GONE - BREAKS), 0.0, 1.0);
    // The pieces drift apart a little.
    let p = (in.uv - 0.5) * 2.0 * plate.kick.z / (1.0 + 0.22 * broken);
    let dot = max(fwidth(p.x), fwidth(p.y)) + 1e-5;
    let whole = smoothstep(0.0, WHOLE, age);
    let out = beyond(p, HALF * (0.35 + 0.65 * whole));
    let inside = 1.0 - smoothstep(-dot, dot, out);

    // Pieces: round the place of the kick, by turns and rings.
    let away = p - plate.kick.xy;
    let far = length(away);
    let ring = floor(far / 0.075 + 0.35);
    let many = 5.0 + 2.0 * ring;
    let turn = (atan2(away.y, away.x) / 6.2831853 + 0.5 + 0.37 * ring) * many;
    let which = vec2<f32>(floor(turn) % many, ring) + plate.kick.w;
    let along = abs(fract(turn) - 0.5) * 2.0;
    let across = abs(fract(far / 0.075 + 0.35) - 0.5) * 2.0;
    let to_edge = min((1.0 - along) * far * 3.1416 / many, (1.0 - across) * 0.0375);
    let late = hash2(which * 7.3);
    let goes = clamp((broken * 1.5 - 0.5 * late) * 1.0, 0.0, 1.0);
    let stays = (1.0 - goes) * (1.0 - goes);
    // Cracks open between them.
    let open = smoothstep(0.0, max(0.010 * broken, dot), to_edge);
    let piece = mix(1.0, open, step(1e-4, broken));
    let crack = (1.0 - smoothstep(0.0, 0.006 + dot, to_edge)) * smoothstep(0.0, 0.08, broken) * (1.0 - broken);

    // Never thinner than a dot of the picture, and no brighter for that.
    let wide = max(0.006, dot);
    let rim = exp(-(out / wide) * (out / wide)) * 0.006 / wide;
    let halo = exp(-abs(out) / 0.022) * (1.0 - smoothstep(HALF + 0.02, plate.kick.z, length(p)));
    let wave = (age - WHOLE * 0.6) * RUNS;
    let ripple = exp(-(far - wave) * (far - wave) / (0.018 * 0.018)) * step(0.0, wave) * exp(-far * 4.0);
    let sole = exp(-far * far / 0.006) * (1.0 - smoothstep(0.04, 0.16, age));

    let light = inside * piece * (0.14 + 0.9 * ripple + 0.55 * sole + 0.10 * late) + rim * piece * 1.9 + halo * 0.20 + inside * crack * 0.7;
    let strength = light * whole * stays;
    let veil = inside * piece * 0.16 * whole * stays;
    // The brightest of it goes towards white.
    let colour = mix(plate.colour.rgb, vec3<f32>(1.0), clamp(strength * 0.35, 0.0, 0.6));
    return vec4<f32>(colour * strength, veil);
}
