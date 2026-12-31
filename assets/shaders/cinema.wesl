// The cinema in the rock, src/world/cinema.rs. What light falls where was worked out once in Blender, four amounts to a
// corner: of the lamps, of the big screen, of the left and of the right one. Here each gets the color it has now.
import bevy_pbr::render::forward_io::VertexOutput;

struct Told {
    // Color of the paint, linear; how rough.
    paint: vec4<f32>,
    lamps: vec4<f32>,
    big: vec4<f32>,
    left: vec4<f32>,
    right: vec4<f32>,
    // What it is: 0 wall, cloth and carpet, 1 screen, 2 poster, 3 something that glows, 4 the beam; how far the next
    // picture has come; how bright.
    what: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> told: Told;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var now_shown: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var now_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var next_shown: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var next_sampler: sampler;

// The same as MOST in blender/cinema.py: what a full corner stands for.
const MOST: vec4<f32> = vec4<f32>(1.0, 0.4, 0.2, 0.2);

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let high = mix(mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(low, high, u.z);
}

// The room has no pictures on it: its first picture place says how much of the lights at the steps gets there.
fn in_steps(uv: vec2<f32>) -> f32 {
    @if(VERTEX_UVS_A) { return clamp(uv.x, 0.0, 1.0); }
    return 0.0;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv = vec2<f32>(0.5);
    @if(VERTEX_UVS_A) { uv = in.uv; }
    let what = told.what.x;
    if what > 3.5 {
        // Dust in the beam: faint, and it drifts.
        let p = in.world_position.xyz;
        let dust = 0.6 + 0.8 * noise(p * 1.7 + vec3<f32>(0.0, told.what.w * 0.10, told.what.w * 0.05));
        return vec4<f32>(told.big.rgb * told.what.z * dust, 0.0);
    }
    if what > 2.5 { return vec4<f32>(told.paint.rgb * told.what.z, 1.0); }
    if what > 0.5 && what < 1.5 {
        let shown = mix(textureSample(now_shown, now_sampler, uv).rgb, textureSample(next_shown, next_sampler, uv).rgb, told.what.y);
        // A little darker towards the rim, as a projector throws it.
        let q = (uv - 0.5) * 2.0;
        return vec4<f32>(shown * told.what.z * (1.0 - 0.18 * dot(q, q) * 0.5) + told.paint.rgb * told.lamps.rgb * 0.02, 1.0);
    }
    var got = vec4<f32>(0.0);
    @if(VERTEX_COLORS) { got = in.color * in.color * MOST; }
    // What is far from the light gets more of it than by rights, as for an eye that has grown used to the dark.
    got = got * vec4<f32>(3.4, 4.0, 4.0, 4.0) / (1.0 + got * vec4<f32>(6.0, 14.0, 20.0, 20.0));
    let light = told.lamps.rgb * got.r + told.big.rgb * got.g + told.left.rgb * got.b + told.right.rgb * got.a;
    if what > 1.5 { return vec4<f32>(textureSample(now_shown, now_sampler, uv).rgb * light, 1.0); }
    // Cloth, carpet and wood are not one flat color.
    let p = in.world_position.xyz;
    let close = 1.0 - smoothstep(0.0, 0.02, length(fwidth(p)));
    let grain = 1.0 + (noise(p * 5.0) - 0.5) * 0.18 + (noise(p * vec3<f32>(110.0, 70.0, 110.0)) - 0.5) * 0.35 * close * told.paint.w;
    // The small lights under the steps never go down.
    let steps = vec3<f32>(1.0, 0.52, 0.20) * (0.55 * in_steps(uv));
    return vec4<f32>(told.paint.rgb * (light + steps) * grain, 1.0);
}
