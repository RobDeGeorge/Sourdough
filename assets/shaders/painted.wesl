// How every solid thing is lit. Used by src/world/painted.rs.
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
@if(SKINNED)
import bevy_pbr::render::skinning;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights, clustered_lights};
import bevy_pbr::render::mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT;
import bevy_pbr::render::mesh_view_types::{DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT, POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
import bevy_pbr::render::pbr_types::{STANDARD_MATERIAL_FLAGS_UNLIT_BIT, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK};
import bevy_pbr::render::clustered_forward;
import bevy_pbr::render::pbr_types::PbrInput;
import bevy_pbr::render::shadows::{fetch_directional_shadow, fetch_point_shadow, fetch_spot_shadow};
import bevy_pbr::render::pbr_lighting::F_AB;
@if(HAIR) import super::hair::{Strand, goes, hair_by, hairs_own, one_hair, runs};
import super::skin::{DARK, Flesh, hollow, skin_by, skin_by_lamp, skin_by_sun, skin_here};
import super::air::{air, reaching, eye_under, over_the_sea, sky_light, window_light, in_hall, gem_light, gem_mirror, sky_at, through_air, through_haze, room_of, in_tower, in_cellar, in_tent, from_hatch, cellar_says, unsteady, hash2, noise2, fbm2, walls2, rained_on, rain_rings, sky_with};
import super::sea_life::{carried, thing, light_net, came_in, ring_light, ring_wave, rings_capped, rings_gather, RINGS_BEND, RINGS_ON_BED};
import super::bed::bed_of;
import super::cloth::{board, stuff_of};

// A scan of cloth, leather or wood, told by `scan` in painted.rs: which way it leans, how rough it is, and how bright beside its mean.
@if(SCANNED) @group(constants::MATERIAL_BIND_GROUP) @binding(107) var scan: texture_2d<f32>;
@if(SCANNED) @group(constants::MATERIAL_BIND_GROUP) @binding(108) var scan_sampler: sampler;
@if(SCANNED)
struct Scanned { n: vec3<f32>, rough: f32, times: f32 }
// `q`: where on the scan, 1 is all of it; `x` and `y`: how far that goes on from dot to dot.
@if(SCANNED)
fn scanned(n: vec3<f32>, p: vec3<f32>, q: vec2<f32>, x: vec2<f32>, y: vec2<f32>, strong: f32) -> Scanned {
    let s = textureSampleGrad(scan, scan_sampler, q, x, y);
    let lean = (s.xy * 2.0 - 1.0) * strong;
    let px = dpdx(p);
    let py = dpdy(p);
    let rx = cross(py, n);
    let ry = cross(n, px);
    let side = sign(dot(px, rx));
    let right = (rx * x.x + ry * y.x) * side;
    let down = (rx * x.y + ry * y.y) * side;
    let size = inverseSqrt(max(max(dot(right, right), dot(down, down)), 1e-24));
    let tilted = n * sqrt(max(1.0 - dot(lean, lean), 0.04)) + (right * lean.x - down * lean.y) * size;
    return Scanned(tilted / max(length(tilted), 1e-6), s.z, s.w * 2.0);
}

struct Surface {
    kind: vec4<f32>,   // x: 0 plain, 1 land, 2 leaves, 3 grass blades, 4 loose rock, 5 whitewash, 6 laid stone, 7 boards, 8 a lit room, 9 bark, 10 burning wood, 11 coals, 12 driftwood, 13 low plants, 14 a slate roof, 15 a pane of the house, 16 weed in the sea, 17 shells and wrack. y: sway in metres. z: water level. w: 1 for the glass of lamps lit at dusk
    sand: vec4<f32>,
    wet: vec4<f32>,
    grass: vec4<f32>,
    grass_dry: vec4<f32>,
    rock: vec4<f32>,
    rock_dark: vec4<f32>,
    path: vec4<f32>,
    prints: array<vec4<f32>, 24>, // footprints: x, z, and which way the foot pointed
    pool: vec4<f32>, // the stirred water of src/world/ripples.rs: corner x and z, width, in use
    rings: array<vec4<f32>, 16>, // sea_life.wesl: ring_wave
    roof: vec4<f32>, // an open shed, all of it below 9 m: its middle, and half its size along x and z; 0 is none
    wood: vec4<f32>, // where needles lie: x, z and how far it reaches; 0 is none
    grove: vec4<f32>, // the same for the floor under the redwoods
    // Six prints each: a place, and how far from it the last one reaches, squared.
    trails: array<vec4<f32>, 4>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> surface: Surface;

@group(constants::MATERIAL_BIND_GROUP) @binding(102) var lamp_map: texture_2d<f32>;
// Loose things: a dot for each, middle and size; the nearest come first. One picture for all paint, written by contact.rs.
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var nearby: texture_2d<f32>;

// --- Trunks of the far woods. Change a number, reload the page: this file is not compiled in.
const FAR_BARK_PLATES: f32 = 0.75;  // how strongly plates of bark stand out
const FAR_BARK_SHADE: f32 = 0.58;   // light in the deepest dapples of the crown; 1 is none
const FAR_REDWOOD: vec3<f32> = vec3<f32>(1.04, 0.96, 0.94); // a redwood's trunk from afar, against the colour it was given
const FAR_NEEDLES: f32 = 0.75;      // how strongly tufts stand out in their crowns
const HALL_LIGHT: vec3<f32> = vec3<f32>(0.46, 0.50, 0.52); // the same on what stands in its hall: the middle of all that is kept in those colours
const LAB_LIGHT: f32 = 3.0;           // the light kept in the laboratory's vertex colours: what Blender's 1 is here (src/world/lab.rs)
const FAR_BARK_GREY: vec3<f32> = vec3<f32>(1.10, 1.28, 1.42);  // what turns the brown grey in places
@if(SEA_BED) @group(constants::MATERIAL_BIND_GROUP) @binding(103) var ripples: texture_2d<f32>;

// How far the ground under a plant has moved since it grew, in metres: two points to a metre, and it begins again after
// its last one. src/world/tiles/lifted.rs.
@if(LIFTED) @group(constants::MATERIAL_BIND_GROUP) @binding(104) var lifted: texture_2d<f32>;
@if(LIFTED)
fn lift_of(point: vec2<i32>) -> f32 {
    let side = vec2<i32>(textureDimensions(lifted));
    return textureLoad(lifted, ((point % side) + side) % side, 0).r;
}
@if(LIFTED)
fn lift_at(p: vec2<f32>) -> f32 {
    let at = vec2<f32>(p.x, -p.y) * 2.0;
    let i = vec2<i32>(floor(at));
    let f = fract(at);
    return mix(mix(lift_of(i), lift_of(i + vec2<i32>(1, 0)), f.x), mix(lift_of(i + vec2<i32>(0, 1)), lift_of(i + vec2<i32>(1, 1)), f.x), f.y);
}

// What stirred water does to the light that came in at `entry` and falls `under` metres
// below: by how much its net is pushed aside, and how much of it is gathered here.
// A ray is bent by a quarter of the surface's slope (1 - 1/1.333), so it lands aside by that
// times the depth; where neighbouring rays land closer together it is brighter by as much as
// their patch has shrunk. Crests gather, troughs scatter, and a ring draws a ring.
@if(SEA_BED)
fn stirred_light(entry: vec2<f32>, under: f32) -> vec3<f32> {
    let cells = f32(textureDimensions(ripples).x);
    let at = (entry - surface.pool.xy) / max(surface.pool.z, 0.001) * cells;
    let rim = min(min(at.x, at.y), min(cells - 1.0 - at.x, cells - 1.0 - at.y));
    if rim <= 1.0 { return vec3<f32>(0.0, 0.0, 1.0); }
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    let w = mix(mix(textureLoad(ripples, base, 0), textureLoad(ripples, base + vec2<i32>(1, 0), 0), f.x),
        mix(textureLoad(ripples, base + vec2<i32>(0, 1), 0), textureLoad(ripples, base + vec2<i32>(1, 1), 0), f.x), f.y);
    var narrow = vec3<f32>(0.0);
    for (var i = 0; i < 16; i++) {
        if surface.rings[i].w <= 0.0 { break; }
        narrow += ring_wave(entry, surface.rings[i], 3.0);
    }
    // ocean.wesl draws these waves 1.6 times as steep as they are.
    let bends = 0.25 * 1.6 * under;
    let some = smoothstep(1.0, 10.0, rim) * smoothstep(0.04, 0.35, air.moon.y) * (1.0 - smoothstep(2.5, 4.5, under));
    let gathered = rings_capped(rings_gather(w.w, under, RINGS_ON_BED) * ring_light(narrow.z, under));
    return vec3<f32>(-(w.xy + narrow.xy * RINGS_BEND) * bends * some, mix(1.0, gathered, some));
}

// Directions to a side of a lamp's square: blender/lib/reach.py folds them so.
const LAMP_SIDE: f32 = 96.0;

// Patterns go by the place in the world, which is not where a thing is drawn once
// the land is so large that the middle of the numbers moves. Distances to the eye,
// to lamps, to footprints, and slopes from one pixel to the next, go by what is drawn.
// SMALL is said for land without tiles: what only a large land needs is not in its program.
@if(!SMALL)
fn placed(drawn: vec3<f32>) -> vec3<f32> { return drawn + vec3<f32>(air.origin.x, 0.0, air.origin.z); }
@if(SMALL)
fn placed(drawn: vec3<f32>) -> vec3<f32> { return drawn; }

// How much of a lamp gets to something `far` away along `way`, 0 to 1.
fn reaches(lamp: i32, way: vec3<f32>, far: f32, facing: f32) -> f32 {
    let w = way / (abs(way.x) + abs(way.y) + abs(way.z));
    var q = w.xz;
    if w.y > 0.0 {
        q = (1.0 - abs(w.zx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), w.xz >= vec2<f32>(0.0));
    }
    let at = clamp((q * 0.5 + 0.5) * LAMP_SIDE - 0.5, vec2<f32>(0.0), vec2<f32>(LAMP_SIDE - 1.0));
    let base = floor(at);
    let f = at - base;
    // One direction covers a patch, and a patch of slanted ground is deep.
    let slack = 0.025 + far * 0.026 / max(facing, 0.12);
    let soft = 0.02 + far * 0.02;
    // The four directions round it lie together: `by_fours` in src/area.rs.
    let four = textureLoad(lamp_map, vec2<i32>(base) + vec2<i32>(lamp % 4, lamp / 4) * i32(LAMP_SIDE), 0);
    let t = clamp((four - (far - slack)) / (2.0 * soft) + 0.5, vec4<f32>(0.0), vec4<f32>(1.0));
    let lit = t * t * (3.0 - 2.0 * t);
    let two = mix(lit.xy, lit.zw, f.y);
    return mix(two.x, two.y, f.x);
}

// What is solid gets the light of lamps in the mist afterwards, all at once: glow.wesl. Not where every point is drawn
// several times over, as for the figure in the menu: there it is as it was.
fn in_air(color: vec3<f32>, p: vec3<f32>, flags: u32) -> vec3<f32> {
    @if(!MULTISAMPLED) {
        if (flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) <= STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK {
            return through_haze(color, p, view.world_position.xyz);
        }
    }
    return through_air(color, p, view.world_position.xyz);
}

// What the walls of the cellar give back of its lamp (`Bounce` in src/world/cellar.rs).
const CELLAR_BACK: f32 = 2.1;
const HALL_BACK: f32 = 2.1;
// Its lanterns, from the floor at the middle of its front: `LAMPS` in big_tent.rs, where a test reads these lines.
const HALL_LAMP_0: vec3<f32> = vec3<f32>(0.0, 2.35, -1.7);
const HALL_LAMP_1: vec3<f32> = vec3<f32>(2.5, 2.05, -3.0);
const HALL_LAMP_2: vec3<f32> = vec3<f32>(-2.5, 1.95, -6.0);
const HALL_LAMP_3: vec3<f32> = vec3<f32>(0.0, 2.3, -7.6);
// What one of them gives a surface that looks along `n`: a little of it from aside too, for the cloth hands it on.
fn hall_lamp(to: vec3<f32>, n: vec3<f32>) -> f32 {
    let d2 = dot(to, to);
    return max(0.25 + 0.75 * dot(n, to) * inverseSqrt(d2 + 0.0001), 0.0) / (d2 + 0.5);
}
// The slits in its stove's door, and the way they look: blender/tent_hall.py. Its light goes into the hall before it, hardly behind.
const HALL_STOVE: vec3<f32> = vec3<f32>(2.98, 0.47, -7.25);
const HALL_STOVE_LOOKS: vec3<f32> = vec3<f32>(-0.876, 0.0, 0.482);
fn hall_stove(to: vec3<f32>, n: vec3<f32>) -> f32 {
    let d2 = dot(to, to);
    let way = to * inverseSqrt(d2 + 0.0001);
    let ahead = 0.10 + 0.90 * smoothstep(-0.25, 0.65, -dot(way, HALL_STOVE_LOOKS));
    return ahead * max(0.18 + 0.82 * dot(n, way), 0.0) / (d2 + 0.30);
}
const CELLAR_LAMP: vec3<f32> = vec3<f32>(-1.45, -2.4, 0.96);
const CELLAR_HATCH: f32 = 1.2;
// How much of that a body gets, on the side away from the lamp and towards it: its clothes, and its skin, which is far paler than rock.
const CELLAR_CLOTHES: vec2<f32> = vec2<f32>(0.40, 1.10);
const CELLAR_SKIN: vec2<f32> = vec2<f32>(0.08, 0.46);
// And how much of it hangs in the werewolf's fur.
const CELLAR_EDGE: f32 = 0.26;

/// Firelight as an eye sees it on a face. A flame gives more than twice as much red as green, skin gives back twice as much again, and so
/// a face by the hearth came out crimson beside a wall that was plain warm. An eye gets used to a fire; what is no redder than a lantern stays.
/// It goes to amber of the same brightness, as the walls are, and not to gray: gray light on skin is red again.
@if(SKIN || HAIR || SKINNED)
fn on_people(c: vec3<f32>) -> vec3<f32> {
    return mix(c, vec3<f32>(1.16, 1.02, 0.54) * dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.92 * smoothstep(1.65, 2.2, c.r / max(c.g, 0.0001)));
}

// The skin of this pixel, for sun and lamps alike, and which way it faces without its pores (skin.wesl).
// Set in `fragment`: a strand of hair, how open it lies, and which way it runs.
@if(HAIR) var<private> strand_here: Strand;
@if(HAIR) var<private> hair_open: f32 = 1.0;
@if(HAIR) var<private> hair_runs: vec3<f32> = vec3<f32>(0.0, -1.0, 0.0);
@if(SKIN) var<private> flesh: Flesh;
@if(SKIN) var<private> flesh_faces: vec3<f32>;
// What its paint calls metal is how strong the shine is.
@if(SKIN) var<private> flesh_shines: f32;
@if(SKIN) var<private> flesh_bare: f32;
@if(SKIN) var<private> flesh_sky: f32 = 1.0;

// Every lamp that stays put, with the shadows of whatever stays put round it.
// A lantern somebody put down counts too: `feel_around` in hand_lamp.rs.
fn lamp_light(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, body: vec3<f32>, shine: vec3<f32>, rough: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    // None that is out, as by day, and none that cannot reach this place.
    var left = reaching(p) & 0xFFFFFFu;
    while left != 0u {
        let i = i32(firstTrailingBit(left));
        left &= left - 1u;
        let lamp = air.lamp_lights[i];
        let how = floor(lamp.w / 100.0);
        let reach = lamp.w - how * 100.0;
        var at = air.lamps[i].xyz;
        let straight = at - p;
        if dot(straight, straight) > reach * reach { continue; }
        let hung = at;
        if how == 1.0 {
            // It swings on its hook, and its pool of light with it. The shadows were worked
            // out for where it hangs at rest: asked from elsewhere, a wall close by shades itself in stripes.
            let t = globals.time;
            let own = f32(i) * 2.1;
            at += vec3<f32>(sin(t * 1.9 + own) + 0.5 * sin(t * 3.1 + own * 1.7), 0.0, sin(t * 2.3 + own * 1.3)) * 0.035;
        } else if how == 2.0 {
            // Near the fire its shadows dance, so src/world/lights.rs has it.
            // Unless the lantern in the hand has the moving shadows just now.
            if air.moon.w == 0.0 && distance(view.world_position.xyz, at + vec3<f32>(0.0, 0.22, 0.0)) < 13.0 { continue; }
            let t = globals.time;
            at += vec3<f32>(sin(t * 5.3) + sin(t * 11.9) * 0.6, 0.0, sin(t * 6.1 + 2.0) + sin(t * 13.3) * 0.6) * 0.018;
            at.y += 0.22;
        }
        let to = at - p;
        let d2 = max(dot(to, to), 0.0004);
        let far = sqrt(d2);
        let l = to / far;
        let facing = dot(n, l);
        var way = -l;
        var deep = far;
        var turned = facing;
        if how == 1.0 {
            let rest = hung - p;
            deep = sqrt(max(dot(rest, rest), 0.0004));
            way = -rest / deep;
            turned = -dot(n, way);
        }
        @if(SKIN) {
            // By rules of its own, and then on to the next lamp.
            if surface.prints[3].y > 0.5 {
                if facing > DARK || flesh.thin > 0.0 {
                    let ends = clamp(1.0 - pow(d2 / (reach * reach), 2.0), 0.0, 1.0);
                    sum += skin_by(on_people(lamp.rgb) * (unsteady(i) * ends * ends / d2), vec3<f32>(reaches(i, way, deep, max(turned, 0.2))), flesh, body, n, flesh_faces, l, v);
                }
            } else if facing > DARK {
                let ends = clamp(1.0 - pow(d2 / (reach * reach), 2.0), 0.0, 1.0);
                sum += skin_by_lamp(on_people(lamp.rgb) * (unsteady(i) * ends * ends / d2), facing, body, n, l, v) * reaches(i, way, deep, max(turned, 0.2));
            }
            if far > 0.0 { continue; }
        }
        @if(HAIR) {
            if surface.prints[3].y > 0.5 {
                let ends = max(1.0 - d2 * d2 / (reach * reach * reach * reach), 0.0);
                sum += hair_by(on_people(lamp.rgb) * (unsteady(i) * ends * ends / d2), reaches(i, way, deep, max(turned, 0.4)), hair_open, strand_here, l, v);
                if far > 0.0 { continue; }
            }
        }
        if facing <= 0.0 { continue; }
        let edge = clamp(1.0 - pow(d2 / (reach * reach), 2.0), 0.0, 1.0);
        let gives = lamp.rgb * (unsteady(i) * edge * edge * facing / d2);
        if max(gives.r, gives.g) * view.exposure < 0.0004 { continue; }
        let h = normalize(l + v);
        let nh = max(dot(n, h), 0.0);
        let a2 = rough * rough * rough * rough;
        let k = nh * nh * (a2 - 1.0) + 1.0;
        let gloss = a2 / (3.14159 * k * k) / (4.0 * max(pow(dot(l, h), 2.0), 0.1) * (rough + 0.5));
        sum += gives * (body / 3.14159 + shine * gloss) * reaches(i, way, deep, turned);
    }
    return sum * view.exposure;
}

// Where a leaf's stalk is: `lobed` in src/world/hawthorn.rs.
fn leaf_foot(uv: vec2<f32>) -> vec3<f32> {
    let x = floor(uv.x / 4096.0);
    return vec3<f32>(x / 256.0 - 8.0, uv.y * 8.0, (uv.x - x * 4096.0) / 256.0 - 8.0);
}

// Where the distance is taken from that says which shape is drawn: the middle of the
// shape if src/world/soft.rs wrote it down, else its origin.
@if(VISIBILITY_RANGE_DITHER)
fn middle_of(instance: u32, model: mat4x4<f32>) -> vec4<f32> {
    let tag = mesh_functions::get_tag(instance);
    if (tag >> 30u) == 0u { return model[3]; }
    let steps = vec3<f32>(vec3<u32>(tag >> 20u, tag >> 10u, tag) & vec3<u32>(1023u)) - 512.0;
    return model * vec4<f32>(steps * 0.25, 1.0);
}

// Whoever has bones is where their body is (`stand` in body.rs puts it there), not where one of the bones is.
@if(VISIBILITY_RANGE_DITHER)
fn whole_body(instance: u32, model: mat4x4<f32>) -> mat4x4<f32> {
    @if(SKINNED) { return mesh_functions::get_world_from_local(instance); }
    @if(!SKINNED) { return model; }
}

// Details end further away on a fast machine: `Further::at` in src/world/soft.rs.
fn further(metres: f32) -> f32 { return metres + min(metres, 30.0) * (max(air.sky[2].w, 1.0) - 1.0); }

// A straight animal with its nose at -z, bent along its length: `posed` in beasts.rs says how. Gives the place,
// and the normal after it.
@if(BENDS)
fn spine(at: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>) -> array<vec3<f32>, 2> {
    let rests = surface.prints[0]; // neck up, neck aside, tail up, breath
    var wave = surface.prints[1];  // how far aside the body points at four places from head to tail
    let fins = surface.prints[2];  // fore left, fore right, hind; 1 for a dolphin
    var middle = vec3<f32>(0.0);
    var side = vec3<f32>(1.0, 0.0, 0.0);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    var along = vec3<f32>(0.0, 0.0, 1.0);
    let step = at.z / 10.0;
    for (var i = 0; i < 10; i++) {
        let z = step * (f32(i) + 0.5);
        let neck = 1.0 - smoothstep(-0.72, -0.22, z);
        let tail = smoothstep(0.15, 0.95, z);
        let k = clamp((z + 0.75) / 0.5, 0.0, 2.999);
        let a = i32(floor(k));
        let runs = mix(wave[a], wave[a + 1], fract(k));
        // Seals swing from side to side, dolphins up and down.
        let aside = runs * (1.0 - fins.w) + rests.y * neck;
        let rise = runs * fins.w + rests.x * neck - rests.z * tail;
        side = vec3<f32>(cos(aside), 0.0, -sin(aside));
        along = vec3<f32>(sin(aside) * cos(rise), -sin(rise), cos(aside) * cos(rise));
        up = cross(along, side);
        middle += along * step;
    }
    // Breath: widest at the chest.
    let chest = 1.0 + 0.035 * rests.w * smoothstep(-0.75, -0.25, at.z) * (1.0 - smoothstep(0.0, 0.55, at.z));
    var flat_at = at.xy * chest;
    var back = 0.0;
    let out = clamp(uv.y, 0.0, 1.0);
    if at.z < 0.5 {
        // The fore flippers sweep back and forth; its left one is at -x.
        back = select(fins.x, fins.y, at.x > 0.0) * 0.24 * out;
    } else {
        flat_at.x += fins.z * 0.16 * out;
    }
    return array<vec3<f32>, 2>(middle + side * flat_at.x + up * flat_at.y + along * back, side * normal.x + up * normal.y + along * normal.z);
}

// Where one plant is gone, each at a distance of its own over the last third, so that no line shows where all of
// them end.
fn ends(metres: f32, luck: f32, at: vec2<f32>) -> f32 {
    return further(metres) * clamp(mix(0.62, 1.0, luck) + 0.10 * noise2(at * 0.11), 0.55, 1.0);
}
fn sunk(end: f32, far: f32) -> f32 { return smoothstep(end * 0.80, end, far); }

// How far the wind pushes what moves as freely as `free` says. painted_depth.wesl asks too: both must get the same.
fn push_of(p: vec3<f32>, free: f32, t: f32) -> f32 {
    let gust = noise2(p.xz * 0.09 - vec2<f32>(t * 0.55, t * 0.2)) * 0.5 + 0.5;
    let flutter = sin(t * 3.1 + p.x * 1.7 + p.z * 1.3) * 0.18;
    // In a wind everything leans further and trembles more; in fog the air stands still.
    return surface.kind.y * min(air.weather.z, 2.4) * free * (gust * 0.9 + flutter);
}

// Roots follow the land: how far the bark goes up here, and how steeply the ground rises towards x and z. `off` is from the tree's
// foot. The same as `lift` in src/world/roots.rs; painted_depth.wesl asks too.
fn root_lift(off: vec3<f32>, tag: u32) -> vec3<f32> {
    // Its two highest bits are never a root's: a number that has them says something else.
    if tag == 0u || (tag >> 30u) != 0u { return vec3<f32>(0.0); }
    let slope = (vec2<f32>(vec2<u32>(tag, tag >> 6u) & vec2<u32>(63u)) - 32.0) * 0.03;
    // A bowl, a saddle, and a saddle turned by an eighth.
    let bend = (vec3<f32>(vec3<u32>(tag >> 12u, tag >> 18u, tag >> 24u) & vec3<u32>(63u)) - 32.0) * 0.006;
    let p = off.xz;
    let up = dot(slope, p) + bend.x * dot(p, p) + bend.y * (p.x * p.x - p.y * p.y) + bend.z * 2.0 * p.x * p.y;
    let rises = slope + 2.0 * vec2<f32>((bend.x + bend.y) * p.x + bend.z * p.y, (bend.x - bend.y) * p.y + bend.z * p.x);
    return vec3<f32>(up, rises) * (1.0 - smoothstep(0.4, 3.0, off.y));
}

// Needles and leaves drawn on a card, `uv_x` and `uv_y` being how `uv` runs from pixel to pixel; below 0 there is nothing.
fn pine(uv: vec2<f32>, uv_x: vec2<f32>, uv_y: vec2<f32>) -> vec2<f32> {
    let own = floor((uv.x - 18.0) / 4.0);
    let at = vec2<f32>(uv.x - 20.0 - own * 4.0, uv.y);
    let long = vec2<f32>(0.46, 1.0); // so that both ways are in lengths of the shoot
    let foot = max(length(uv_x * long), length(uv_y * long)) * 0.5;
    if own > 199.0 { return leafy(at, floor(own / 100.0), own % 100.0, foot); }
    if own > 99.0 { return frond(at, own - 100.0, foot); }
    return needles(at, own, foot);
}

// A hair as a band turned to the eye, and how much of it is hair. Thinner than a dot of the picture it would break into specks, others in
// every picture: so it is drawn a dot wide, and as much fainter. `middle`: of the hair here; `way`: along it; `half_wide` in metres; `side`: -1 or 1.
// Nobody's lashes are seen from far, and there a band so wide would be a bar before the eye: it is gone by then.
fn at_least_a_dot(middle: vec3<f32>, way: vec3<f32>, half_wide: f32, side: f32) -> vec4<f32> {
    let far = max(-(view.view_from_world * vec4<f32>(middle, 1.0)).z, 0.01);
    let half_dot = far / (view.viewport.w * view.clip_from_view[1][1]);
    let drawn = max(half_wide, half_dot);
    let across = cross(way, view.world_position.xyz - middle);
    let edge = middle + across * (inverseSqrt(max(dot(across, across), 1e-20)) * side * drawn);
    return vec4<f32>(edge, half_wide / drawn * (1.0 - smoothstep(4.0, 8.0, far)));
}

@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    var v = decompress_vertex(raw, raw.instance_index);
    @if(BENDS && VERTEX_UVS_A) {
        let bent = spine(v.position, v.normal, v.uv);
        v.position = bent[0];
        v.normal = bent[1];
    }
    var out: VertexOutput;
    // What hangs on bones (the werewolf) goes where they carry it.
    @if(SKINNED)
    let model = skinning::skin_model(v.joint_indices, v.joint_weights, raw.instance_index);
    @if(SKINNED)
    out.world_normal = skinning::skin_normals(model, v.normal);
    @if(!SKINNED)
    let model = mesh_functions::get_world_from_local(raw.instance_index);
    @if(!SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, raw.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    @if(!SKINNED) {
        if surface.kind.x == 9.0 {
            let lift = root_lift(out.world_position.xyz - model[3].xyz, mesh_functions::get_tag(raw.instance_index));
            out.world_position.y += lift.x;
            out.world_normal = normalize(out.world_normal - vec3<f32>(lift.y, 0.0, lift.z) * out.world_normal.y);
        }
    }
    @if(LIFTED)
    out.world_position.y += lift_at(placed(out.world_position.xyz).xz);
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_COLORS) {
        if surface.kind.y > 0.0 {
            // Alpha says how freely this point moves. Gusts roll in off the sea.
            let p = placed(out.world_position.xyz);
            let push = push_of(p, v.color.a, globals.time);
            if surface.kind.x == 3.0 {
                // Blades shrink into the ground before the eye can miss them.
                let far = distance(out.world_position.xyz, view.world_position.xyz);
                let luck = fract(v.color.g * 57.31);
                // Short turf, which says at most 0.3, goes first: `blade` in grass.rs.
                if v.color.b < 0.315 {
                    out.world_position.y -= v.color.b * 2.2 * sunk(ends(34.0, luck, p.xz), far);
                } else {
                    out.world_position.y -= v.color.b * sunk(ends(58.0, luck, p.xz), far);
                }
            }
            if surface.kind.x == 13.0 {
                let far = distance(out.world_position.xyz, view.world_position.xyz);
                // `EARLY` in herbs.rs: half the small ones go first.
                let early = abs(v.color.b - 0.45) < 0.02 || abs(v.color.b - 0.95) < 0.02;
                let small = select(12.0, 8.0, early);
                let gone = select(small, 33.0, v.color.b < 0.4 || abs(v.color.b - 0.7) < 0.1);
                out.world_position.y -= 0.16 * sunk(ends(gone, fract(v.color.g * 57.31), p.xz), far);
            }
            out.world_position.x += push;
            out.world_position.z += push * 0.35;
            out.world_position.y -= push * push * 0.45;
        }
    }
    @if(VERTEX_COLORS) {
        if surface.kind.w == 4.0 && air.sky[3].w > 0.0 {
            // Flowers on land in tiles: a clump at a time, and all of it goes under.
            let p = placed(out.world_position.xyz);
            out.world_position.y -= 0.9 * sunk(ends(58.0, 0.5 + 0.5 * noise2(p.xz * 0.9), p.xz), distance(out.world_position.xyz, view.world_position.xyz));
        }
    }
    @if(VERTEX_UVS_A) {
        if surface.kind.w == 9.0 && v.uv.x > 0.0 {
            // A thorn's leaf right before the eye would fill the view: it draws in to its stalk.
            let foot = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(leaf_foot(v.uv), 1.0)).xyz;
            out.world_position = vec4<f32>(mix(foot, out.world_position.xyz, smoothstep(0.35, 0.75, distance(foot, view.world_position.xyz))), 1.0);
        }
    }
    @if(VERTEX_COLORS && VERTEX_TANGENTS) {
        if surface.kind.x == 0.0 && surface.kind.w == 17.0 {
            let lash = at_least_a_dot(out.world_position.xyz, (model * vec4<f32>(v.tangent.xyz, 0.0)).xyz, length(v.tangent.xyz) * 0.001, sign(v.tangent.w));
            out.world_position = vec4<f32>(lash.xyz, 1.0);
            out.color.a = lash.w;
        }
    }
    var level = 0.0;
    @if(VERTEX_COLORS && VERTEX_UVS_A) {
        if surface.kind.x >= 16.0 {
            // Only what the sea moves says where it would lie.
            var lies = vec4<f32>(0.0);
            @if(VERTEX_TANGENTS)
            lies = v.tangent;
            let moved = carried(out.world_position.xyz, lies, v.color, v.uv, surface.kind.z, view.world_position.xyz);
            out.world_position = vec4<f32>(moved.at, 1.0);
            level = moved.level;
        }
    }
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(VERTEX_UVS_A)
    out.uv = select(v.uv, vec2<f32>(level, v.uv.y), surface.kind.x >= 16.0);
    @if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
    @if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(model, v.tangent, raw.instance_index);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(raw.instance_index, middle_of(raw.instance_index, whole_body(raw.instance_index, model)));
    return out;
}

struct Ground {
    color: vec3<f32>,
    rough: f32,
    rocky: f32,
    wet: f32,
    relief: f32,
    // How a block of rock leans, on its own.
    lean: vec3<f32>, // height of small bumps, in metres
}

// What this is: `kind.x`. Leaves and bark, which fill the woods, have shaders of their own that know it beforehand,
// so that nothing of what the other surfaces need is left in them (`Variant` in painted.rs).
fn sort() -> f32 {
    @if(LEAVES) { return 2.0; }
    @if(BARK) { return 9.0; }
    @if(KIND_0) { return 0.0; }
    @if(KIND_1) { return 1.0; }
    @if(KIND_3) { return 3.0; }
    @if(KIND_4) { return 4.0; }
    @if(KIND_13) { return 13.0; }
    return surface.kind.x;
}

// Rare kinds of things share one shader, for each more is made ready while somebody waits at the start; none of them has ground.
fn has_ground() -> bool {
    @if(RARE) { return false; }
    return true;
}

// What is special about it: `kind.w`. Most things have nothing.
fn special() -> f32 {
    @if(USUAL) { return 0.0; }
    return surface.kind.w;
}

// Where the shadows of sun and moon end, all at the same distance, they are gone by degrees: else a straight line
// runs over the land, ahead of whoever walks. 0 where they are whole, 1 from their end on. `moon_shadows` in lights.rs.
fn shadows_fade(p: vec3<f32>) -> f32 {
    if lights.n_directional_lights == 0u { return 0.0; }
    let maps = lights.directional_lights[0].num_cascades;
    if maps == 0u { return 0.0; }
    let end = lights.directional_lights[0].cascades[maps - 1u].far_bound;
    let deep = -(view.view_from_world * vec4<f32>(p, 1.0)).z;
    return smoothstep(end * 0.70, end * 0.99, deep);
}

// The sun or moon on it, by the engine's own sums (`directional_light` in pbr_lighting.wesl), but only those there is any need
// of here: no lamps, no metal, no second light, and no look at the shadow map for what is turned away. The engine's whole
// `apply_pbr_lighting` took 2 to 3 ms of a picture, twice over where the shadows run out (29 December, #315).
@if(SKIN || HAIR || (!SKINNED && !MULLEIN))
fn sunlit(it: PbrInput, fades: f32) -> vec4<f32> {
    let view_z = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), it.world_position);
    let even = clamp(it.material.perceptual_roughness, 0.089, 1.0);
    let rough = even * even;
    let nv = max(dot(it.N, it.V), 0.0001);
    let metal = it.material.metallic;
    let f0 = mix(0.16 * it.material.reflectance * it.material.reflectance, it.material.base_color.rgb, metal);
    let body = it.material.base_color.rgb * (1.0 - metal);
    let f_ab = F_AB(even, nv);
    let more = 1.0 + f0 * (1.0 / (f_ab.x + f_ab.y) - 1.0);
    var sum = vec3<f32>(0.0);
    let light = &lights.directional_lights[0];
    let l = (*light).direction_to_light.xyz;
    let nl = clamp(dot(it.N, l), 0.0, 1.0);
    var plain = true;
    @if(SKIN) {
        if surface.prints[3].y > 0.5 {
            plain = false;
            if lights.n_directional_lights > 0u { sum = skin_by_sun(it.world_position, it.frag_coord.xy, view_z, fades, flesh, body, it.N, flesh_faces, it.V); }
        }
    }
    @if(HAIR) {
        plain = false;
        if lights.n_directional_lights > 0u {
            var shadow = 1.0;
            if fades < 1.0 && (it.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u && ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                // Asked a finger's breadth nearer to the light: the outermost locks do not lie in their own shade.
                shadow = mix(fetch_directional_shadow(0u, vec4<f32>(it.world_position.xyz + l * 0.012, 1.0), it.world_normal, view_z, it.frag_coord.xy), 1.0, fades);
            }
            sum = hair_by((*light).color.rgb, shadow, hair_open, strand_here, l, it.V);
        }
    }
    if plain && nl > 0.0 && lights.n_directional_lights > 0u {
        var shadow = 1.0;
        if fades < 1.0 && (it.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u && ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = mix(fetch_directional_shadow(0u, it.world_position, it.world_normal, view_z, it.frag_coord.xy), 1.0, fades);
        }
        sum = (body_gives(it.N, it.V, l, nl, nv, rough, body) * nl + shine_gives(it.N, it.V, l, nl, nv, rough, f0, more)) * (*light).color.rgb * shadow;
    }
    @if(LAMPS) {
        let near = clustered_forward::unpack_clusterable_object_index_ranges(clustered_forward::view_fragment_cluster_index(it.frag_coord.xy, view_z, it.is_orthographic));
        // The camp fire near by, the lantern in the hand, the lamps of the ship: they alone are the engine's, for their shadows move.
        for (var i = near.first_point_light_index_offset; i < near.first_rect_light_index_offset; i++) {
            let id = clustered_forward::get_clusterable_object_id(i);
            let lamp = &clustered_lights.data[id];
            let to = (*lamp).position_radius.xyz - it.world_position.xyz;
            let d2 = max(dot(to, to), 0.0001);
            let part = d2 * (*lamp).color_inverse_square_range.w;
            let towards = to * inverseSqrt(d2);
            let facing = clamp(dot(it.N, towards), 0.0, 1.0);
            if part >= 1.0 { continue; }
            // A flame has a size, and close by that counts: the shine comes from the point of it nearest to the mirrored look,
            // so brass turned away from its middle shines all the same (`point_light` in the engine).
            let size = (*lamp).position_radius.w;
            let away = sqrt(d2);
            let mirrored = reflect(-it.V, it.N);
            let aside = max(0.0001, dot(to, mirrored)) * mirrored - to;
            let nearest = normalize(to + aside * clamp(size * inverseSqrt(max(dot(aside, aside), 1e-12)), 0.0, 1.0));
            let faces = clamp(dot(it.N, nearest), 0.0, 1.0);
            if plain && facing <= 0.0 && faces <= 0.0 { continue; }
            var gives = (1.0 - part * part) * (1.0 - part * part) / d2;
            let spot = i >= near.first_spot_light_index_offset;
            if spot {
                var way = vec3<f32>((*lamp).light_custom_data.x, 0.0, (*lamp).light_custom_data.y);
                way.y = sqrt(max(0.0, 1.0 - way.x * way.x - way.z * way.z));
                if ((*lamp).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u { way.y = -way.y; }
                let cone = clamp(dot(-way, towards) * (*lamp).light_custom_data.z + (*lamp).light_custom_data.w, 0.0, 1.0);
                // The wide light over the Skimmer's bow is known by its size: strong enough for ground that it only grazes, and no spot
                // gets more than so many lux of it, or trunks close by would burn white. `HELD` in skimmer_model.rs.
                if size > 0.015 && size < 0.025 {
                    gives *= min(1.0, 5000.0 / max((*lamp).color_inverse_square_range.x * gives * max(facing, 0.05), 0.0001));
                }
                gives *= cone * cone;
                // The lamp one wears is as strong as what one looks at is far off. What is held beside it, and the bush at one's elbow,
                // would be burnt white by that (note 112): they get no more than so many lux.
                let worn_off = (*lamp).position_radius.xyz - view.world_position;
                if dot(worn_off, worn_off) < 0.16 {
                    let lux = max((*lamp).color_inverse_square_range.x * gives, 0.0001);
                    gives *= min(1.0, mix(700.0, 6000.0, smoothstep(0.9, 2.2, away)) / lux);
                }
            }
            if gives <= 0.0 { continue; }
            if (it.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u && ((*lamp).flags & POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                if spot {
                    gives *= fetch_spot_shadow(id, it.world_position, it.world_normal, (*lamp).shadow_map_near_z, it.frag_coord.xy);
                } else {
                    gives *= fetch_point_shadow(id, it.world_position, it.world_normal, it.frag_coord.xy);
                }
            }
            @if(SKIN) {
                if !plain {
                    sum += skin_by(on_people((*lamp).color_inverse_square_range.rgb) * gives, vec3<f32>(1.0), flesh, body, it.N, flesh_faces, towards, it.V);
                    continue;
                }
            }
            @if(HAIR) {
                if !plain {
                    sum += hair_by(on_people((*lamp).color_inverse_square_range.rgb) * gives, 1.0, hair_open, strand_here, towards, it.V);
                    continue;
                }
            }
            let wider = clamp(rough + size / (2.0 * away), 0.0, 1.0);
            let sharp = (1.0 - rough) * (1.0 - rough);
            var strength = (rough / wider) * (rough / wider);
            if size > 0.0 { strength *= clamp(faces / max(faces + size * size / d2, 0.0001), 0.0, 1.0); }
            let shine = shine_gives(it.N, it.V, nearest, faces, nv, mix(rough, wider, 1.0 - sharp * sharp), f0, more) * strength;
            sum += (body_gives(it.N, it.V, towards, facing, nv, rough, body) * facing + shine) * (*lamp).color_inverse_square_range.rgb * gives;
        }
    }
    let glow = it.material.emissive.rgb * mix(1.0, view.exposure, it.material.emissive.a);
    return vec4<f32>(sum * view.exposure + glow, it.material.base_color.a);
}

// What a body gives back of light from `l`, by Burley's rule as in the engine; still to be multiplied by how far it faces there.
fn body_gives(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, nl: f32, nv: f32, rough: f32, body: vec3<f32>) -> vec3<f32> {
    let lh = clamp(dot(l, normalize(l + v)), 0.0, 1.0);
    let f90 = 0.5 + 2.0 * rough * lh * lh;
    return body * ((1.0 + (f90 - 1.0) * fifth(1.0 - nl)) * (1.0 + (f90 - 1.0) * fifth(1.0 - nv)) / 3.14159265);
}

// And its shine: GGX, times `more`, what rough metal keeps by throwing light to and fro in itself. Already times how far it faces there.
fn shine_gives(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, nl: f32, nv: f32, rough: f32, f0: vec3<f32>, more: vec3<f32>) -> vec3<f32> {
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let lh = clamp(dot(l, h), 0.0, 1.0);
    let a = nh * rough;
    let k = rough / (1.0 - nh * nh + a * a);
    let a2 = rough * rough;
    let seen = 0.5 / (nl * sqrt((nv - a2 * nv) * nv + a2) + nv * sqrt((nl - a2 * nl) * nl + a2));
    return (f0 + (clamp(dot(f0, vec3<f32>(16.5)), 0.0, 1.0) - f0) * fifth(1.0 - lh)) * more * (k * k * seen * nl / 3.14159265);
}

fn fifth(x: f32) -> f32 { let two = x * x; return two * two * x; }

// Two greens in broad drifts, shared by the ground and the blades on it.
fn turf(broad: f32, mid: f32) -> vec3<f32> {
    return mix(surface.grass.rgb, surface.grass_dry.rgb, smoothstep(-0.50, 0.62, broad + mid * 0.45));
}

// Scattered round stones, one to a cell at most: height of the stone here,
// its own shade, and the dark ring where it meets the ground. All 0..1.
fn pebbles(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    let luck = hash2(cell + 0.5);
    if luck < 0.55 { return vec3<f32>(0.0); }
    let turn = luck * 40.0;
    let size = 0.16 + 0.24 * hash2(cell + 7.1);
    let middle = vec2<f32>(0.5) + (vec2<f32>(hash2(cell + 3.3), hash2(cell + 9.7)) - 0.5) * (0.9 - 2.0 * size);
    let off = p - cell - middle;
    let q = vec2<f32>(off.x * cos(turn) - off.y * sin(turn), (off.x * sin(turn) + off.y * cos(turn)) * 1.35);
    let r = length(q) / size;
    return vec3<f32>(sqrt(max(1.0 - r * r, 0.0)), hash2(cell + 1.9), smoothstep(1.25, 0.95, r) * step(1.0, r));
}

// How much of the light loose things nearby leave: 1 when nothing is close.
fn beside_things(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var left = 1.0;
    for (var i = 0; i < 12; i++) {
        let lump = textureLoad(nearby, vec2<i32>(i, 0), 0);
        if lump.w <= 0.0 { break; }
        var to = lump.xyz - p;
        var wide = lump.w;
        // A rod: it reaches to the next one, which is no lump of its own. `rod` in contact.rs.
        if wide > 100.0 {
            wide -= 100.0;
            i++;
            let along = textureLoad(nearby, vec2<i32>(i, 0), 0).xyz - lump.xyz;
            to += along * clamp(-dot(to, along) / max(dot(along, along), 1e-4), 0.0, 1.0);
        }
        let far2 = dot(to, to);
        let r2 = wide * wide;
        if far2 > r2 * 16.0 { continue; }
        // What a ball of that size hides from a surface facing `n`.
        let hides = clamp(dot(n, to) / sqrt(max(far2, 1e-6)) + 0.12, 0.0, 1.0) * r2 / max(far2, r2);
        left *= 1.0 - hides * smoothstep(16.0, 6.0, far2 / r2) * 0.88;
    }
    return left;
}

// Dead blades lying every which way, one to a cell: -1..1, dark or pale.
fn straws(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let off = p - cell - 0.5;
    let turn = hash2(cell + 2.7) * 3.1416;
    let along = off.x * cos(turn) + off.y * sin(turn);
    let across = off.y * cos(turn) - off.x * sin(turn) + along * along * (hash2(cell + 4.1) - 0.5) * 1.2;
    let wide = 0.045 * (1.0 - smoothstep(0.20, 0.48, abs(along)));
    return (1.0 - smoothstep(wide * 0.4, wide + 0.025, abs(across))) * (1.0 - smoothstep(0.38, 0.49, length(off))) * (hash2(cell + 8.3) * 2.4 - 0.9);
}

// `pseudo_rand` in src/world/mod.rs.
fn pseudo_rand(seed: u32) -> f32 {
    var x = seed * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    x = (x >> 22u) ^ x;
    return f32(x) / 4294967295.0;
}

// `patchy` in src/world/herbs.rs.
fn patchy(p: vec2<f32>, seed: u32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let x = vec2<u32>(vec2<i32>(i32(i.x), i32(i.x) + 1)) * 73856093u;
    let z = vec2<u32>(vec2<i32>(i32(i.y), i32(i.y) + 1)) * 19349663u;
    let near = mix(pseudo_rand(x.x ^ z.x ^ seed), pseudo_rand(x.y ^ z.x ^ seed), u.x);
    let far = mix(pseudo_rand(x.x ^ z.y ^ seed), pseudo_rand(x.y ^ z.y ^ seed), u.x);
    return mix(near, far, u.y);
}

// Where mallow grows, 0..1: the same sum as `Bed::at` in src/world/herbs.rs.
fn mallow_at(at: vec2<f32>, beside: f32) -> f32 {
    return clamp((patchy(at / 2.9, 11u) + clamp((beside - 0.02) / 0.18, 0.0, 1.0) * 0.16 - 0.69) / 0.13, 0.0, 1.0);
}

// Where chickweed grows, 0..1: the same sum as `Bed::at` and `straggling` in src/world/herbs.rs.
fn chickweed_at(at: vec2<f32>, beside: f32) -> f32 {
    let bent = at + 0.55 * sin(vec2<f32>(at.y * 1.15 + 1.3 * sin(at.x * 0.31), at.x * 1.27 + 1.3 * sin(at.y * 0.37) + 2.0));
    let frayed = 0.06 * sin(at.x * 0.83 + at.y * 0.41 + 1.0) * sin(at.y * 0.77 - at.x * 0.36)
        + 0.035 * sin(bent.x * 3.1 + bent.y * 1.7 + 2.6 * sin(at.y * 1.9 + at.x * 0.6));
    let mat = patchy(bent / 2.2 + vec2<f32>(40.0, 0.0), 23u);
    let edge = clamp((beside - 0.02) / 0.18, 0.0, 1.0) * 0.16;
    let gaps = sin(at.x * 2.1 + 1.7 * sin(at.y * 1.3)) * sin(at.y * 2.3 + 1.5 * sin(at.x * 1.1 + 0.8));
    return clamp((mat + frayed + edge * 0.6 - 0.68) / 0.24, 0.0, 1.0) * (1.0 - 0.75 * clamp((gaps - 0.05) / 0.5, 0.0, 1.0));
}

// Small leaves seen from above, one to a cell: 0 between them, up to 1.
fn leaflets(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let own = hash2(cell + 1.3);
    let off = p - cell - 0.5 - (vec2<f32>(own, hash2(cell + 6.1)) - 0.5) * 0.3;
    let turn = hash2(cell + 3.9) * 6.2832;
    let along = off.x * cos(turn) + off.y * sin(turn);
    let across = off.y * cos(turn) - off.x * sin(turn);
    let leaf = 1.0 - smoothstep(0.75, 1.0, length(vec2<f32>(along / 0.46, across / (0.30 - along * 0.22))));
    return leaf * (0.45 + 0.55 * own);
}

// Noise in the solid, for what grows on stone: a flat slice smears on some slope.
fn noise3(at: vec3<f32>) -> f32 {
    // Turned off the axes, or its cells show as blocks on the slopes.
    let p = vec3<f32>(dot(at, vec3<f32>(0.36, 0.48, -0.80)), dot(at, vec3<f32>(-0.80, 0.60, 0.0)), dot(at, vec3<f32>(0.48, 0.64, 0.60)));
    let i = floor(p.y);
    let f = p.y - i;
    let a = noise2(p.xz + i * vec2<f32>(37.3, 17.9));
    let b = noise2(p.xz + (i + 1.0) * vec2<f32>(37.3, 17.9));
    return mix(a, b, f * f * (3.0 - 2.0 * f));
}

// What rock is like up close, on one slice through it.
struct Skin {
    lumps: f32,
    grit: f32,
    speck: f32, // crystals
    pit: f32,
    crack: f32, // a break that never opened: jagged, and here and there only
}

fn skin(q: vec2<f32>, q2: vec2<f32>, seen: f32, close: f32, closer: f32) -> Skin {
    let lumps = noise2(q * 1.9) * 0.5 + noise2(q2 * 3.7) * 0.3;
    var grit = 0.0;
    var speck = 0.0;
    var pit = 0.0;
    if close > 0.0 {
        grit = noise2(vec2<f32>(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8) * 14.0) + noise2(vec2<f32>(q2.x * 0.5 - q2.y * 0.87, q2.x * 0.87 + q2.y * 0.5) * 29.0) * 0.6;
    }
    if closer > 0.0 {
        speck = noise2(q * 52.0) + noise2(q2 * 91.0) * 0.7;
        // Turned against the first slice, or both would line up in dashes.
        let q3 = vec2<f32>(q2.x * 0.8 - q2.y * 0.6, q2.x * 0.6 + q2.y * 0.8);
        pit = smoothstep(0.62, 0.95, noise2(q3 * 27.0 + 5.0) + noise2(q3 * 61.0) * 0.35);
    }
    // A finger wide at most: further off than `seen` lasts nobody can tell them from the stone.
    var crack = 0.0;
    if seen > 0.0 {
        var w = q * 0.9 + vec2<f32>(noise2(q * 2.3), noise2(q2 * 2.7)) * 0.16
            + vec2<f32>(noise2(q * 11.0 + 3.0), noise2(q2 * 13.0 + 9.0)) * 0.045;
        if close > 0.0 { w += vec2<f32>(noise2(q * 31.0), noise2(q2 * 37.0)) * 0.014 * close; }
        let some = smoothstep(0.0, 0.35, noise2(q * 0.7 + 7.0));
        crack = (1.0 - smoothstep(0.004, 0.012 + 0.030 * some, walls2(w))) * some;
    }
    return Skin(lumps, grit, speck, pit, crack);
}

// Where the ground's borders run, worked out in src/world/edges.rs together with
// its shape. Metres inside each: turf, path, rock. The fourth,
// below zero, is the earth under a lip of turf. Only `Ground` has them.
struct Joins {
    known: bool,
    at: vec4<f32>,
}

// Turns the four amounts painted by the land tool into colour, with crisp,
// hand-cut edges between them however coarse the mesh is.
// How much of the ground is under needles: `needles` in src/world/wood.rs is the same sum.
fn needles_at(p: vec2<f32>, wood: vec4<f32>) -> f32 {
    let beyond = distance(p, wood.xy) - wood.z;
    if wood.z <= 0.0 || beyond > 5.0 { return 0.0; }
    let ragged = 1.8 * sin(p.x * 0.31 + 1.3 * sin(p.y * 0.23)) + 1.1 * sin(p.y * 0.47 + p.x * 0.19 + 2.0) + 0.5 * sin(p.x * 1.3 + p.y * 0.9);
    return 1.0 - smoothstep(-1.2, 1.2, beyond + ragged);
}

// The same under the pines, but there they thin out on both sides of that line and lie in handfuls beyond it, or the
// floor looks cut out. The redwoods' sorrel and duff have a torn rim without this.
fn needles_torn(p: vec2<f32>, wood: vec4<f32>) -> f32 {
    let beyond = distance(p, wood.xy) - wood.z;
    if wood.z <= 0.0 || beyond > 6.2 { return 0.0; }
    let ragged = 1.8 * sin(p.x * 0.31 + 1.3 * sin(p.y * 0.23)) + 1.1 * sin(p.y * 0.47 + p.x * 0.19 + 2.0) + 0.5 * sin(p.x * 1.3 + p.y * 0.9);
    let lies = 1.0 - smoothstep(-2.4, 2.8, beyond + ragged);
    let torn = 4.0 * lies * (1.0 - lies);
    if torn <= 0.0 { return lies; }
    return lies + torn * (0.42 * noise2(p * 0.95 + 71.0) + 0.38 * noise2(p * 2.7 + 13.0) + 0.24 * noise2(p * 7.3 + 5.0));
}

// Needles lying every way, each a thin line; layers of them, the lower the darker.
fn needle_bed(p: vec2<f32>) -> f32 {
    return straws(p * 9.0) + straws(vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 11.0 + 5.3)
        + straws(vec2<f32>(p.x * 0.5 + p.y * 0.87, p.y * 0.5 - p.x * 0.87) * 13.0 + 11.9)
        + straws(vec2<f32>(p.x * 0.3 + p.y * 0.95, p.y * 0.3 - p.x * 0.95) * 10.0 + 31.0)
        + straws(vec2<f32>(p.x * 0.95 + p.y * 0.3, p.y * 0.95 - p.x * 0.3) * 15.0 + 47.0);
}

// Redwood sorrel: three round leaflets to a leaf, notched outside, many to a patch. x: how much leaf is there, y: its tone.
fn sorrel(p: vec2<f32>) -> vec2<f32> {
    let cell = floor(p);
    if hash2(cell + 3.9) < 0.22 { return vec2<f32>(0.0, 0.5); }
    let size = 0.19 + 0.19 * hash2(cell + 6.7);
    let middle = vec2<f32>(0.5) + (vec2<f32>(hash2(cell + 5.3), hash2(cell + 8.9)) - 0.5) * (1.0 - 2.0 * size);
    let off = p - cell - middle;
    let turn = atan2(off.y, off.x + 0.0001) + hash2(cell + 2.1) * 6.283;
    let third = abs(fract(turn / 2.0944) - 0.5) * 2.0; // 0 in the middle of a leaflet, 1 between two
    let rim = size * (1.0 - 0.75 * smoothstep(0.62, 1.0, third) - 0.16 * (1.0 - smoothstep(0.0, 0.22, third)));
    return vec2<f32>(1.0 - smoothstep(rim - 0.06, rim, length(off)), 0.55 + 0.75 * hash2(cell + 1.7) - 0.22 * (1.0 - smoothstep(0.0, 0.10, third)));
}

fn ground_at(weights: vec4<f32>, drawn: vec3<f32>, facet: vec3<f32>, lie: f32, joins: Joins) -> Ground {
    let p = placed(drawn);
    let broad = fbm2(p.xz * 0.11);
    let mid = fbm2(p.xz * 0.55 + 31.0);
    let fine = noise2(p.xz * 3.1);
    let from_eye = distance(drawn, view.world_position.xyz);
    let here = 1.0 - smoothstep(4.0, 18.0, from_eye);
    let beside = 1.0 - smoothstep(2.5, 9.0, from_eye);
    // Turf ends in tufts and runners, not in a line; crisp when you stand on it.
    var fringe = 0.0;
    if here > 0.0 { fringe = noise2(p.xz * 12.0) * 0.09 * here; }
    if beside > 0.0 { fringe += (noise2(p.xz * 31.0) + noise2(vec2<f32>(p.x * 17.0 + p.z * 9.0, p.z * 70.0 - p.x * 40.0)) * 0.7 * smoothstep(0.80, 0.95, facet.y)) * 0.055 * beside; }
    // From further off tufts hang over the rim of a path as well, else it is cut with scissors.
    let tufted = smoothstep(9.0, 24.0, from_eye) * (1.0 - smoothstep(70.0, 130.0, from_eye));
    if tufted > 0.0 { fringe += (noise2(p.xz * 2.3 + 7.0) + 0.6 * noise2(p.xz * 5.1 + 19.0)) * 0.20 * tufted; }
    let edge = mid * 0.30 + fine * 0.10 + fringe;
    let soft = mix(0.055, 0.018, beside);
    let path = clamp(1.0 - weights.r - weights.g - weights.b, 0.0, 1.0);

    // Judged against what the path leaves, or turf would show along it on the beach.
    // What lies here, before any of it is painted: most places are one thing, and only that is worked out.
    var bare = smoothstep(0.50 - soft, 0.50 + soft, weights.r / max(1.0 - path, 0.05) + edge);
    var worn = smoothstep(0.475 - soft * 1.2, 0.475 + soft * 1.2, path + edge * 0.8);
    var rocky = smoothstep(0.42, 0.54, weights.b + edge * 0.9);
    // Where nothing green or trodden was painted, what is not sand is rock: between the two turf came through.
    rocky = max(rocky, (1.0 - bare) * (1.0 - smoothstep(0.0, 0.06, weights.g + path)));
    // Turf stands a little proud, and shades what lies along it.
    var turf_shade = 0.38 * here * bare * (1.0 - smoothstep(0.50, 0.60, weights.r / max(1.0 - path, 0.05) + edge)) * smoothstep(0.02, 0.2, weights.g);
    var worn_shade = 0.34 * here * worn * (1.0 - smoothstep(0.48, 0.60, path + edge * 0.8)) * smoothstep(0.02, 0.2, weights.g);
    if joins.known {
        // In metres now, so no border swims as you come nearer. Beyond what a
        // pixel can show it is soft.
        let blur = 0.004 + from_eye * 0.0012;
        var rag = 0.0;
        if beside > 0.0 { rag = (noise2(p.xz * 31.0) * 0.010 + noise2(p.xz * 74.0) * 0.006) * beside; }
        bare = 1.0 - smoothstep(-blur, blur, joins.at.x + rag * 0.8);
        worn = bare * smoothstep(-0.03 - blur, 0.03 + blur, joins.at.y + rag * 2.5);
        rocky = bare * smoothstep(-blur * 2.0, blur * 2.0, joins.at.z + rag);
        turf_shade = 0.40 * here * bare * smoothstep(-0.09, 0.0, joins.at.x);
        worn_shade = 0.0;
    }
    var c = surface.sand.rgb;
    var thatch = 0.0;
    if (1.0 - bare) * (1.0 - worn) * (1.0 - rocky) > 0.0 {
        // Brush strokes run along the slope in two tones.
        c = turf(broad, mid);
        c *= 1.0 + 0.10 * smoothstep(0.1, 0.35, fine) - 0.08 * smoothstep(-0.1, -0.4, fine);
        // Thatch between the blades.
        if beside > 0.0 && weights.g > 0.3 {
            thatch = straws(p.xz * 13.0) + straws(vec2<f32>(p.x * 0.8 - p.z * 0.6, p.x * 0.6 + p.z * 0.8) * 17.0 + 5.3)
                + straws(vec2<f32>(p.x * 0.5 + p.z * 0.87, p.z * 0.5 - p.x * 0.87) * 22.0 + 11.9) + noise2(p.xz * 9.0) * 0.5 - 0.2;
            thatch += straws(vec2<f32>(p.x * 0.3 + p.z * 0.95, p.z * 0.3 - p.x * 0.95) * 9.0 + 31.0) + straws(vec2<f32>(p.x * 0.95 + p.z * 0.3, p.z * 0.95 - p.x * 0.3) * 29.0 + 47.0);
            // Dark mould and moss under it all, showing through where it is thin.
            let thin = smoothstep(-0.15, 0.45, noise2(p.xz * 3.7 + 8.0) * 0.6 + noise2(p.xz * 16.0) * 0.4 + noise2(p.xz * 43.0) * 0.25);
            c = mix(c, mix(vec3<f32>(0.050, 0.044, 0.026), vec3<f32>(0.036, 0.058, 0.020), smoothstep(-0.2, 0.3, noise2(p.xz * 5.1))), thin * 0.38 * beside);
            // Dead ones are straw, live ones green.
            c = mix(c, vec3<f32>(0.255, 0.215, 0.115), smoothstep(0.35, 1.4, thatch) * 0.55 * beside);
        }
        c *= 1.0 + thatch * 0.20 * beside;
        // Under a mat of chickweed: deep shade with lower leaves in it. Past where
        // the plants are drawn (`vertex` above) the ground stands in for the mat.
        // Nothing is planted on steep faces: `grow_on` in grass.rs.
        if weights.g > 0.3 && from_eye < 320.0 && lie > 0.66 {
            let mat = smoothstep(0.08, 0.85, chickweed_at(p.xz, 1.0 - weights.r - weights.g) * weights.g + fringe) * smoothstep(0.66, 0.78, lie);
            if mat > 0.0 {
                let under = max(leaflets(p.xz * 27.0), leaflets(vec2<f32>(p.x * 0.8 - p.z * 0.6, p.x * 0.6 + p.z * 0.8) * 31.0 + 4.7) * 0.8);
                let shade = mix(vec3<f32>(0.010, 0.020, 0.010), vec3<f32>(0.030, 0.062, 0.028), under);
                let top = mix(vec3<f32>(0.046, 0.090, 0.038), c, 0.45) * (1.0 + 0.45 * noise2(p.xz * 13.0) * here + 0.25 * fine);
                let away = smoothstep(6.5, 11.0, from_eye);
                c = mix(c, mix(shade, top, away), mat * (1.0 - smoothstep(160.0, 320.0, from_eye)));
            }
        }
        // Where the last mallow leaves go, the ground takes over their dark patches, or a line shows where they stop.
        let leaves_end = ends(33.0, 1.0, p.xz);
        if weights.g > 0.3 && from_eye > leaves_end * 0.5 && from_eye < 400.0 && lie > 0.66 {
            let many = mallow_at(p.xz, 1.0 - weights.r - weights.g) * weights.g * smoothstep(0.66, 0.78, lie);
            if many > 0.0 {
                // Single leaves with turf between, as long as they can be told apart; then what they come to.
                let apart = 1.0 - smoothstep(60.0, 130.0, from_eye);
                let leafy = mix(0.52, smoothstep(-0.22, 0.20, noise2(p.xz * 5.3) + 0.6 * noise2(p.xz * 11.0)), apart);
                c = mix(c, vec3<f32>(0.038, 0.080, 0.038), many * leafy * 0.85 * smoothstep(leaves_end * 0.5, leaves_end * 0.95, from_eye) * (1.0 - smoothstep(220.0, 400.0, from_eye)));
            }
        }
        // Past the last blades the ground carries them in paint: hummocks with a lit and a shaded side, dry tussocks in company.
        // Each size goes before a point of the screen gets as wide as half of it, or it would flicker for whoever flies.
        // Blades hide the ground from whoever stands on it. From above they are thin lines with the ground between them, so there
        // the paint begins close by, however far out blades are drawn (the owner's note 77, 34 m up).
        let steep = abs(dot(facet, drawn - view.world_position.xyz)) / max(from_eye, 0.01);
        let above = smoothstep(0.22, 0.55, steep) * smoothstep(9.0, 20.0, from_eye);
        let rough_from = mix(further(14.0), 12.0, above);
        if weights.g > 0.3 && from_eye > rough_from && from_eye < 1000.0 && lie > 0.62 {
            let come = smoothstep(rough_from, mix(further(52.0), 34.0, above), from_eye) * (1.0 - smoothstep(600.0, 1000.0, from_eye)) * smoothstep(0.30, 0.75, weights.g) * smoothstep(0.62, 0.78, lie);
            let across = from_eye * 0.0011 / max(steep, 0.20);
            let wide = 1.0 - smoothstep(0.16, 0.50, across * 0.26);
            let mean = 1.0 - smoothstep(0.16, 0.50, across * 1.25);
            let small = 1.0 - smoothstep(0.16, 0.50, across * 3.1);
            let sunward = p.xz + air.moon.xz / max(length(air.moon.xz), 0.05) * 0.22;
            var side = 0.0;
            var tops = 0.0;
            if wide > 0.0 { side += (noise2(p.xz * 0.26 + 3.0) - noise2(sunward * 0.26 + 3.0)) * 0.50 * wide; }
            if mean > 0.0 {
                let clump = noise2(p.xz * 1.25 + 21.0);
                // From above big clumps look like camouflage: there the small ones carry it.
                side += (clump - noise2(sunward * 1.25 + 21.0)) * mix(0.70, 0.22, above) * mean;
                tops = clump * mix(1.0, 0.45, above);
            }
            if small > 0.0 {
                let tuft = noise2(p.xz * 3.1 + 47.0);
                side += (tuft - noise2(sunward * 3.1 + 47.0)) * mix(0.40, 0.34, above) * small + tuft * 0.22 * above * small; // not all of it lit from one side, or it looks brushed
                tops += tuft * 0.75 * small;
            }
            // Single tufts, a hand wide: only where a point of the screen is finer than that, on a sharp screen or low over the ground.
            let single = above * (1.0 - smoothstep(0.16, 0.50, across * 6.7));
            if single > 0.0 {
                let one = noise2(p.xz * 6.7 + 83.0);
                side += (one - noise2(sunward * 6.7 + 83.0)) * 0.34 * single;
                tops += one * 0.55 * single;
            }
            // Where no single one shows any more, their mean stays, or the slope would change its colour with the distance.
            let company = smoothstep(-0.25, 0.45, noise2(p.xz * 0.075 + 12.0) + 0.35 * mid);
            let dry = mix(0.30, smoothstep(0.12, 0.62, tops), mean) * company;
            let foot = mix(0.30, smoothstep(0.05, -0.55, tops), mean);
            c = mix(c, vec3<f32>(0.190, 0.172, 0.082), dry * 0.38 * come);
            // Growth in clumps of one to three metres: lush and dark here, thin and light there.
            let growth = noise2(p.xz * 0.42 + 91.0) + 0.55 * noise2(p.xz * 0.95 + 33.0) * mean;
            c = mix(c, c * vec3<f32>(0.56, 0.68, 0.58), smoothstep(0.05, 0.50, growth) * 0.75 * come * wide);
            c = mix(c, c * vec3<f32>(1.42, 1.26, 1.02), smoothstep(0.05, 0.55, -growth) * 0.65 * come * wide);
            c *= 1.0 + come * (clamp(side * 0.70, -0.24, 0.26) - mix(0.24, 0.13, above) * foot);
            // Tussocks with dark hollows between, or a slope seen from afar looks brushed on. Each size is there for as long as a point
            // of this very screen, or of the scope, is well smaller than it. Turned against one another, or the squares of the noise show.
            let point = from_eye * 2.0 / (view.viewport.w * view.clip_from_view[1][1]) / max(steep, 0.20);
            let seen = 1.0 - smoothstep(vec3<f32>(0.24), vec3<f32>(0.56), point * vec3<f32>(0.95, 2.1, 4.3));
            if seen.x > 0.0 && air.sky[4].w > 0.0 {
                let large = noise2(vec2<f32>(p.x * 0.80 + p.z * 0.51, p.z * 0.80 - p.x * 0.51) + 11.0);
                var middle = 0.0;
                var little = 0.0;
                if seen.y > 0.0 { middle = noise2(vec2<f32>(p.x * 1.12 - p.z * 1.78, p.z * 1.12 + p.x * 1.78) + 27.0); }
                if seen.z > 0.0 { little = noise2(vec2<f32>(p.x * 3.9 + p.z * 1.8, p.z * 3.9 - p.x * 1.8) + 53.0) * seen.z; }
                // The large ones are torn by the smaller, so that no edge runs on for long.
                var tussocks = (smoothstep(-0.70, 0.32, large + 0.75 * middle * seen.y + 0.35 * little) - 0.66) * 0.62 * seen.x;
                tussocks += (smoothstep(-0.70, 0.32, middle + 0.8 * little) - 0.66) * 0.50 * seen.y + little * 0.20;
                // Many here and few there, not all of them equally dark; and on dry turf they are pale, or they stand on it like camouflage.
                let dry_turf = smoothstep(-0.20, 0.50, broad + mid * 0.45);
                tussocks *= mix(0.38, 1.0, company) * mix(1.0, 0.62, max(dry_turf, dry)) * clamp(0.90 + 0.55 * growth, 0.55, 1.25);
                tussocks = clamp(tussocks * come, -0.55, 0.36);
                // The tops are drier than what lies deep.
                c *= 1.0 + tussocks * select(vec3<f32>(1.0), vec3<f32>(1.22, 1.08, 0.80), tussocks > 0.0);
            }
        }
        // Under close pines: brown needles, red where they are fresh, grey where old, with moss in the hollows.
        var needles = needles_torn(p.xz, surface.wood);
        if needles > 0.0 {
            var lying = 0.0;
            if beside > 0.0 { lying = needle_bed(p.xz) * beside; }
            // Out in the grass lie the old ones, thinly, and single needles reach across the rim.
            let astray = 1.0 - smoothstep(0.15, 0.75, needles_at(p.xz, surface.wood));
            needles = smoothstep(0.30, 0.70 + 0.10 * astray, needles + fringe * 2.0 + fine * 0.35 + 0.16 * lying * astray) * (1.0 - 0.12 * astray);
            let fresh = smoothstep(-0.4, 0.45, mid + fine * 0.4) * (1.0 - 0.75 * astray);
            var bed = mix(vec3<f32>(0.066, 0.044, 0.029), vec3<f32>(0.128, 0.076, 0.041), fresh);
            bed = mix(bed, vec3<f32>(0.048, 0.060, 0.022), smoothstep(0.28, 0.55, noise2(p.xz * 0.9 + 60.0) + fine * 0.3) * 0.6);
            bed *= 1.0 + 0.30 * lying + 0.22 * noise2(p.xz * 13.0) * here;
            thatch = mix(thatch, lying * 0.8, needles);
            c = mix(c, bed, needles);
        }
        // Under the redwoods: their red-brown sprays, dark duff between, and sorrel in patches.
        var duff = needles_at(p.xz, surface.grove);
        if duff > 0.0 {
            duff = smoothstep(0.35, 0.65, duff + fringe * 2.0 + fine * 0.35);
            var bed = mix(vec3<f32>(0.052, 0.031, 0.021), vec3<f32>(0.140, 0.066, 0.036), smoothstep(-0.45, 0.5, mid + fine * 0.5));
            var lying = 0.0;
            if beside > 0.0 { lying = needle_bed(p.xz * 0.62) * beside; }
            bed *= 1.0 + 0.34 * lying + 0.24 * noise2(p.xz * 11.0) * here;
            // Far off, where no single leaf shows, a patch thins out over a wider, broken rim.
            let rim = smoothstep(5.0, 16.0, from_eye);
            let grows = noise2(p.xz * 0.34 + 17.0) + 0.5 * noise2(p.xz * 1.3 + 4.0) + fine * (0.18 + 0.30 * rim);
            let overgrown = smoothstep(0.10 - 0.16 * rim, 0.34 + 0.40 * rim, grows);
            if overgrown > 0.0 {
                var leaf = vec2<f32>(0.62, 0.86); // what the leaves come to where they are too small to see
                if beside > 0.0 {
                    // Three storeys, each turned against the others, or the rows they stand in show.
                    let sway = vec2<f32>(noise2(p.xz * 2.1), noise2(p.xz * 2.1 + 40.0)) * 0.9;
                    let low = sorrel(p.xz * 12.0 + sway);
                    let mean = sorrel(vec2<f32>(p.x * 0.77 - p.z * 0.64, p.x * 0.64 + p.z * 0.77) * 10.0 + 23.7 + sway);
                    let over = sorrel(vec2<f32>(p.x * 0.34 + p.z * 0.94, p.z * 0.34 - p.x * 0.94) * 7.5 + 57.1 - sway);
                    var tone = mix(low.y * 0.50, mean.y * 0.78, mean.x);
                    tone = mix(tone, over.y * 1.05, over.x);
                    leaf = mix(leaf, vec2<f32>(max(low.x, max(mean.x, over.x)), tone), beside);
                }
                bed = mix(bed * (1.0 - 0.35 * overgrown), vec3<f32>(0.086, 0.142, 0.044) * leaf.y, overgrown * leaf.x);
            }
            thatch = mix(thatch, lying * 0.8, duff);
            c = mix(c, bed, duff);
        }
        if joins.known {
            // Bare earth and roots under the lip.
            let earth = smoothstep(0.12, 0.60, -joins.at.w + fringe * 1.5);
            if earth > 0.0 {
                let roots = noise2(vec2<f32>((p.x + p.z) * 90.0, p.y * 14.0)) * 0.6 + noise2(p.xz * 47.0 + p.y * 60.0) * 0.5;
                c = mix(c, vec3<f32>(0.088, 0.060, 0.038) * (1.0 + 0.55 * roots * here), earth);
            }
        }
    }
    var rough = 0.97;

    if bare > 0.0 {
        let near = 1.0 - smoothstep(6.0, 22.0, distance(drawn, view.world_position.xyz));
        var ripples = 0.0;
        if near > 0.0 { ripples = noise2(vec2<f32>(p.x * 1.1 + mid * 1.5, p.z * 3.6 + broad * 4.0)); }
        var sand = surface.sand.rgb * (1.0 + 0.09 * near * smoothstep(-0.1, 0.3, ripples) + 0.16 * broad + 0.05 * mid);
        @if(!SMALL) {
            // Dry sand above the tide: the wind lays it in ripples a hand apart, darker in the troughs, here more, there less.
            let ridged = 1.0 - smoothstep(9.0, 26.0, from_eye);
            if ridged > 0.0 && weights.r > 0.2 {
                let blown = smoothstep(0.9, 1.8, p.y - surface.kind.z) * smoothstep(-0.35, 0.25, noise2(p.xz * 0.13 + 7.0));
                let across = p.x * 0.42 + p.z * 0.91 + noise2(p.xz * 0.7) * 0.32 + noise2(p.xz * 2.3) * 0.07;
                let ridge = sin(across * 44.0);
                sand *= 1.0 + blown * ridged * (0.085 * ridge - 0.05 + 0.05 * noise2(p.xz * 61.0) * beside);
            }
        }
        c = mix(c, sand, bare);
    }
    c *= 1.0 - turf_shade;

    if worn > 0.0 {
        let trod = surface.path.rgb * (1.0 + 0.12 * mid + 0.07 * smoothstep(0.2, 0.4, fine));
        c = mix(c, trod, worn);
    }
    c *= 1.0 - worn_shade;
    // Trodden earth: grit, small stones, damp patches.
    var grit_path = 0.0;
    var chip = 0.0;
    if worn * here > 0.01 {
    grit_path = noise2(p.xz * 47.0) * 0.6 + noise2(p.xz * 19.0) * 0.5;
    c *= 1.0 + worn * beside * grit_path * 0.16;
    let small = pebbles(p.xz * 11.0);
    let tiny = pebbles(p.xz * 27.0 + 3.7);
    chip = max(small.x, tiny.x * 0.45);
    let stone_tone = select(tiny.y, small.y, small.x > 0.02);
    // Each sits in its own small shadow.
    c *= 1.0 - worn * here * 0.45 * max(small.z, tiny.z * 0.6);
    c = mix(c, surface.rock.rgb * (0.65 + 0.75 * stone_tone), worn * here * smoothstep(0.0, 0.10, chip) * 0.85);
    }

    if rocky > 0.0 {
        // Tilted beds of stone, picked out in two tones, lit on their ledges.
        let bed = p.y * 1.15 + fbm2(p.xz * 0.16) * 1.8;
        let layer = hash_step(bed);
        let stone = mix(surface.rock_dark.rgb, surface.rock.rgb, clamp(0.25 + layer * 0.6 + lie * 0.6 + mid * 0.25, 0.0, 1.0));
        c = mix(c, stone, rocky);
        rough = mix(rough, 0.9, rocky);
    }

    // The tide leaves everything near it dark and shining.
    let tide = surface.kind.z + air.sky[1].w + 0.24 + mid * 0.10 + broad * 0.08;
    let wet = 1.0 - smoothstep(-0.05, 0.10, p.y - tide);
    c = mix(c, mix(surface.wet.rgb, c * 0.45, rocky), wet);
    rough = mix(rough, 0.72, wet);

    // Up close: grain, wind ripples, cracks and footprints.
    let dist = distance(drawn, view.world_position.xyz);
    let close = 1.0 - smoothstep(5.0, 16.0, dist);
    let closer = 1.0 - smoothstep(2.0, 7.0, dist);
    let sandy = bare * (1.0 - rocky) * (1.0 - worn);
    var lean = vec3<f32>(0.0);
    var relief = beside * ((1.0 - max(bare, worn)) * (0.012 + thatch * 0.0016) + worn * (grit_path * 0.0009 + chip * 0.009)) * (1.0 - rocky);
    if rocky > 0.01 && dist < 1500.0 {
        // Two slanted slices through the rock for its walls, and the plan for its
        // tops, so no face is ever smeared. One passes into the other: where they
        // changed over at once there was a line, and every triangle was a tile.
        let mid_far = 1.0 - smoothstep(further(18.0), further(45.0), dist);
        let closer_rock = 1.0 - smoothstep(2.5, 9.0, dist);
        let level = smoothstep(0.70, 0.86, lie);
        let q = select(vec2<f32>(p.x + p.z * 0.7, p.y * 1.5 + p.z * 0.35), p.xz, level > 0.5);
        let q2 = select(vec2<f32>(p.z - p.x * 0.6, p.y * 1.4 - p.x * 0.3), vec2<f32>(p.z * 0.8 - p.x * 0.6, p.x * 0.8 + p.z * 0.6), level > 0.5);
        var s = skin(q, q2, mid_far, close, closer_rock);
        if level > 0.0 && level < 1.0 {
            let other = level <= 0.5;
            let o = skin(select(vec2<f32>(p.x + p.z * 0.7, p.y * 1.5 + p.z * 0.35), p.xz, other),
                select(vec2<f32>(p.z - p.x * 0.6, p.y * 1.4 - p.x * 0.3), vec2<f32>(p.z * 0.8 - p.x * 0.6, p.x * 0.8 + p.z * 0.6), other), mid_far, close, closer_rock);
            let k = select(1.0 - level, level, other);
            s = Skin(mix(s.lumps, o.lumps, k), mix(s.grit, o.grit, k), mix(s.speck, o.speck, k), mix(s.pit, o.pit, k), mix(s.crack, o.crack, k));
        }
        // Rock keeps its shapes to the far end of the island, each as long as a point of the screen is smaller than it.
        let across = dist * 0.0011;
        let lumps = s.lumps * (1.0 - smoothstep(0.08, 0.22, across));
        let grit = s.grit;
        relief += rocky * mid_far * lumps * 0.05 + rocky * close * grit * 0.0035;
        c *= 1.0 + rocky * (lumps * 0.20 * mid_far + grit * 0.10 * close);
        c *= 1.0 + rocky * closer_rock * (s.speck * 0.13 - s.pit * 0.22);
        c *= 1.0 - rocky * mid_far * s.crack * 0.55;
        relief += rocky * closer_rock * (s.speck * 0.0006 - s.pit * 0.0018) - rocky * close * s.crack * 0.006;
        if sort() == 1.0 {
            let face = rocky * (1.0 - smoothstep(0.55, 0.78, lie));
            // Edges are chipped, coarse and fine.
            let chips = lumps * 0.05 + noise2(q * 7.0) * 0.018 + noise2(q2 * 19.0) * 0.009 * close;
            var b = Strata(0.0, 0.0, 0.5, 0.5, 0.0);
            let still = 1.0 - smoothstep(further(35.0), further(80.0), dist);
            if face > 0.01 && still > 0.0 { b = strata(p, facet, chips); }
            b.own = mix(0.5, b.own, still);
            b.out = mix(0.5, b.out, still);
            if face > 0.0 {
                // Hard beds are pale and warm; soft ones between are dark, and split fine.
                let hard = smoothstep(0.25, 0.70, b.out);
                let leaves = noise2(vec2<f32>((p.y + p.x * 0.07 - p.z * 0.05 + chips) * 38.0, dot(p.xz, vec2<f32>(0.8, 0.6)) * 1.3));
                var bedded = mix(vec3<f32>(0.120, 0.104, 0.098), vec3<f32>(0.305, 0.248, 0.180), hard) * (0.86 + 0.28 * b.own);
                bedded *= 1.0 + leaves * (1.0 - hard) * 0.45 * mid_far;
                bedded *= 1.0 + lumps * 0.30 + grit * 0.16 * close;
                // Iron weeps out of some beds, and rain draws it down.
                let weep = smoothstep(0.05, 0.55, noise2(vec2<f32>(dot(p.xz, vec2<f32>(0.8, 0.6)) * 1.9 + noise2(q * 2.0) * 0.3, p.y * 0.45)) + noise2(q * 3.1) * 0.25);
                bedded = mix(bedded, vec3<f32>(0.215, 0.118, 0.062), weep * 0.45 * (0.4 + 0.6 * hard));
                // The oldest faces have gone grey.
                bedded = mix(bedded, vec3<f32>(0.190, 0.185, 0.182) * (0.9 + 0.2 * b.own), smoothstep(-0.1, 0.45, noise2(q * 0.55 + 19.0)) * 0.55);
                c = mix(c, bedded, face * 0.88);
            }
            c *= 1.0 + face * still * (b.light * 0.9 - b.dark * 0.78);
            // From far off the joints are gone, but the beds still show as bands.
            let bedding = p.y + p.x * 0.07 - p.z * 0.05 + noise2(p.xz * 0.13) * 0.45;
            let band = noise2(vec2<f32>(bedding * 1.9, p.x * 0.02 + p.z * 0.03)) * (1.0 - smoothstep(0.25, 0.60, across));
            let away = smoothstep(12.0, 45.0, dist);
            c *= 1.0 + face * away * band * 0.75;
            if dist > 30.0 {
                let gone = 1.0 - mid_far;
                // The thick courses, and thin dark partings while they are wider than a point.
                let thick = noise2(vec2<f32>(bedding * 0.55 + 7.0, p.x * 0.01 - p.z * 0.013));
                let parts = smoothstep(0.16, 0.0, abs(noise2(vec2<f32>(bedding * 3.4 + 31.0, p.x * 0.05 + p.z * 0.06)))) * (1.0 - smoothstep(0.10, 0.24, across));
                c *= 1.0 + face * (gone * thick * 0.30 - (1.0 - still) * parts * 0.30);
                // Bare slabs on the slope: worn and stained in patches, long cracks, the beds they cut across.
                let slab = rocky * (1.0 - face) * gone;
                if slab > 0.01 {
                    let worn_down = noise2(p.xz * 0.22 + 5.0) * 0.6 + noise2(p.xz * 0.71 + 15.0) * 0.45 * (1.0 - smoothstep(0.25, 0.70, across));
                    let line = abs(noise2(vec2<f32>(p.x * 0.8 + p.z * 0.6, (p.z * 0.8 - p.x * 0.6) * 0.45) * 0.62 + 9.0));
                    let cracks = smoothstep(0.10 + across * 0.30, 0.0, line) * (1.0 - smoothstep(0.20, 0.55, across));
                    c = mix(c, c * vec3<f32>(1.16, 1.02, 0.82), slab * smoothstep(-0.1, 0.4, worn_down));
                    c *= 1.0 + slab * (worn_down * 0.38 + band * 0.50 + thick * 0.22 - cracks * 0.42);
                }
            }
            // Each block leans its own way. As a step in height it would draw
            // a dotted line wherever two blocks meet without a gap.
            lean = face * still * (vec3<f32>(b.own, fract(b.own * 13.1), fract(b.own * 7.3)) - 0.5) * vec3<f32>(0.55, 0.30, 0.55);
            lean.y += face * still * b.lean;
        }
        if sort() == 4.0 {
            // Boulders, as in reference/mine/lake-shore: some grey, some tan,
            // and eaten into hollows on top. Their flat faces are in the mesh; drawn here they had straight edges.
            var kin = smoothstep(-0.25, 0.25, noise2(p.xz * 0.31 + 12.0));
            // On the hill they came out of the grey rock they stand on: `grey_stone` in painted.rs.
            @if(WET) { if special() > 6.5 { kin *= 0.12; c *= 1.35; } }
            let one = joins.at.y;
            kin = mix(kin, 0.25, one);
            c *= mix(vec3<f32>(0.92, 0.97, 1.05), vec3<f32>(1.22, 1.02, 0.80), kin);
            // From the place itself, not `q`: that changes over from one slice to the other, and
            // whatever hangs on it alone gets a straight edge there.
            let eaten = noise3(p * 3.7 + 2.0);
            let hollow = smoothstep(0.02, 0.48, eaten + noise3(p * 8.3) * 0.35);
            var holes = 0.0;
            if close > 0.0 {
                // Few, in patches, and of every size: all alike they look like hammered clay.
                let where_ = smoothstep(0.05, 0.40, noise3(p * 1.4 + 23.0)) * close;
                if where_ > 0.0 { holes = smoothstep(0.25, 0.70, noise3(p * 12.0 + 6.0) + noise3(p * 29.0) * 0.45) * where_; }
            }
            // Cracks along the beds, as in reference/rock-turf: a few long ones, that end somewhere.
            let bed = (p.y + p.x * 0.11 - p.z * 0.08 + noise2(p.xz * 0.9 + 3.0) * 0.10 + noise2(p.xz * 6.0) * 0.012) * 3.1;
            let thin = 0.004 + dist * 0.0012;
            let ends = smoothstep(0.0, 0.25, noise2(vec2<f32>((p.x + p.z) * 0.8, floor(bed) * 5.3)));
            // As wide on a slope as on a wall; and none on a flat top, where a bed would show as a broad band.
            let steep = sqrt(max(1.0 - facet.y * facet.y, 0.0001));
            let crack = (1.0 - smoothstep(thin, thin * 2.5, abs(fract(bed) - 0.5) / (3.1 * steep))) * ends * smoothstep(0.35, 0.65, steep) * mid_far;
            relief -= mid_far * hollow * 0.018 + holes * 0.003 + crack * 0.010;
            c *= 1.0 - mid_far * hollow * 0.20 * (1.0 - 0.6 * one) - holes * 0.14 - crack * 0.45;
            // Rust in the hollows, pale on the worn ridges between.
            c = mix(c, vec3<f32>(0.190, 0.110, 0.066), hollow * kin * 0.35 * mid_far * (1.0 - one));
            c *= 1.0 + mid_far * 0.28 * (1.0 - 0.75 * one) * smoothstep(0.05, 0.40, -eaten);
        }
        // Lichen and salt in pale blots.
        if mid_far > 0.0 {
            var specks = 0.0;
            if close > 0.0 { specks = noise3(p * 21.0) * 0.22 * close; }
            let blot = smoothstep(0.30, 0.55, noise3(p * 2.7 + 40.0) + specks) * smoothstep(0.2, 0.8, lie + 0.3);
            c = mix(c, vec3<f32>(0.27, 0.255, 0.20), blot * rocky * mid_far * 0.35 * (1.0 - 0.7 * select(joins.at.y, 0.0, joins.known)));
        }
        if (joins.known || joins.at.x > 0.0) && wet < 1.0 && lie > 0.15 {
            // As at reference/rock-turf/05.jpg: moss and soil creep out from the
            // turf over the stone, first into its cracks and hollows, and thin out.
            // On loose rock, which has no borders, `at.x` is how well it holds.
            let from_turf = select(joins.at.x, exp(min(joins.at.x, 0.0) * 1.7), joins.known);
            var hold = -lumps * 0.75 + s.crack * 0.45 + noise3(p * 1.3 + 7.0) * 0.30;
            if close > 0.0 { hold += (noise3(p * 17.0) + noise3(p * 43.0) * 0.6) * 0.30 * close; }
            let grows = rocky * (1.0 - wet) * smoothstep(0.15, 0.55, lie);
            let soil = grows * smoothstep(0.30, 0.85, hold * 0.8 + from_turf * 1.05);
            c = mix(c, vec3<f32>(0.098, 0.074, 0.046) * (1.0 + 0.4 * grit), soil * 0.75);
            let moss = grows * smoothstep(0.50, 0.74, hold + from_turf * 0.62);
            var tufts = 0.0;
            if close > 0.0 { tufts = noise3(p * 38.0) + noise3(p * 95.0) * 0.6; }
            let hue = smoothstep(-0.35, 0.35, noise3(p * 0.9 + 3.0));
            c = mix(c, mix(vec3<f32>(0.052, 0.064, 0.026), vec3<f32>(0.118, 0.102, 0.044), hue) * (1.0 + 0.55 * tufts * close), moss * 0.90);
            relief += moss * close * (0.010 + tufts * 0.0030);
        }
    }
    // What looks out of sand is worn smooth by it: with its full shapes, light that strikes flat made hard black flecks there.
    // Stones in fresh water (kind.w 6, `wet_stone`) are rolled smooth.
    if sort() == 4.0 && special() == 6.0 { relief *= 0.30; }
    // Also where a spot is half sand, half rock: half of the rock's shapes drew dotted lines and dents along the seam.
    let sanded = smoothstep(0.03, 0.20, weights.r) * (1.0 - smoothstep(0.0, 0.10, weights.g));
    relief *= 1.0 - sanded;
    if sandy > 0.01 && dist < 16.0 {
        let dry = 1.0 - wet;
        // Wind draws the sand up in long wandering ridges.
        let ridge = sin((p.x * 0.35 + p.z) * 21.0 + noise2(p.xz * 0.9) * 5.0 + noise2(p.xz * 2.6) * 1.6);
        relief += sandy * dry * close * ridge * 0.0020 * smoothstep(-0.3, 0.3, broad + 0.15);
        let grain = noise2(p.xz * 95.0) + noise2(p.xz * 41.0);
        c *= 1.0 + sandy * closer * grain * 0.075;
        relief += sandy * closer * grain * 0.00018;
        for (var i = 0; i < 24; i++) {
            // Six at a time: `trails` says where they lie. Nearly all sand is far from every one.
            if i % 6 == 0 {
                let trail = surface.trails[i / 6];
                let off = drawn.xz - trail.xy;
                if dot(off, off) >= trail.z { i += 5; continue; }
            }
            let print = surface.prints[i];
            let off = drawn.xz - print.xy;
            if dot(off, off) > 0.09 || dot(print.zw, print.zw) < 0.5 { continue; }
            let along = dot(off, print.zw);
            let across = dot(off, vec2<f32>(-print.w, print.z));
            // A heel and a sole, narrower between, with a pushed-up rim.
            let sole = length(vec2<f32>((along - 0.055) * 0.9, across * 1.75)) - 0.085;
            let heel = length(vec2<f32>(along + 0.095, across * 1.45)) - 0.048;
            // Sole and heel run together through the arch; dry sand slumps soft.
            let k = clamp(0.5 + 0.5 * (heel - sole) / 0.06, 0.0, 1.0);
            let foot = mix(heel, sole, k) - 0.06 * k * (1.0 - k) + noise2(p.xz * 34.0) * 0.006;
            let hollow = 1.0 - smoothstep(-0.050, 0.016, foot);
            let rim = smoothstep(-0.010, 0.022, foot) * (1.0 - smoothstep(0.022, 0.075, foot));
            // The tide smooths over whatever it reaches.
            let kept = sandy * (1.0 - wet * 0.65);
            relief += kept * (rim * 0.0035 - hollow * 0.017);
            c *= 1.0 - kept * hollow * 0.30;
        }
        // The sand's own ridges run out before the rock begins, where the ground does not know its borders in metres.
        if !joins.known {
            let to_rock = abs(weights.r / max(1.0 - path, 0.05) + edge - 0.50);
            relief *= mix(1.0, smoothstep(soft * 0.5, soft + 0.10, to_rock), sanded);
        }
    }
    // Rock between high and low water, on the island: dark from the sea, and green weed on what lies level and stays
    // damp longest, combed the way the water runs off. It thins out upwards; `up_shore` is above the middle level.
    if special() == 7.0 && rocky > 0.01 {
        let up_shore = p.y - surface.kind.z + mid * 0.14 + broad * 0.10;
        if up_shore < 1.0 {
            c *= 1.0 - rocky * (1.0 - wet) * 0.58 * (1.0 - smoothstep(0.45, 0.95, up_shore));
            // Weed only on the ground, and from far off it fades; the dark stays, or a line would travel with whoever flies.
            let seen = select(0.0, 1.0 - smoothstep(110.0, 220.0, dist), sort() == 1.0);
            if seen > 0.0 {
            let patches = noise2(p.xz * 0.42 + 9.0) * 0.75 + noise2(p.xz * 1.6 + 31.0) * 0.40 + fine * 0.22;
            var strand = 0.0;
            if close > 0.0 {
                // Fine threads in a slippery film, lying this way and that, with the stone's own grain between them.
                let bent = vec2<f32>(noise2(p.xz * 2.3 + 17.0), noise2(p.xz * 2.3 + 53.0)) * 0.16;
                let q = p.xz + bent;
                strand = (noise2(vec2<f32>(q.x * 0.8 + q.y * 0.6, (q.y * 0.8 - q.x * 0.6) * 0.30) * 58.0) * 0.6
                    + noise2(vec2<f32>(q.x * 0.5 + q.y * 0.87, (q.y * 0.5 - q.x * 0.87) * 0.25) * 135.0) * 0.7 * closer + noise2(p.xz * 13.0) * 0.8) * close;
            }
            let grown = seen * rocky * smoothstep(0.45, 0.80, lie) * (1.0 - smoothstep(0.30, 0.62, up_shore))
                * smoothstep(0.06, 0.42, patches + strand * 0.26 - max(up_shore, 0.0) * 0.55);
            let hue = clamp(0.30 + patches * 0.55 + strand * 0.30, 0.0, 1.0);
            c = mix(c, mix(vec3<f32>(0.022, 0.032, 0.013), vec3<f32>(0.098, 0.122, 0.034), hue) * (1.0 - 0.25 * wet), grown * 0.82);
            relief += grown * close * (0.002 + strand * 0.0010);
            rough = mix(rough, 0.60, grown);
            }
        }
    }
    return Ground(c, rough, rocky, wet, relief, lean);
}

// What sea water leaves of the light: red goes first, then green, and blue last.
// It is on its way twice, down from the surface and back up to the eye. That the
// water hides what lies deep, and has a colour of its own, is ocean.wesl's work: this
// only says which colours are left, so its blue and green are nearly clear.
const TAKES: vec3<f32> = vec3<f32>(0.32, 0.06, 0.04); // of each metre; with 0.55 of the red, kelp just under the surface was as green as grass

fn through_water(p: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let level = surface.kind.z + air.sky[0].w;
    let under = level - p.y;
    if under <= 0.0 || surface.kind.y < 0.0 { return vec3<f32>(1.0); } // or it is a boat
    let line = eye - p;
    let far = max(length(line), 0.001);
    // Under water the way to the eye is all water. From above, light bends at the
    // surface: however flat you look, it comes up no flatter than 41 degrees.
    let level_out = 1.0 - pow(clamp(line.y / far, 0.0, 1.0), 2.0);
    let up = select(under / sqrt(1.0 - level_out / 1.777), far, eye_under(p) > 0.0);
    // Weed keeps more of its red than it should: by the true sum golden kelp is green at noon.
    let takes = select(TAKES, vec3<f32>(0.10, 0.05, 0.04), sort() >= 16.0);
    return exp(-takes * (under * 1.15 + min(up, 30.0)));
}

// Layered rock, as at reference/cliff. Returns how deep in a gap this is, the
// block's own shade, and how far it stands out; the last two 0..1.
fn blocks(p: vec3<f32>, facet: vec3<f32>, ragged: f32) -> vec3<f32> {
    let level = (p.y + p.x * 0.07 - p.z * 0.05 + noise2(p.xz * 0.13) * 0.45 + ragged) / 0.40;
    // Beds of uneven thickness.
    let y = level + 0.38 * sin(level * 2.1) + 0.2 * sin(level * 0.73 + 2.0);
    let row = floor(y);
    // Joints run across whichever way the face looks.
    let across = vec2<f32>(0.8, 0.6);
    let side = normalize(facet.xz + vec2<f32>(0.0001, 0.0));
    let u = select(dot(p.xz, across), dot(p.xz, vec2<f32>(-0.6, 0.8)), abs(dot(side, across)) > 0.72);
    let x0 = (u + ragged) / 0.95 + hash2(vec2<f32>(row, 3.7)) * 9.0;
    let x = x0 + 0.40 * sin(x0 * 2.2 + row);
    let col = floor(x);
    let fy = fract(y);
    let fx = fract(x);
    let own = hash2(vec2<f32>(row * 1.7 + 0.3, col * 3.1 + 0.9));
    // Many joints never opened, and some beds are welded to the next: without
    // that, rock looks like a wall somebody built.
    let nearest = floor(x + 0.5);
    let shut_x = 0.5 * step(0.52, hash2(vec2<f32>(nearest * 1.9 + 4.0, row * 2.7)));
    let shut_y = 0.25 * smoothstep(0.05, 0.35, noise2(vec2<f32>(u * 0.45, floor(y + 0.5) * 3.3)));
    let gap = min(min(fy, 1.0 - fy) * 0.40 + shut_y, min(fx, 1.0 - fx) * 1.15 + shut_x);
    let own2 = hash2(vec2<f32>(col * 2.3 + 5.1, row * 1.3 + 7.7));
    return vec3<f32>(1.0 - smoothstep(0.004, 0.05 + 0.03 * own, gap), own, own2);
}

struct Strata {
    dark: f32,  // in a crack, or under the ledge above
    light: f32, // along the worn lip of a ledge
    own: f32,   // this block's own luck
    out: f32,   // how far its bed stands out: hard beds do, soft ones wear back
    lean: f32,  // lip turned up, underside turned down
}

// How far out the block of bed `row` at this spot stands. Joints are upright
// planes in two directions, so blocks are solid and have no seams.
fn stands_out(q: vec2<f32>, row: f32) -> vec3<f32> {
    let wide = 0.30 + 0.95 * hash2(vec2<f32>(row, 5.1));
    let a = q / wide + vec2<f32>(hash2(vec2<f32>(row, 1.7)), hash2(vec2<f32>(row, 8.3))) * 9.0;
    let cell = floor(a);
    let own = hash2(vec2<f32>(row * 1.7 + cell.y * 5.3 + 0.3, cell.x * 3.1 + 0.9));
    let bed = hash2(vec2<f32>(row * 2.3, 11.3));
    return vec3<f32>(0.62 * bed + 0.38 * own, own, wide);
}

// A cliff worn by weather, as at reference/cliff/03.jpg: thin beds of uneven
// thickness, hard ones standing out over soft ones, broken into blocks.
fn strata(p: vec3<f32>, facet: vec3<f32>, ragged: f32) -> Strata {
    let high = 0.20;
    let y0 = (p.y + p.x * 0.07 - p.z * 0.05 + noise2(p.xz * 0.13) * 0.45 + ragged) / high;
    // Beds swell and pinch out sideways, so no course runs level for long.
    let along = vec2<f32>(dot(p.xz, vec2<f32>(0.8, 0.6)), dot(p.xz, vec2<f32>(-0.6, 0.8)));
    let swell_a = noise2(along * 0.55 + 3.0) * 2.6;
    let swell_b = noise2(along * 0.31 + 17.0) * 2.4;
    let y = y0 + 0.36 * sin(y0 * 2.1 + swell_a) + 0.62 * sin(y0 * 0.73 + 2.0 + swell_b);
    // Metres to the bed above and the one below.
    let metre = high / max(1.0 + 0.756 * cos(y0 * 2.1 + swell_a) + 0.453 * cos(y0 * 0.73 + 2.0 + swell_b), 0.22);
    // Whole stretches hardly split: there the rock is one mass.
    let split = 0.22 + 0.78 * smoothstep(-0.62, -0.08, noise2(vec2<f32>(along.x + along.y, p.y * 1.6) * 0.42 + 9.0) + noise2(vec2<f32>(along.x - along.y, p.y * 1.3) * 1.3) * 0.40);
    let row = floor(y);
    let up = (1.0 - fract(y)) * metre;
    let down = fract(y) * metre;
    // Blocks long and short, their sides leaning, each bed its own way.
    let slant = (fract(y) - 0.5) * (hash2(vec2<f32>(row, 3.9)) - 0.5) * 0.40;
    let q = along + ragged * 2.6 + slant + vec2<f32>(noise2(along * 0.8 + 5.0), noise2(along * 0.9 + 25.0)) * 0.55;
    let here = stands_out(q, row);
    let above = stands_out(q, row + 1.0).x;
    let below = stands_out(q, row - 1.0).x;
    let over = max(above - here.x, 0.0);
    let lip = max(here.x - above, 0.0);
    let under = max(here.x - below, 0.0);

    // Joints, where the face crosses them and they have opened.
    let a = q / here.z + vec2<f32>(hash2(vec2<f32>(row, 1.7)), hash2(vec2<f32>(row, 8.3))) * 9.0;
    let nearest = floor(a + 0.5);
    let off = abs(a - nearest) * here.z;
    let side = normalize(facet.xz + vec2<f32>(0.0001, 0.0));
    let crosses = smoothstep(vec2<f32>(0.45), vec2<f32>(0.75), abs(vec2<f32>(dot(side, vec2<f32>(-0.6, 0.8)), dot(side, vec2<f32>(0.8, 0.6)))));
    let luck = vec2<f32>(hash2(vec2<f32>(nearest.x * 1.9 + 4.0, row * 2.7)), hash2(vec2<f32>(nearest.y * 2.7 + 9.0, row * 1.9)));
    let gap = (1.0 - smoothstep(vec2<f32>(0.003), vec2<f32>(0.010) + 0.030 * luck, off)) * crosses * smoothstep(vec2<f32>(0.25), vec2<f32>(0.60), luck);

    let parting = (1.0 - smoothstep(0.002, 0.014, up)) * 0.45;
    let shade = over * 2.1 * exp(-up / (0.022 + 0.15 * over));
    return Strata(
        clamp(max(shade, max(parting, max(gap.x, gap.y) * 0.85)), 0.0, 1.0) * split,
        lip * exp(-up / 0.030) * split,
        mix(0.5, here.y, split),
        mix(0.5, here.x, split),
        (1.5 * lip * exp(-up / 0.045) - 1.2 * under * exp(-down / 0.040)) * split,
    );
}

// Which way the flat triangle under this pixel faces.
fn facet_of(p: vec3<f32>, otherwise: vec3<f32>) -> vec3<f32> {
    let c = cross(dpdy(p), dpdx(p));
    let size = length(c);
    if !(size > 1e-12) { return otherwise; }
    return c / size;
}

// A second and a third number out of one that comes from the corners of a triangle. Such a one is never quite the same twice, and
// `hash2` makes another number altogether of its last digit: whole slates changed their shade under a still eye (note 139).
fn to_and_fro(x: f32) -> f32 { return abs(fract(x) * 2.0 - 1.0); }

// Which way a face looks along the ground, for laying a pattern on it: in whole steps, and by its own normal, never by
// `facet_of`. That one is told by neighbouring pixels and is out by a thousandth or so, and a place is metres from the
// middle of the world: times each other they threw the grain about by centimetres, another way each time the last digit
// of anything changed, and the roofs boiled (note 139).
fn steady_way(n: vec3<f32>, steps: f32) -> vec2<f32> {
    let turn = round(atan2(n.z, n.x + 0.0001) * steps / 6.2831853) * 6.2831853 / steps;
    return vec2<f32>(cos(turn), sin(turn));
}

// Inside the lighthouse: whitewash laid on by hand over rough courses, as in
// reference/lighthouse-inside/05.jpg. How light and what colour, then how high
// it stands. The stair is `stair` and the windows TOWER_WINDOWS in blender/.
@if(TOWER)
fn tower_wash(p: vec3<f32>, n: vec3<f32>, dist: f32) -> vec4<f32> {
    let off = vec2<f32>(p.x - air.tower[0].x, air.tower[0].y - p.z);
    let turn = atan2(off.y, off.x);
    let well = dot(off, off) < 4.1;
    let near = 1.0 - smoothstep(3.0, 11.0, dist);
    // Courses of stone, fourteen to the round so that they meet.
    let flat_along = dot(p.xz, normalize(vec2<f32>(-n.z, n.x) + vec2<f32>(0.00001, 0.0)));
    let warp = noise3(p * 1.7) * 0.05;
    let y = (p.y + warp) / 0.37;
    let row = floor(y);
    let x = select(flat_along / 0.86, turn * 2.228169, well) + warp + 0.5 * fract(row * 0.5) * 2.0;
    let edge = min(min(fract(y), 1.0 - fract(y)) * 0.37, min(fract(x), 1.0 - fract(x)) * 0.86);
    // Here and there so many coats lie on it that the joint is gone.
    let kept = smoothstep(-0.35, 0.45, noise3(p * 0.9 + 4.0));
    let joint = (1.0 - smoothstep(0.004, 0.034, edge)) * (0.25 + 0.75 * kept);
    let lump = noise3(p * vec3<f32>(4.2, 5.4, 4.2)) * 0.6 + noise3(p * 11.0 + 7.0) * 0.4;
    var fine = 0.0;
    if near > 0.0 { fine = noise3(p * 34.0) * near; }
    let blotch = noise3(p * 0.8 + 11.0) * 0.6 + noise3(p * 2.6) * 0.4;
    var c = vec3<f32>(1.0 + blotch * 0.10 + fine * 0.035) * (1.0 - joint * 0.17);
    // Old coats show yellow where the last one is thin.
    c = mix(c, c * vec3<f32>(0.93, 0.84, 0.66), smoothstep(0.05, 0.75, blotch + lump * 0.25) * 0.55);
    // It comes off in flakes, most of all low down where the damp rises.
    let low = 1.0 - smoothstep(0.1, 2.2, p.y - air.tower[1].x);
    let flake = smoothstep(0.60, 0.64, noise3(p * 2.3 + 21.0) * 0.62 + noise3(p * 8.0) * 0.30 + noise3(p * 23.0) * 0.14 * near + low * 0.20 + joint * 0.08);
    c = mix(c, vec3<f32>(0.47, 0.42, 0.36) * (1.0 + fine * 0.2 + lump * 0.2), flake * 0.8);
    c *= 1.0 - low * 0.12;
    if well {
        // Wet comes in at the sashes and runs down from the sills.
        for (var k = 0; k < 7; k++) {
            let faces = select(4.162610 + 1.570796 * f32(k), 2.591814, k == 6);
            let sill = 9.24 + 2.8 * f32(k);
            let down = sill - p.y;
            if down < 0.0 || down > 2.6 { continue; }
            let d = turn - faces;
            let aside = (d - 6.283185 * round(d / 6.283185)) * 1.95;
            let under = 1.0 - smoothstep(0.30, 0.62, abs(aside) + down * 0.06);
            let runs = smoothstep(-0.25, 0.65, noise2(vec2<f32>(aside * 11.0 + f32(k) * 9.0, p.y * 0.55)) + noise2(vec2<f32>(aside * 31.0, p.y * 0.9)) * 0.45);
            c *= mix(vec3<f32>(1.0), vec3<f32>(0.70, 0.60, 0.46), under * runs * (1.0 - smoothstep(0.3, 2.6, down)) * 0.85);
        }
        // Where each tread is let into the wall: shade below it, dirt above.
        let t = (turn - 3.220132) / 0.178024;
        let rise = 0.192051;
        let up = (p.y - air.tower[1].x) / rise - 1.0;
        // 35.29 treads to a turn: the first one overhead, and the one before it.
        let over = t + 35.294118 * ceil((up - t) / 35.294118);
        let next = select(over, over + 35.294118, floor(over) < up);
        let i = floor(next);
        let j = floor(next - 35.294118);
        let below = (i - up) * rise;
        if i > -0.5 && i < 115.5 { c *= 1.0 - 0.50 * exp(-below / 0.11) - 0.12 * exp(-below / 0.5); }
        let above = max((up - j) * rise, 0.0);
        if j > -0.5 { c *= 1.0 - 0.34 * exp(-above / 0.05) - 0.10 * exp(-(above - 1.0) * (above - 1.0) * 14.0); }
    }
    return vec4<f32>(c, lump * 0.0085 + fine * 0.0012 - joint * 0.0065 - flake * 0.0035);
}

// `bumped`, below, for the plaster in the tower. Its steepest joint tilts it by a third; what
// comes out steeper is a wrong guess where two triangles meet, and drew rows of single dark
// and light pixels up the wall. That is dropped, not capped.
@if(TOWER)
fn plastered(n: vec3<f32>, p: vec3<f32>, h: f32) -> vec3<f32> {
    let px = dpdx(p);
    let py = dpdy(p);
    let rx = cross(py, n);
    let ry = cross(n, px);
    let det = dot(px, rx);
    let slope = sign(det) * (dpdx(h) * rx + dpdy(h) * ry);
    let steep = length(slope) / max(abs(det), 1e-12);
    let fine = 1.0 - smoothstep(0.05, 0.30, max(length(px), length(py)));
    let tilted = n - slope / max(abs(det), 1e-12) * fine * (1.0 - smoothstep(0.38, 0.5, steep));
    return tilted / max(length(tilted), 1e-6);
}

// Tilt a surface as if it rose and fell by `h` metres (Mikkelsen's method).
fn bumped(n: vec3<f32>, p: vec3<f32>, h: f32) -> vec3<f32> {
    let px = dpdx(p);
    let py = dpdy(p);
    let rx = cross(py, n);
    let ry = cross(n, px);
    let det = dot(px, rx);
    let slope = sign(det) * (dpdx(h) * rx + dpdy(h) * ry);
    // Edge-on or tiny surfaces have no usable slope; dividing by it makes one
    // bad pixel, which bloom then spreads over the whole view.
    // Along the edges of triangles seen nearly edge-on the estimate runs wild
    // and draws dotted lines, so cap it, and drop bumps finer than a pixel.
    let step = max(length(px), length(py));
    let steepest = 0.75 * abs(det) * (1.0 - smoothstep(0.05, 0.30, step));
    let tilted = abs(det) * n - slope * min(1.0, steepest / max(length(slope), 1e-12));
    let size = length(tilted);
    if !(size > 1e-12) { return n; }
    return tilted / size;
}

// A redwood's bark, after the photographs in reference/redwood: broad soft ridges, crooked black clefts between them that
// open and shut, and every ridge a bundle of flat strands lying over one another, grey outside and cinnamon where it is torn.
struct Bark { color: vec3<f32>, deep: f32, stands: f32 }

// How far to the nearest cleft, in spacings, and how wide that one gapes here, 0 to 1. Each is one line up the trunk, so none closes to a ring.
fn cleft_at(x: f32, y: f32, start: f32) -> vec2<f32> {
    let k = floor(x + 0.5);
    let gape = noise2(vec2<f32>(k * 7.31 + 0.5, y * 0.62 + k * 3.7)) + 0.30 * noise2(vec2<f32>(k * 3.1 + 0.5, y * 3.3));
    return vec2<f32>(abs(x - k), smoothstep(start, start + 0.75, gape));
}

// `uv` in metres round the trunk and up it; `dot_wide` what one dot of the screen takes in of the way round.
fn redwood(uv: vec2<f32>, dot_wide: f32, seen: f32, dist: f32) -> Bark {
    let u = uv.x;
    let v = uv.y;
    let wind = u + noise2(vec2<f32>(u * 1.1, v * 0.40)) * 0.10 + noise2(vec2<f32>(u * 4.1 + 7.0, v * 1.3)) * 0.022;
    let f1 = 1.0 - smoothstep(0.25, 0.7, dot_wide * 21.0);
    let f2 = 1.0 - smoothstep(0.25, 0.7, dot_wide * 58.0);
    var rag = noise2(vec2<f32>(u * 19.0, v * 6.0)) * 0.0060;
    if f2 > 0.0 { rag += noise2(vec2<f32>(u * 47.0, v * 17.0 + 3.0)) * 0.0034 * f2; }
    let jag = noise2(vec2<f32>(u * 13.0 + 3.0, v * 4.2)) * 0.011 + rag * 1.5;
    // Two sets of clefts that wander across each other, so they fork.
    let one = cleft_at((wind + jag) * 5.6 + noise2(vec2<f32>(u * 1.9 + 4.0, v * 0.36)) * 0.75, v, -0.30);
    let two = cleft_at((wind + jag * 1.2) * 10.5 + noise2(vec2<f32>(u * 2.7 + 21.0, v * 0.55)) * 1.25, v, 0.02);
    let off = vec2<f32>(one.x / 5.6, two.x / 10.5);
    let wide = vec2<f32>(one.y * 0.021, two.y * 0.012);
    let soft = dot_wide * 0.8 + 0.0015;
    // The coordinates jump once on the way round, where u is 0: a cleft runs there and hides it.
    let join = 1.0 - smoothstep(0.010, 0.014 + soft, abs(u + jag));
    let cleft = max(max((1.0 - smoothstep(wide.x - soft, wide.x + soft, off.x)) * smoothstep(0.0, 0.12, one.y),
        (1.0 - smoothstep(wide.y - soft, wide.y + soft, off.y)) * smoothstep(0.0, 0.15, two.y) * (1.0 - smoothstep(0.25, 0.7, dot_wide * 16.0))), join);
    let ridge = smoothstep(-0.1, 1.0, min((off.x - wide.x) / 0.050 + (1.0 - one.y) * 0.75, (off.y - wide.y) / 0.034 + (1.0 - two.y) * 0.9)) * (1.0 - join);
    // Strands, each lying over the next like a shingle, and torn off somewhere.
    var shingle = 0.0;
    var gap = 0.0;
    var gap2 = 0.0;
    if f1 > 0.0 {
        let s = (wind + rag) * 21.0 + noise2(vec2<f32>(u * 2.2 + 5.0, v * 0.5)) * 0.5 + noise2(vec2<f32>(wind * 8.0, v * 1.1)) * 1.3;
        let k = floor(s);
        let t = s - k;
        let own = hash2(vec2<f32>(k, floor(v * 0.9 + hash2(vec2<f32>(k, 3.0)) * 7.0 + jag * 22.0)));
        shingle = ((t - 0.5) + (own - 0.5)) * 0.7 * f1;
        gap = (1.0 - smoothstep(0.03, 0.12 + dot_wide * 30.0, min(t, 1.0 - t))) * f1 * smoothstep(0.25, 0.7, own);
    }
    if f2 > 0.0 {
        let s = (wind + rag * 1.7) * 58.0 + noise2(vec2<f32>(wind * 23.0, v * 2.6)) * 1.5;
        let k = floor(s);
        let t = s - k;
        let own = hash2(vec2<f32>(k, floor(v * 3.1 + hash2(vec2<f32>(k, 5.0)) * 9.0 + noise2(vec2<f32>(u * 60.0, v * 9.0)) * 0.35)));
        shingle += ((t - 0.5) * 0.45 + (own - 0.5) * 0.75) * f2;
        gap2 = (1.0 - smoothstep(0.03, 0.16 + dot_wide * 60.0, min(t, 1.0 - t))) * f2 * smoothstep(0.35, 0.8, own);
    }
    var fibre = 0.0;
    let holds = seen * (1.0 - smoothstep(0.25, 0.7, dot_wide * 130.0));
    if holds > 0.0 { fibre = (noise2(vec2<f32>((wind + rag * 0.7) * 130.0, v * 4.2)) * 0.7 + noise2(vec2<f32>((wind + rag * 0.4) * 71.0 + 9.0, v * 2.0)) * 0.5) * holds; }
    // An arm's length away it is all threads.
    var thread = 0.0;
    let close = (1.0 - smoothstep(0.7, 4.0, dist)) * (1.0 - smoothstep(0.25, 0.7, dot_wide * 310.0));
    if close > 0.0 {
        thread = (noise2(vec2<f32>((wind + rag * 0.5) * 310.0, v * 9.0)) * 0.6
            + noise2(vec2<f32>((wind + noise2(vec2<f32>(u * 30.0, v * 22.0)) * 0.004) * 600.0, v * 21.0)) * 0.4) * close;
    }
    // What stands out is grey from the weather; deeper in and freshly torn it is red.
    let weather = smoothstep(-0.5, 0.5, noise2(vec2<f32>(u * 0.9 + 13.0, v * 0.22)) + 0.35 * noise2(vec2<f32>(u * 3.3, v * 0.9)));
    let out = clamp(ridge * 0.70 + shingle * 0.60 + weather * 0.70 - 0.78 + noise2(vec2<f32>(u * 11.0, v * 3.7)) * 0.22, 0.0, 1.0);
    let red = mix(vec3<f32>(0.140, 0.050, 0.027), vec3<f32>(0.212, 0.084, 0.038), smoothstep(-0.5, 0.5, noise2(vec2<f32>(u * 6.0, v * 0.8 + 3.0))));
    var c = mix(red, mix(vec3<f32>(0.120, 0.084, 0.064), vec3<f32>(0.178, 0.150, 0.126), weather), out);
    c *= max(1.0 + shingle * 0.34 + fibre * 0.34 + thread * 0.42, 0.2);
    c *= (1.0 - 0.70 * gap - 0.50 * gap2) * mix(0.50, 1.08, ridge);
    c = mix(c, vec3<f32>(0.012, 0.007, 0.006), cleft * 0.96);
    return Bark(c, ridge * 0.017 - cleft * 0.020 + shingle * 0.0050 - gap * 0.004 + fibre * 0.0013 + thread * 0.0009, shingle + ridge - 0.7);
}

// A shoot of pine: x across it from -1 to 1, y from root to tip, `own` its number.
// Gives how much light its needles hold there, or less than nothing between them.
fn needles(at: vec2<f32>, own: f32, foot: f32) -> vec2<f32> {
    let side = abs(at.x);
    let hand = select(0.0, 1.0, at.x > 0.0);
    var best = vec2<f32>(-1.0, 0.0);
    if side < 0.035 + foot && at.y < 0.80 { best = vec2<f32>(0.30, -1.0); }
    // Too far to see single needles, draw fewer and stouter ones: all of them, only
    // wider, close up into a smooth leaf.
    let fewer = select(1.0, select(0.55, 0.32, foot > 0.055), foot > 0.022);
    // Two combs over each other: one alone looks like a feather.
    for (var k = 0.0; k < 2.0; k += 1.0) {
        let steep = 0.52 + 0.22 * k;
        let rows = (15.0 - 3.0 * k) * fewer;
        let t = (at.y - side * steep + side * side * 0.14) * rows + hand * 0.5 + own * 0.37;
        let row = floor(t);
        let luck = hash2(vec2<f32>(row + own * 13.0, hand + k * 7.0 + own));
        let start = (row + 0.5 - hand * 0.5 - own * 0.37) / rows;
        if start < 0.0 || start > 0.86 { continue; }
        // They grow in bundles, some long and some short: that is what frays the
        // outline when single needles are too fine to see.
        let bundle = hash2(vec2<f32>(floor((row + k) / 2.0) + own * 5.0, hand + 3.0));
        let long = (0.70 + 0.30 * luck) * mix(0.38, 1.0, bundle) * smoothstep(-0.12, 0.16, start) * (1.0 - 0.60 * smoothstep(0.40, 0.86, start));
        let off = abs(fract(t) - 0.5 + (luck - 0.5) * 0.35) / rows;
        let wide = max(0.0095 * (1.0 - 0.6 * side / long), min(foot * 0.55, 0.25 / rows) * (1.15 - 0.75 * side / long));
        if side < long && off < wide {
            let bright = 0.62 + 0.55 * side / long + (luck - 0.5) * 0.45;
            if bright > best.x { best = vec2<f32>(bright, luck); }
        }
    }
    return best;
}

// A frond of redwood, flat as a fern: twigs to both sides of a stalk, two rows of needles on each.
// `at` as above; the frond is a third as wide to each side as it is long. blender/trees.py makes the cards.
fn frond(at: vec2<f32>, own: f32, foot: f32) -> vec2<f32> {
    let out = abs(at.x) * 0.33;
    if out < 0.006 + foot * 0.4 && at.y < 0.93 { return vec2<f32>(0.35, -1.0); }
    let hand = select(0.0, 0.5, at.x > 0.0);
    let rows = select(9.0, 6.0, foot > 0.03);
    let t = (at.y - out * (0.80 + out)) * rows + hand;
    let row = floor(t);
    let luck = hash2(vec2<f32>(row + own * 13.0, hand * 6.0 + own));
    let start = (row + 0.5 - hand) / rows;
    if start < 0.03 || start > 1.0 { return vec2<f32>(-1.0, 0.0); }
    let long = 0.31 * (0.72 + 0.28 * luck) * smoothstep(-0.10, 0.26, start) * (1.0 - 0.80 * smoothstep(0.42, 1.0, start));
    let off = (fract(t) - 0.5 + (luck - 0.5) * 0.16) / rows * 0.78;
    let k = out / long;
    if k > 1.0 { return vec2<f32>(-1.0, 0.0); }
    // Needles are longest in the middle of a twig, and lean towards its tip.
    let reach = (0.42 / rows) * (1.0 - 0.75 * k * k) * smoothstep(-0.25, 0.25, k) + foot * 0.25;
    if abs(off) > reach { return vec2<f32>(-1.0, 0.0); }
    let comb = abs(fract((out * 1.28 - abs(off) * 0.55) * 62.0 + luck) - 0.5) * 2.0;
    let gap = mix(0.60, 1.2, smoothstep(0.002, 0.011, foot)); // no single needle is seen from there: the twig closes up
    if comb > gap * (1.15 - 0.45 * abs(off) / reach) && abs(off) > 0.0035 { return vec2<f32>(-1.0, 0.0); }
    let edge = abs(off) / reach;
    return vec2<f32>(0.60 + 0.26 * edge + 0.22 * k + (luck - 0.5) * 0.30, luck);
}

// Leaves to both sides of one stalk and one at the tip, on the same cards. sort 2: a leaf of rowan, its leaflets in
// close pairs, toothed. 3: a twig of oak, lobed leaves. 4: a twig of alder, round ones.
fn leafy(at: vec2<f32>, sort: f32, own: f32, foot: f32) -> vec2<f32> {
    let out = abs(at.x) * 0.33;
    let twig = sort > 2.5;
    if out < select(0.008, 0.005, twig) + foot * 0.3 && at.y < 0.80 { return select(vec2<f32>(0.80, 0.4), vec2<f32>(0.35, -1.0), twig); }
    let hand = select(0.0, 1.0, at.x > 0.0);
    let rows = select(7.5, 3.3, twig);
    let wide = select(0.052, select(0.082, 0.105, sort > 3.5), twig);
    let fine = 1.0 - smoothstep(0.004, 0.014, foot);
    // The last leaf points straight on, and lies over the others.
    for (var side = 0; side < 2; side += 1) {
        // Along a leaf, and across it.
        var k = (at.y - select(0.80, 0.68, twig)) / select(0.26, 0.36, twig);
        var off = out;
        var luck = hash2(vec2<f32>(own, 5.0));
        if side == 1 {
            let t = (at.y - out * select(0.42, 0.62, twig)) * rows + select(0.0, hand * 0.45, twig);
            let row = floor(t);
            if row < select(1.0, 0.0, twig) || row > select(6.0, 2.0, twig) { break; }
            luck = hash2(vec2<f32>(row + own * 11.0, hand + own));
            let bow = row - select(3.0, 1.2, twig);
            k = (out - select(0.0, 0.012, twig)) / (0.31 * (0.82 + 0.18 * luck) * (1.0 - select(0.035, 0.10, twig) * bow * bow));
            off = abs(fract(t) - 0.5 + select(0.0, (luck - 0.5) * 0.2, twig)) / rows * 0.90;
        }
        if k < 0.0 || k > 1.0 { continue; }
        var edge = wide * pow(max(4.0 * k * (1.0 - k), 0.0), 0.55) * (1.12 - 0.30 * k) + (abs(fract(k * 9.0) - 0.5) - 0.25) * 0.010 * fine;
        if twig { // broadest beyond the middle
            edge = wide * pow(max(sin(3.1416 * pow(k, 1.35)), 0.0), 0.62);
            if sort < 3.5 { edge *= 0.86 + 0.24 * sin(k * 22.0 + 0.8); }
        }
        if off > edge + foot * 0.2 { continue; }
        let vein = select(0.0, 1.0 - smoothstep(0.0, 0.16, abs(fract((k - off * 3.0) * 6.0) - 0.5)), twig) * 0.10;
        let rib = (1.0 - smoothstep(0.0, 0.007, off)) * 0.18 + vein;
        return vec2<f32>(0.74 + 0.10 * k + rib * fine + (luck - 0.5) * 0.26, luck * 0.6);
    }
    return vec2<f32>(-1.0, 0.0);
}

fn hash_step(x: f32) -> f32 {
    let i = floor(x);
    let a = fract(sin(i * 12.9898) * 437.585);
    let b = fract(sin((i + 1.0) * 12.9898) * 437.585);
    return mix(a, b, smoothstep(0.82, 1.0, fract(x)));
}

// Frost lies on what looks up at the sky, in grains when seen from close by.
// Sunlit sides lose it first. With the switch `low_frost` it is as in `reference/mine/frosty-yard`: all of it on low
// herbs (`rimed`), white along the rims with green between, and a quarter on the turf and whatever else has some.
fn frosted(c: vec3<f32>, drawn: vec3<f32>, n: vec3<f32>, thick: f32) -> vec3<f32> {
    return rimed(c, drawn, n, thick, select(1.0, 0.25, air.heaven.w > 0.0));
}

fn rimed(c: vec3<f32>, drawn: vec3<f32>, n: vec3<f32>, thick: f32, share: f32) -> vec3<f32> {
    let cold = max(air.moon_color.w, air.heaven.w);
    if cold <= 0.0 || thick <= 0.0 { return c; }
    let p = placed(drawn);
    let near = 1.0 - smoothstep(0.8, 3.5, distance(drawn, view.world_position.xyz));
    let lie = p.xz + p.y * vec2<f32>(0.6, -0.8);
    let grains = 0.35 + 0.65 * smoothstep(-0.10, 0.22, noise2(lie * 620.0) + noise2(lie * 270.0) * 0.6 + noise2(lie * 45.0) * 0.5 + thick * 0.18 - 0.1);
    let sun = smoothstep(0.02, 0.12, air.sun.y) * max(dot(n, air.sun.xyz), 0.0);
    let left = clamp(cold * 1.3 - sun * 0.9 - 0.15, 0.0, 1.0);
    let patches = 0.75 + 0.5 * noise2(p.xz * 1.3);
    return mix(c, vec3<f32>(0.60, 0.68, 0.78), clamp(left * thick * patches * mix(0.62, grains, near), 0.0, 0.85) * share);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Half gone, half come: src/world/soft.rs.
    @if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    // Pine needles: `pine` in blender/lib/scenery.py. First of all, so that what lies
    // between them costs nothing more.
    var needle = vec2<f32>(0.0);
    @if(VERTEX_UVS_A) {
        // Before the question what this is: beside another answer they are not defined.
        let uv_x = dpdx(in.uv);
        let uv_y = dpdy(in.uv);
        if sort() == 2.0 && in.uv.x > 18.0 {
            needle = pine(in.uv, uv_x, uv_y);
            @if(MAY_DISCARD) {
                if needle.x < 0.0 { discard; }
            }
        }
    }
    // Only in a measuring build (src/measure.rs): no paint at all, to see what it costs.
    @if(PLAIN) {
        var plain: FragmentOutput;
        plain.color = vec4<f32>(0.10, 0.13, 0.08, 1.0);
        return plain;
    }
    var pbr = pbr_input_from_standard_material(in, is_front);
    @if(HAIR && VERTEX_UVS_A) { hair_runs = runs(in.world_position.xyz, in.uv, pbr.N); }
    @if(HAIR && VERTEX_TANGENTS) { hair_runs = goes(in.world_tangent.xyz, pbr.N); }
    @if(FRINGE) {
        // Hair, the second time and soft. What is thick lies there already from the first time (`Mask(0.6)` in bones.rs), and of nothing nothing is seen.
        if pbr.material.base_color.a < 0.04 || pbr.material.base_color.a >= 0.6 { discard; }
    }
    @if(SKIN) {
        flesh_shines = pbr.material.metallic;
        pbr.material.metallic = 0.0;
        // Where its picture lets through there is hair over it (`skin` in skin.rs): no sun gets there, or the scalp shines gray between the locks.
        var bare = pbr.material.base_color.a;
        // The fourth number of a face's colours is how much of the sky gets there (src/world/hollows.rs), and is in that product by now.
        @if(VERTEX_COLORS) {
            flesh_sky = clamp(in.color.a, 0.05, 1.0);
            bare /= flesh_sky;
        }
        flesh_bare = clamp(bare, 0.0, 1.0);
        pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * mix(0.55, 1.0, flesh_bare), 1.0);
    }
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let p = in.world_position.xyz;
    let place = placed(p);
    var open = pbr.diffuse_occlusion;
    var wet_shine = 0.0;
    var path_here = 0.0; // trodden ground, where rain stands
    var drinks = 0.0; // sand and turf let it sink in
    var lets_through = 0.0;
    // Mullein has a shader of its own, or every surface would pay for it (`Variant` in painted.rs).
    // What colour it is where the sun does not reach.
    @if(MULLEIN) var shaded = vec3<f32>(0.0);
    var kept = vec3<f32>(0.0);

    @if(VERTEX_COLORS) {
        if has_ground() && (sort() == 1.0 || sort() == 4.0) {
            let facet = facet_of(p, pbr.N);
            let up = select(facet, -facet, dot(facet, pbr.N) < 0.0);
            var amounts = in.color;
            var held = 0.0;
            if sort() == 4.0 {
                // All stone. How well moss holds here, best on level tops; judged by the
                // soft normal, or it would end along the triangles.
                held = 0.80 * smoothstep(0.60, 1.0, mix(up.y, pbr.N.y, 0.9)) * smoothstep(1.2, 2.4, p.y - surface.kind.z) * smoothstep(0.1, 0.5, in.color.r);
                @if(WET) { held = 0.0; }
                amounts = vec4<f32>(0.0, 0.0, 1.0, 1.0);
            }
            // Stones that belong together say so with blue in their corners: one grey, and no blots.
            let one = select(0.0, 1.0, sort() == 4.0 && in.color.b > in.color.r + 0.3);
            var joins = Joins(false, vec4<f32>(held, one, 0.0, 0.0));
            @if(VERTEX_UVS_A && VERTEX_UVS_B)
            if sort() == 1.0 { joins = Joins(true, vec4<f32>(in.uv, in.uv_b)); }
            let g = ground_at(amounts, p, up, mix(up.y, pbr.N.y, 0.8), joins);
            pbr.material.base_color = vec4<f32>(frosted(g.color, p, up, amounts.g * 0.30 * (1.0 - g.wet)), 1.0);
            // Whoever dives in a pond sees its bed as it shows from above, not the bare rock.
            let eye = view.world_position.xyz;
            if sort() == 1.0 && view.mip_bias > 0.0 && eye.y > surface.kind.z + air.sky[0].w + 1.5 && p.y < eye.y + view.mip_bias * 10000.0 {
                let bed = bed_of(p.xz + air.origin.xz, 1.0 - smoothstep(5.0, 24.0, distance(p, eye))) * 1.7;
                pbr.material.base_color = vec4<f32>(mix(pbr.material.base_color.rgb, bed, smoothstep(0.0, 0.10, eye.y + view.mip_bias * 10000.0 - p.y)), 1.0);
            }
            pbr.material.perceptual_roughness = g.rough;
            pbr.material.reflectance = vec3<f32>(0.15);
            wet_shine = g.wet * 0.75;
            if sort() == 1.0 { path_here = clamp(1.0 - amounts.r - amounts.g - amounts.b, 0.0, 1.0); drinks = 1.0 - g.rocky; }
            var relief = g.relief;
            @if(WET) {
                // Stones in fresh water (src/world/banks.rs): red how wet, green how much moss, blue light and dark.
                let near = 1.0 - smoothstep(4.0, 14.0, distance(p, view.world_position.xyz));
                let tufts = noise2(p.xz * 58.0 + p.y * 41.0) * 0.6 + noise2(p.zx * 131.0 - p.y * 97.0) * 0.4;
                let hue = 0.5 + 0.5 * noise2(p.xz * 3.1 + p.y * 2.3);
                // Moss ends in tufts, not along a line, and drinks what runs over it.
                let moss = smoothstep(0.35, 0.62, in.color.g + tufts * 0.16 * near);
                // The dark band stands a hand above the water, its edge as ragged as the splashes that make it.
                let damp = smoothstep(0.02, 0.50, in.color.r + 0.10 * noise2(p.xz * 9.0 + p.y * 7.0) * step(0.01, in.color.r)) * (1.0 - moss);
                let stone = pbr.material.base_color.rgb * mix(0.62, 0.98, in.color.b) * mix(1.0, 0.36, damp);
                let green = mix(vec3<f32>(0.026, 0.037, 0.011), vec3<f32>(0.076, 0.086, 0.026), hue) * (1.0 + 0.6 * tufts * near) * mix(1.0, 0.62, in.color.r);
                pbr.material.base_color = vec4<f32>(mix(stone, green, moss), 1.0);
                pbr.material.perceptual_roughness = mix(mix(g.rough, 0.42, damp), 0.95, moss);
                // Under the water it has no edge for light to run along.
                wet_shine = damp * 0.6 * (1.0 - smoothstep(0.90, 0.99, in.color.r));
                relief = mix(relief, tufts * 0.0035 * near, moss);
            }
            // Stone keeps its cut faces; everything else is soft.
            pbr.N = bumped(normalize(mix(pbr.N, up, g.rocky * 0.22) + g.lean), p, relief);
            open = vec3<f32>(in.color.a);
        } else if sort() == 2.0 {
            // Leaves carry their shading in the colour, and alpha is for the wind.
            pbr.material.base_color.a = 1.0;
            @if(VERTEX_UVS_A) {
                if in.uv.x > 18.0 {
                    let n = needle;
                    var c = pbr.material.base_color.rgb * max(n.x, 0.3) * 1.35;
                    c *= mix(vec3<f32>(0.90, 1.0, 1.12), vec3<f32>(1.16, 1.02, 0.80), max(n.y, 0.0));
                    c *= vec3<f32>(1.05, 1.02, 0.74);
                    if n.y < 0.0 { c = vec3<f32>(0.075, 0.048, 0.030); }
                    pbr.material.base_color = vec4<f32>(frosted(c, p, in.world_normal, select(0.5, 0.0, air.heaven.w > 0.0)), 1.0); // no crown of a tree: it freezes at the ground
                    pbr.material.perceptual_roughness = 0.75;
                    pbr.material.reflectance = vec3<f32>(0.2);
                    // Lit as part of its cloud, whichever side of the leaf this is.
                    pbr.N = normalize(in.world_normal + vec3<f32>(0.0, 0.0001, 0.0));
                }
            }
            @if(MULLEIN && VERTEX_UVS_A) {
                // Mullein (src/world/mullein.rs). Uv: out from the rib, along the leaf; stem and buds have 2 more.
                pbr.material.reflectance = vec3<f32>(0.02);
                pbr.material.diffuse_transmission = 0.0;
                var c = pbr.material.base_color.rgb;
                let sunny = dot(pbr.N * sign(dot(pbr.N, pbr.V) + 0.0001), air.moon.xyz);
                if in.uv.y < 1.5 {
                    // The side you see is the side that is lit, or not.
                    pbr.N *= sign(dot(pbr.N, pbr.V) + 0.0001);
                    pbr.world_normal = pbr.N;
                    let across = in.uv.x;
                    let rib = 1.0 - smoothstep(0.03, 0.10 + fwidth(across), across);
                    let steps = (in.uv.y - across * 0.30) * 7.0;
                    let fine = 1.0 - smoothstep(0.25, 0.7, fwidth(steps));
                    let vein = smoothstep(0.78, 0.96, abs(fract(steps) - 0.5) * 2.0) * fine * (1.0 - across * 0.5);
                    let near = 1.0 - smoothstep(1.5, 6.0, distance(p, view.world_position.xyz));
                    let wool = noise2(place.xz * 210.0 + p.yy * 170.0) * near;
                    c *= 1.0 + 0.16 * noise2(place.xz * 23.0 + p.yy * 19.0) + 0.14 * wool;
                    c = mix(c, c * 1.8 + vec3<f32>(0.018, 0.018, 0.008), max(rib * 0.9, vein * 0.35));
                    shaded = c;
                    if sunny > 0.0 {
                        // Its felt lies white in the sun.
                        c = mix(c * 1.5, vec3<f32>(0.34, 0.37, 0.22) * (1.0 + 0.2 * wool), 0.62 * smoothstep(0.15, 0.85, sunny));
                    } else {
                        // Thick wool: little of the sun comes through, and the veins are dark in it.
                        c = vec3<f32>(0.080, 0.108, 0.026) * (1.0 - 0.40 * max(rib, vein * 0.6));
                        pbr.material.diffuse_transmission = 1.0;
                    }
                } else {
                    shaded = c * 1.15;
                    c *= 1.25;
                }
                pbr.material.base_color = vec4<f32>(c, 1.0);
            }
            @if(!MULLEIN && VERTEX_UVS_A) {
                // Lantana: `bush` in blender/lib/scenery.py says where on it this is.
                if in.uv.x < 18.0 && in.uv.y > 3.5 {
                    // One small flower: four or five round petals about a gold eye.
                    let q = vec2<f32>(in.uv.x, in.uv.y - 5.0);
                    let out_from = length(q);
                    let petals = abs(sin(atan2(q.y, q.x) * 2.5));
                    var c = pbr.material.base_color.rgb * (0.78 + 0.30 * smoothstep(0.1, 0.7, out_from));
                    c = mix(c, vec3<f32>(0.80, 0.34, 0.03), 1.0 - smoothstep(0.20, 0.36, out_from));
                    c *= mix(1.0, 0.45, smoothstep(0.80, 1.0, out_from + (1.0 - petals) * 0.34));
                    pbr.material.base_color = vec4<f32>(c, 1.0);
                } else if in.uv.x < 18.0 && in.uv.y > 1.9 {
                    let along = in.uv.y - 2.0;
                    let across = abs(in.uv.x);
                    // Veins run forward from the rib to the teeth. Too fine to
                    // see, they must go, or they crawl.
                    let steps = (along - across * 0.24) * 8.5;
                    let fine = 1.0 - smoothstep(0.25, 0.7, fwidth(steps));
                    let from_vein = abs(fract(steps) - 0.5) * 2.0;
                    let vein = smoothstep(0.80, 0.97, from_vein) * fine * (1.0 - across * 0.4);
                    let rib = 1.0 - smoothstep(0.025, 0.075 + fwidth(in.uv.x), across);
                    // Between two veins the leaf swells up like a quilt.
                    let quilt = (1.0 - from_vein * from_vein) * smoothstep(0.0, 0.2, across) * fine;
                    var c = pbr.material.base_color.rgb * (1.04 + 0.32 * quilt);
                    c = mix(c, c * vec3<f32>(1.9, 1.55, 1.5), max(rib * 0.85, vein * 0.45));
                    // Notches between the teeth, as dark as what lies behind.
                    let tooth = fract(steps * 2.0 + 0.25);
                    let notch = smoothstep(0.86, 0.90, across + (1.0 - tooth) * 0.15) * fine * smoothstep(0.03, 0.12, along);
                    c *= 1.0 - 0.75 * notch;
                    pbr.material.base_color = vec4<f32>(frosted(c, p, pbr.N, 0.3 + 0.5 * smoothstep(0.7, 1.0, across)), 1.0);
                    pbr.material.perceptual_roughness = 0.62;
                    pbr.N = bumped(pbr.N, p, quilt * 0.0016);
                }
            }
            @if(!VERTEX_UVS_A && VERTEX_COLORS) {
                // The far woods are one mesh, needles and trunks, and only wood is red
                // (`woods_mesh` in blender/make_land.py). Plates of bark, and the crown's dapples.
                if in.color.r > in.color.g * 2.07 && in.color.r < in.color.g * 3.0 {
                    // Redwoods, the only wood so red (`far_bark` in blender/tree_kinds/redwood.json): strands that run up the
                    // trunk, and as red as `redwood` is on the whole.
                    let strand = noise2(vec2<f32>((p.x + p.z) * 2.2, p.y * 0.22));
                    pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * FAR_REDWOOD * (1.0 + strand * 0.38), 1.0);
                } else if in.color.r > in.color.g * 1.25 {
                    let q = vec2<f32>((p.x + p.z) * 7.0, p.y * 2.6);
                    let plate = noise2(q + noise2(q * 0.6) * 0.8);
                    let dapple = smoothstep(-0.25, 0.35, noise2(vec2<f32>(p.x - p.z, p.y * 0.8) * 0.9 + 4.0));
                    let mossy = mix(vec3<f32>(1.0), FAR_BARK_GREY, smoothstep(0.0, 0.4, noise2(q * 0.23 + 9.0)));
                    let c = pbr.material.base_color.rgb * mossy * (1.0 + plate * FAR_BARK_PLATES) * mix(FAR_BARK_SHADE, 1.08, dapple);
                    pbr.material.base_color = vec4<f32>(c, 1.0);
                } else if in.color.a < 0.002 {
                    // Their needles, which no wind moves: tufts and gaps, finer ones only while they can be seen.
                    let away = distance(p, view.world_position.xyz);
                    let q = vec2<f32>(p.x * 1.9 + p.y * 1.1, p.z * 1.9 - p.y * 1.3);
                    var tuft = noise2(q);
                    if away < 110.0 { tuft += noise2(q * 3.3 + 5.0) * 0.8 * (1.0 - smoothstep(60.0, 110.0, away)); }
                    if away < 45.0 { tuft += noise2(vec2<f32>(q.x * 13.0 + q.y * 4.0, q.y * 5.0)) * 0.9 * (1.0 - smoothstep(20.0, 45.0, away)); }
                    pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * clamp(1.0 + tuft * FAR_NEEDLES, 0.35, 1.6), 1.0);
                }
            }
        } else if sort() == 3.0 {
            // Red: height up the blade. Green: this blade's own shade. Colours from its recipe, `tinted` in painted.rs.
            let tone = turf(fbm2(place.xz * 0.11), fbm2(place.xz * 0.55 + 31.0));
            let own = in.color.g;
            let hue = fract(own * 7.3);
            let lengthy = smoothstep(0.26, 0.55, in.color.b);
            // From blue-green to yellow-green, blade by blade; marram is greyer.
            var live = mix(tone, surface.sand.rgb, lengthy * 0.75) * mix(vec3<f32>(0.70, 0.95, 1.05), vec3<f32>(1.34, 1.10, 0.70), hue);
            // Tips dry out first.
            let dry = surface.wet.rgb;
            live = mix(live, dry, smoothstep(0.35, 1.0, in.color.r) * smoothstep(0.15, 0.85, fract(own * 13.7)) * 0.85);
            let straw = mix(dry * (0.85 + 2.2 * own), live, smoothstep(0.19, 0.21, own));
            let c = straw * mix(0.80, 1.45, in.color.r * in.color.r) * (0.78 + fract(own * 3.1) * 0.44)
                // Sheathed and shaded where it leaves the ground.
                * mix(0.38, 1.0, smoothstep(0.02, 0.24, in.color.r));
            pbr.material.base_color = vec4<f32>(frosted(c * surface.rock.rgb, p, pbr.N, 0.25 + 0.6 * in.color.r), 1.0);
            pbr.material.perceptual_roughness = 0.95;
            pbr.material.reflectance = vec3<f32>(0.1);
            open = vec3<f32>(0.55 + 0.45 * in.color.r);
        } else if sort() == 13.0 {
            var c = vec3<f32>(0.0);
            var rime = 0.5;
            var tint = surface.sand.rgb;
            let own = in.color.g;
            @if(VERTEX_UVS_A) {
                let vein = 1.0 - smoothstep(0.03, 0.11, in.uv.x);
                if in.color.b < 0.12 {
                    // Mallow: blue-green, yellower where it is young, veins pale.
                    c = mix(vec3<f32>(0.026, 0.066, 0.036), vec3<f32>(0.085, 0.135, 0.030), smoothstep(0.62, 1.0, own));
                    c *= 0.80 + 0.35 * smoothstep(0.0, 0.7, in.uv.x) + 0.3 * noise2(place.xz * 60.0);
                    c = mix(c, vec3<f32>(0.090, 0.125, 0.055), vein * 0.5);
                    // The stalk's purple bleeds a little way into the leaf.
                    c = mix(c, vec3<f32>(0.085, 0.040, 0.050), 1.0 - smoothstep(0.02, 0.12, in.uv.y));
                    rime = 0.35 + 0.75 * smoothstep(0.74, 0.98, in.uv.y) + 0.35 * smoothstep(0.35, 0.8, in.uv.x) - vein * 0.4;
                    if in.color.b > 0.04 {
                        // An old leaf: yellow from the rim inward, green longest
                        // along the veins, and brown where it has died.
                        let turned = clamp(own * 0.9 - 0.25 + in.uv.y * 0.65 + noise2(place.xz * 38.0) * 0.5 - vein * 0.35, 0.0, 1.0);
                        c = mix(c * 1.3, vec3<f32>(0.215, 0.165, 0.038), turned);
                        c = mix(c, vec3<f32>(0.130, 0.070, 0.028), smoothstep(0.86, 1.0, in.uv.y + noise2(place.xz * 75.0) * 0.16));
                        rime *= 0.7;
                    }
                } else if in.color.b < 0.4 {
                    c = mix(vec3<f32>(0.095, 0.045, 0.055), vec3<f32>(0.085, 0.095, 0.045), 0.25 + in.uv.y * 0.6);
                } else if in.color.b > 0.6 && in.color.b < 0.8 {
                    // Long toothed leaves: dull grey-green, on a pale purple rib.
                    tint = surface.rock.rgb;
                    let rib = 1.0 - smoothstep(0.035, 0.085, in.uv.x);
                    c = mix(vec3<f32>(0.050, 0.082, 0.046), vec3<f32>(0.086, 0.118, 0.052), own);
                    c *= 0.86 + 0.10 * noise2(place.xz * 85.0) + 0.16 * noise2(place.xz * 260.0) + 0.16 * in.uv.x;
                    c = mix(c, mix(vec3<f32>(0.125, 0.072, 0.092), vec3<f32>(0.105, 0.125, 0.075), smoothstep(0.2, 0.9, in.uv.y)), rib);
                    rime = 0.45 + 0.75 * smoothstep(0.35, 0.80, in.uv.x) - rib * 0.3;
                } else if in.color.b < 0.8 {
                    // Young tops are yellow-green; what they cover is dark.
                    tint = surface.wet.rgb;
                    c = mix(vec3<f32>(0.036, 0.084, 0.040), vec3<f32>(0.092, 0.146, 0.056), own * 0.6 + in.color.r * 0.4);
                    c *= (0.42 + 0.68 * in.color.r) * (1.0 - 0.20 * vein) * (0.92 + 0.3 * noise2(place.xz * 130.0));
                    let rim = max(smoothstep(0.72, 1.0, in.uv.x), smoothstep(0.86, 1.0, in.uv.y));
                    rime = (0.62 + 0.85 * rim) * (0.40 + 0.60 * in.color.r);
                } else {
                    c = mix(vec3<f32>(0.20, 0.160, 0.085), vec3<f32>(0.50, 0.43, 0.275), own) * (0.45 + 0.55 * in.color.r);
                    rime = 0.45;
                    tint = surface.path.rgb;
                }
            }
            pbr.material.base_color = vec4<f32>(rimed(c * tint, p, pbr.N, rime, 1.0), 1.0);
            pbr.material.perceptual_roughness = 0.6;
            pbr.material.reflectance = vec3<f32>(0.3);
            open = vec3<f32>(0.35 + 0.65 * in.color.r);
        } else if sort() >= 16.0 {
            @if(VERTEX_UVS_A) {
                let plant = sort() == 16.0;
                let it = thing(p, in.color, in.uv, surface.kind.z + air.sky[1].w + 0.12, view.world_position.xyz, plant);
                pbr.material.base_color = vec4<f32>(it.color, it.alpha);
                // Nothing glints under water: what is wet all round has no edge for light to
                // spring back from. Left to shine, the fronds were hung with small cyan lamps.
                let dry = 1.0 - smoothstep(-0.01, 0.03, surface.kind.z + air.sky[0].w - p.y);
                pbr.material.reflectance = vec3<f32>(0.4 * dry);
                pbr.material.perceptual_roughness = mix(0.95, it.rough, dry);
                wet_shine = it.shine * dry;
                lets_through = it.through;
                // Straps turn as they sway: they face the way they do now.
                let facet = facet_of(p, pbr.N);
                let ours = select(-facet, facet, dot(facet, pbr.V) > 0.0);
                let ribbon = in.color.b < 12.0;
                pbr.N = select(pbr.N, normalize(ours + pbr.N * select(0.4, 1.4, p.y > in.uv.x) + vec3<f32>(0.0, 0.01, 0.0)), ribbon);
                if it.relief != 0.0 { pbr.N = bumped(pbr.N, p, it.relief); }
                open = vec3<f32>(select(0.9, 0.45 + 0.55 * in.color.r, ribbon));
            }
        } else if sort() != 9.0 {
            // Baked by blender/lib/shade.py: how much sky a built thing sees here. Of a lash it says how much of the dot it covers.
            if special() != 17.0 { open = open * in.color.a; }
        }
        if special() == 12.0 { // 10 and 11 are what bends its spine
            // The laboratory: the light its own glowing surfaces throw here, worked out by rays in blender/lab.py and kept
            // as a root, a quarter of it. The paint came multiplied with that.
            let root = max(in.color.rgb, vec3<f32>(0.02));
            pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb / root, 1.0);
            kept = pbr.material.base_color.rgb * (root * root * 4.0 * LAB_LIGHT + gem_light(in.world_position.xyz, pbr.N));
        }
    }

    // What only the lighthouse has is compiled only for it: `Variant` in painted.rs.
    @if(TOWER) var glassy = vec4<f32>(0.0);
    var limed = false;
    // The glass of lamps that are out by day.
    // The great light, which somebody may have put out.
    let great = air.lamp_lit[0][0];
    if special() == 1.0 || special() == 2.0 {
        var lit = great;
        // The glass of a lamp goes by the flame in it, which somebody may have put out.
        if special() == 1.0 {
            var nearest = 0.36;
            for (var i = 0; i < 24; i++) {
                let off = air.lamps[i].xyz - p;
                let far = dot(off, off);
                if air.lamp_colors[i].w > 0.0 && far < nearest {
                    nearest = far;
                    lit = air.lamp_lit[i / 4][i % 4];
                }
            }
        }
        pbr.material.emissive = vec4<f32>(pbr.material.emissive.rgb * lit, pbr.material.emissive.a);
    }
    @if(TOWER)
    if special() == 2.0 {
        // The great lens. From afar one light; to somebody beside it, whose eyes
        // have got used to it, rings of glass that each bend the lamp their own way.
        let near = 1.0 - smoothstep(3.0, 30.0, distance(p, view.world_position.xyz));
        pbr.material.emissive = vec4<f32>(pbr.material.emissive.rgb * (1.0 - near), pbr.material.emissive.a);
        if near > 0.0 {
            // In through the prism, out at its flat back, across the hollow middle past
            // the flame to the glass on the far side, and out through that.
            let n = normalize(pbr.N * sign(dot(pbr.N, pbr.V) + 0.0001) + vec3<f32>(0.0, 0.00001, 0.0));
            let off = p - air.lamps[0].xyz;
            let out_from = normalize(vec3<f32>(off.x, 0.0, off.z + 0.0001));
            var ray = refract(-pbr.V, n, 0.66);
            let back = out_from * -sign(dot(ray, out_from) + 0.0001);
            let leaves = refract(ray, back, 1.52);
            ray = select(leaves, reflect(ray, back), dot(leaves, leaves) < 0.5);
            let past = dot(cross(off, ray), cross(off, ray));
            let flame = (exp(-past * 260.0) * 6.0 + exp(-past * 34.0) * 0.30) * smoothstep(0.0, 0.3, -dot(off, ray));
            let q = off + ray * max(-2.0 * dot(off.xz, ray.xz) / max(dot(ray.xz, ray.xz), 0.02), 0.0);
            // Over there: ring on ring with dark joints, the uprights of the frame, foot and crown.
            let ring = fract((q.y + 1.2) / 0.157);
            let joint = 1.0 - smoothstep(0.0, 0.16, ring) * (1.0 - smoothstep(0.86, 1.0, ring));
            let bar = 1.0 - smoothstep(0.018, 0.034, abs(fract(atan2(q.z, q.x) * 1.27324 + 0.5) - 0.5));
            let clear = (1.0 - 0.80 * joint) * (1.0 - bar) * smoothstep(-1.24, -1.16, q.y) * (1.0 - smoothstep(1.02, 1.12, q.y));
            let on = normalize(vec3<f32>(ray.x, ray.y + (ring - 0.36) * 0.9, ray.z));
            let low = sky_at(normalize(vec3<f32>(on.x, 0.02, on.z + 0.0001)));
            let there = mix(low * vec3<f32>(0.30, 0.40, 0.46), sky_at(on), smoothstep(-0.03, 0.02, on.y));
            let facing = clamp(dot(n, pbr.V), 0.0, 1.0);
            // Old glass is green, more so where you look along it.
            let green = mix(vec3<f32>(0.66, 0.84, 0.74), vec3<f32>(0.12, 0.30, 0.22), smoothstep(0.35, 0.95, 1.0 - facing));
            let glint = exp(-(ring - 0.5) * (ring - 0.5) * 40.0) * exp(-abs(q.y) * 1.8) * 0.05;
            var through = (there * 0.75 + vec3<f32>(1.0, 0.72, 0.38) * glint * great) * green * clear;
            // Past the rings are the foot and the crown, in brass, lit by the flame between
            // them; and at night each ring over there catches a little of it.
            let brass = 1.0 - smoothstep(-1.24, -1.16, q.y) * (1.0 - smoothstep(1.02, 1.12, q.y));
            let metal_far = vec3<f32>(0.42, 0.29, 0.13) * (exp(-abs(dot(q.xz, q.xz) - 0.25) * 2.0) * 0.16 * great + dot(low, vec3<f32>(0.21, 0.72, 0.07)) * 0.45);
            let ringed = vec3<f32>(1.0, 0.72, 0.38) * (0.012 + 0.030 * ring * ring) * (1.0 - bar) * great;
            through += mix(ringed * green, metal_far, brass);
            let mirrored = sky_at(reflect(-pbr.V, n));
            let seen = mix(through, mirrored, 0.04 + 0.90 * pow(1.0 - facing, 5.0));
            glassy = vec4<f32>(seen + vec3<f32>(1.0, 0.72, 0.38) * flame * great, near);
        }
    }

    @if(TOWER)
    if (special() == 4.0 || sort() == 5.0) && in_tower(p) {
        limed = true;
        if sort() == 5.0 {
            // The tower's own outside, where the oil room was built against it.
            pbr.material.base_color = vec4<f32>(0.70, 0.65, 0.54, 1.0);
            open = max(open, vec3<f32>(0.22));
        }
        let wash = tower_wash(place, pbr.N, distance(p, view.world_position.xyz));
        pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * wash.rgb, 1.0);
        pbr.material.perceptual_roughness = 0.92;
        pbr.material.reflectance = vec3<f32>(0.25);
        // Little light in here comes from one side, so slopes are shaded as if
        // it all fell from a window up and to the left.
        let was = pbr.N;
        pbr.N = plastered(was, p, wash.a);
        let aside = normalize(vec3<f32>(-was.z, 0.0, was.x) + vec3<f32>(0.00001, 0.0, 0.0));
        let slope = dot(pbr.N - was, aside * 0.7 + vec3<f32>(0.0, 0.7, 0.0));
        pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * clamp(1.0 + 0.8 * slope, 0.62, 1.22), 1.0);
    }
    if sort() == 5.0 && !limed {
        // Lime wash, coat on coat, over courses of stone; rain draws stains down it.
        let dist = distance(p, view.world_position.xyz);
        // Round the tower by angle, along flat walls by distance. The great
        // lamp is always first in the list and stands on the tower's axis.
        let facing = normalize(pbr.N.xz + vec2<f32>(0.0001, 0.0));
        let turn = atan2(facing.x, facing.y) * 3.1 + dot(p.xz - air.lamps[0].xz, vec2<f32>(facing.y, -facing.x));
        let wall = vec3<f32>(turn * 0.8, p.y * 1.05, turn * 0.6);
        let b = blocks(vec3<f32>(wall.x, wall.y - wall.x * 0.07 + wall.z * 0.05, wall.z), vec3<f32>(0.6, 0.0, -0.8), 0.0);
        let q = vec2<f32>(turn, p.y);
        let coat = fbm2(q * 1.3);
        // Somebody lives in the house and paints it; the tower has the weather.
        let tended = smoothstep(7.0, 9.0, distance(p.xz, air.lamps[0].xz)) * 0.75;
        let streak = smoothstep(0.05, 0.6, noise2(vec2<f32>(turn * 3.5, p.y * 0.35))) ;
        let seen = 1.0 - smoothstep(20.0, 60.0, dist);
        var c = vec3<f32>(0.62, 0.575, 0.52) * (1.0 + coat * 0.13 + (b.y - 0.5) * 0.03);
        c = mix(c, vec3<f32>(0.36, 0.30, 0.25), streak * 0.30 * (1.0 - tended));
        c *= 1.0 - b.x * 0.22 * seen;
        // Paint lost here and there, down to the stone.
        // It flakes from the joints outward, in ragged scales.
        var peel = -1.0;
        if seen > 0.0 { peel = noise2(q * 1.3 + 11.0) * 0.55 + noise2(q * 5.3) * 0.30 + noise2(q * 14.0) * 0.26 + noise2(q * 37.0) * 0.12 + b.x * 0.18; }
        let few = tended * 0.22;
        let worn = smoothstep(0.50, 0.53, peel - few) * seen;
        let curl = smoothstep(0.42, 0.50, peel - few) * (1.0 - worn) * seen;
        c = mix(c, vec3<f32>(0.30, 0.265, 0.235) * (0.8 + b.y * 0.4 + noise2(q * 26.0) * 0.18), worn * 0.72);
        c *= 1.0 + curl * 0.06;
        // Grime: fine runs from every ledge, and a hazy skin all over.
        if seen > 0.0 {
            let runs = smoothstep(0.1, 0.7, noise2(vec2<f32>(turn * 13.0, p.y * 0.7)) + noise2(vec2<f32>(turn * 31.0, p.y * 1.6)) * 0.5);
            c *= 1.0 - runs * 0.13 * seen * (1.0 - tended * 0.6) + noise2(q * 19.0) * 0.035 * seen;
        }
        pbr.material.base_color = vec4<f32>(c, 1.0);
        pbr.material.perceptual_roughness = 0.9;
        pbr.material.reflectance = vec3<f32>(0.25);
        let near = 1.0 - smoothstep(8.0, 30.0, dist);
        pbr.N = bumped(pbr.N, p, near * (-b.x * 0.012 - worn * 0.004 + noise2(q * 9.0) * 0.0022));
    } else if sort() == 6.0 {
        let dist = distance(p, view.world_position.xyz);
        let near = 1.0 - smoothstep(6.0, 24.0, dist);
        let facet = facet_of(p, pbr.N);
        // Lie the courses down on flat tops.
        let up = abs(facet.y) > 0.8;
        let s = 2.3;
        let at = select(place, vec3<f32>(place.x, place.z * 0.7, place.x * 0.2), up) * s;
        let b = blocks(at, select(facet, vec3<f32>(0.6, 0.0, -0.8), up), noise2(select(at.xz * 3.0 + at.y * 2.0, place.xz * 6.0, up)) * 0.03);
        let grit = noise2(select(vec2<f32>(place.x + place.z * 0.7, p.y + place.z * 0.4), place.xz, up) * 38.0);
        var c = mix(surface.rock_dark.rgb * 1.5, surface.rock.rgb * 1.25, clamp(b.y * 0.9 + 0.1, 0.0, 1.0));
        c = mix(c, vec3<f32>(0.25, 0.185, 0.135), smoothstep(0.55, 0.9, b.z) * 0.6);
        c *= (1.0 + grit * 0.12 * near) * (1.0 - b.x * 0.62);
        pbr.material.base_color = vec4<f32>(c, 1.0);
        pbr.material.perceptual_roughness = 0.88;
        pbr.material.reflectance = vec3<f32>(0.25);
        pbr.N = bumped(pbr.N, p, near * (b.z * 0.012 - b.x * 0.020 + grit * 0.0012));
    } else if sort() == 7.0 {
        @if(VERTEX_UVS_A) {
            // UVs are metres along and across the sawn board: blender/lib/grain.py.
            let dist = distance(p, view.world_position.xyz);
            let own = floor(in.uv.y / 8.0 + 0.5);
            let luck = hash2(vec2<f32>(own * 1.7 + 3.0, 5.3));
            let luck2 = hash2(vec2<f32>(own * 2.9 + 1.0, 9.1));
            let at_end = in.uv.x > 400.0;
            // The exporter turns v into 1 - v.
            let v = 1.0 - (in.uv.y - own * 8.0);
            var c = pbr.material.base_color.rgb * (0.74 + 0.52 * luck);
            var h = 0.0;
            // How much of the fine detail this pixel can hold.
            let foot = max(length(dpdx(in.uv)), length(dpdy(in.uv)));
            let fine = 1.0 - smoothstep(0.0012, 0.005, foot);
            let mid = 1.0 - smoothstep(0.006, 0.03, foot);
            @if(SCANNED) let scan_x = dpdx(in.uv).yx * vec2<f32>(-1.0, 1.0) / surface.prints[4].w;
            @if(SCANNED) let scan_y = dpdy(in.uv).yx * vec2<f32>(-1.0, 1.0) / surface.prints[4].w;
            if at_end {
                // Sawn ends show the rings of the tree.
                let q = vec2<f32>(in.uv.x - 500.0, v) + vec2<f32>(luck - 0.5, luck2 + 0.05) * 0.16;
                let ring = sin(length(q) * 620.0 + noise2(q * 30.0) * 2.0);
                let out = length(q);
                // Good years and bad, a darker heart, and splits from drying.
                let years = noise2(vec2<f32>(out * 90.0 + noise2(q * 14.0) * 0.5, own));
                let ray = atan2(q.y, q.x) * 2.2 + luck * 6.0;
                let split = (1.0 - smoothstep(0.02, 0.10, abs(fract(ray) - 0.5) * (0.3 + out * 9.0))) * step(0.45, hash2(vec2<f32>(floor(ray), own))) * smoothstep(0.0, 0.03, out);
                // Cut wood is paler than the weathered side, whatever board it is.
                c *= (1.18 - 0.30 * luck) * (1.0 + 0.13 * ring * fine) * (1.0 + years * 0.30 * mid) * (1.0 - 0.30 * exp(-out * 28.0) - split * 0.6 * mid);
                h = ring * 0.0004 * fine;
            } else {
                let u = in.uv.x + luck * 40.0;
                var done = false;
                @if(SCANNED) {
                    // A scan of one old beam, 80 cm wide here. Each board has a part of it to itself, and along it two parts take turns, so that nothing comes again.
                    let q = vec2<f32>(v, u) / surface.prints[4].w + vec2<f32>(luck2, luck) * 7.0;
                    let a = scanned(pbr.N, p, q, scan_x, scan_y, 1.0);
                    let other = vec2<f32>(-0.87, 0.87);
                    let b = scanned(pbr.N, p, q * other + vec2<f32>(0.37, 0.61), scan_x * other, scan_y * other, 1.0);
                    let turns = smoothstep(-0.18, 0.18, noise2(vec2<f32>(u * 1.9, own + v * 2.0)) + (a.times - b.times) * 0.25);
                    pbr.N = normalize(mix(b.n, a.n, turns) + vec3<f32>(0.0, 0.00001, 0.0));
                    c *= mix(b.times, a.times, turns);
                    pbr.material.perceptual_roughness = mix(b.rough, a.rough, turns);
                    done = true;
                }
                if !done && surface.prints[4].x == 7.0 {
                    let made = board(u, v, own, luck, luck2, c, foot, 1.0);
                    c = made.color;
                    h = made.high;
                    pbr.material.perceptual_roughness = made.rough;
                } else if !done {
                    // Rings cut lengthwise make long tongues; knots push them aside.
                    let cell = floor(u / 0.9);
                    let knot_at = vec2<f32>((cell + 0.2 + 0.6 * hash2(vec2<f32>(cell, own + 2.0))) * 0.9, (hash2(vec2<f32>(cell + 7.0, own)) - 0.5) * 0.16);
                    let to_knot = (vec2<f32>(u, v) - knot_at) * vec2<f32>(0.45, 1.0);
                    let has = step(0.55, hash2(vec2<f32>(cell * 3.0, own * 1.3)));
                    let near_knot = has * exp(-dot(to_knot, to_knot) * 1400.0);
                    let sway = noise2(vec2<f32>(u * 0.9, v * 3.0 + own)) * 0.030 + noise2(vec2<f32>(u * 3.0, v * 9.0)) * 0.006;
                    // Wet years and dry years: no two rings are as wide.
                    let years = (v + sway + near_knot * 0.030 * sign(to_knot.y)) * (55.0 + 75.0 * luck2);
                    let rings = noise2(vec2<f32>(years, own * 3.7 + u * 0.12)) * 1.1 + noise2(vec2<f32>(years * 2.7, own + u * 0.2)) * 0.7;
                    let fibre = noise2(vec2<f32>(u * 5.0, v * 230.0 + own)) + noise2(vec2<f32>(u * 9.0, v * 510.0)) * 0.6;
                    c *= 1.0 + rings * 0.24 * mid + fibre * 0.16 * fine;
                    c = mix(c, c * vec3<f32>(0.42, 0.34, 0.30), smoothstep(0.35, 0.85, near_knot));
                    // Weather opens long cracks along the grain.
                    let line = noise2(vec2<f32>(u * 0.8 + 9.0, v * 34.0 + own * 3.0));
                    // Thinner than a pixel it broke up into dashes, like stitching: there it is drawn wider, and fainter.
                    let wider = foot * 40.0;
                    let crack = (1.0 - smoothstep(0.0, 0.055 + wider, abs(line - 0.05))) * 0.055 / (0.055 + wider * 0.7) * smoothstep(0.05, 0.40, noise2(vec2<f32>(u * 1.1, v * 6.0 + own)));
                    c *= 1.0 - crack * 0.62 * mid;
                    h = rings * 0.0005 * (1.0 - smoothstep(0.0010, 0.0032, foot)) + fibre * 0.0004 * (1.0 - smoothstep(0.0004, 0.0016, foot)) - crack * 0.003 * (1.0 - smoothstep(0.0005, 0.0018, foot));
                }
            }
            // Sun and salt turn boards silver, most where they face the sky.
            let grey = dot(c, vec3<f32>(0.35, 0.45, 0.20));
            let aged = clamp(0.30 + pbr.N.y * 0.35 + (luck2 - 0.5) * 0.5, 0.0, 0.9);
            c = mix(c, vec3<f32>(1.05, 1.0, 0.95) * (grey * 1.15 + 0.010), aged);
            // Whatever stands in the sea is dark and green below the tide mark.
            let tide = select(1.0 - smoothstep(0.38, 0.72, p.y - surface.kind.z + noise2(place.xz * 5.0) * 0.08), 0.0, surface.kind.y < 0.0); // a boat rises with it
            c = mix(c, vec3<f32>(0.030, 0.038, 0.024) * (0.7 + luck * 0.6), tide * 0.8);
            wet_shine = tide * 0.4;
            pbr.material.base_color = vec4<f32>(c, 1.0);
            pbr.N = bumped(pbr.N, p, h * (1.0 - smoothstep(4.0, 16.0, dist)));
        }
    }

    if sort() == 14.0 {
        let facet = facet_of(p, pbr.N);
        let up = select(facet, -facet, dot(facet, pbr.N) < 0.0);
        let dist = distance(p, view.world_position.xyz);
        let near = 1.0 - smoothstep(9.0, 30.0, dist);
        // Down the slope, and along the eaves.
        let fall = steady_way(pbr.N, 64.0);
        let steep = min(round(length(pbr.N.xz) * 32.0) / 32.0, 1.0);
        let v = dot(place.xz, fall) * sqrt(1.0 - steep * steep) - p.y * steep;
        let u = dot(place.xz, vec2<f32>(-fall.y, fall.x));
        var laid = vec2<f32>(-1.0);
        @if(VERTEX_UVS_A) {
            if in.uv.x > 29.0 { laid = vec2<f32>(in.uv.x - 30.0, in.uv.y); }
        }
        if laid.x >= 0.0 {
            // Real slates: `lay_slates` in blender/station.py.
            let own = laid.x;
            let rim = step(0.7, laid.y);
            let split = noise2(vec2<f32>(u * 9.0 + own * 40.0, v * 55.0)) * 0.6 + noise2(vec2<f32>(u * 60.0, v * 21.0 + own * 9.0)) * 0.4;
            var c = mix(vec3<f32>(0.096, 0.101, 0.112), vec3<f32>(0.156, 0.141, 0.144), to_and_fro(own * 37.0)) * (0.68 + 0.66 * to_and_fro(own * 7.0));
            c *= 1.0 + split * 0.28 * near;
            let blot = smoothstep(0.30, 0.55, noise2(vec2<f32>(u, v) * 13.0) * 0.8 + noise2(vec2<f32>(u, v) * 37.0) * 0.5 + own * 0.25 - 0.22);
            c = mix(c, mix(vec3<f32>(0.255, 0.250, 0.200), vec3<f32>(0.30, 0.20, 0.07), step(0.88, own)), blot * 0.45 * (1.0 - rim));
            // Damp and dust gather where the next one lies on it, and moss with them.
            let shade = exp(-max(laid.y, 0.0) / 0.014) * (1.0 - rim);
            let moss = smoothstep(0.20, 0.65, noise2(vec2<f32>(u, v) * 1.7 + 3.0) + noise2(vec2<f32>(u, v) * 29.0) * 0.4 + shade * 0.35);
            c = mix(c, vec3<f32>(0.045, 0.062, 0.024), moss * 0.60 * max(shade, 0.18) * (1.0 - rim));
            c *= 1.0 - shade * 0.60;
            c *= 1.0 - rim * 0.25;
            pbr.material.base_color = vec4<f32>(frosted(c, p, up, 0.5 * (1.0 - rim)), 1.0);
            pbr.material.perceptual_roughness = 0.58 + 0.25 * to_and_fro(own * 5.0);
            pbr.material.reflectance = vec3<f32>(0.35);
            pbr.N = bumped(pbr.N, p, near * split * 0.0014 * (1.0 - rim));
        } else if up.y > 0.4 {
            let high = 0.19;
            // No slater's line is dead straight, and old slates slip.
            let s0 = v / high + noise2(vec2<f32>(u * 0.7, v * 0.5)) * 0.10;
            let at = u / 0.21 + hash2(vec2<f32>(floor(s0), 4.0)) * 0.3 + floor(s0) * 0.5;
            let slip = hash2(vec2<f32>(floor(at), floor(s0) + 0.5));
            let s = s0 + slip * 0.10 + step(0.95, slip) * 0.22 + noise2(vec2<f32>(u * 23.0, v * 3.0)) * 0.035;
            let row = floor(s);
            let x = u / 0.21 + hash2(vec2<f32>(row, 4.0)) * 0.3 + row * 0.5;
            let own = hash2(vec2<f32>(floor(x) * 1.3 + 2.0, row * 1.7));
            let below = fract(s) * high; // metres below the edge of the slate above
            let side = min(fract(x), 1.0 - fract(x)) * 0.21;
            let gap = 1.0 - smoothstep(0.0015, 0.006, side);
            let shade = exp(-below / 0.012);
            let split = noise2(vec2<f32>(u * 9.0 + own * 40.0, v * 55.0)) * 0.6 + noise2(vec2<f32>(u * 60.0, v * 21.0)) * 0.4;
            var c = mix(vec3<f32>(0.092, 0.100, 0.118), vec3<f32>(0.158, 0.140, 0.148), hash2(vec2<f32>(own * 91.0, 3.0))) * (0.72 + 0.60 * own);
            c *= 1.0 + split * 0.24 * near;
            // Lichen likes the old ones, and moss the joints.
            let blot = smoothstep(0.30, 0.55, noise2(vec2<f32>(u, v) * 13.0) * 0.8 + noise2(vec2<f32>(u, v) * 37.0) * 0.5 + own * 0.25 - 0.22);
            c = mix(c, mix(vec3<f32>(0.255, 0.250, 0.200), vec3<f32>(0.30, 0.20, 0.07), step(0.88, own)), blot * 0.45);
            let moss = smoothstep(0.15, 0.6, noise2(vec2<f32>(u, v) * 1.7 + 3.0) + (shade + gap) * 0.35);
            c = mix(c, vec3<f32>(0.045, 0.062, 0.024), moss * 0.55 * max(shade, max(gap, 0.22)));
            c *= 1.0 - max(shade * 0.72, gap * 0.70) * mix(0.35, 1.0, near);
            pbr.material.base_color = vec4<f32>(frosted(c, p, up, 0.5), 1.0);
            pbr.material.perceptual_roughness = 0.62 + 0.2 * own;
            pbr.material.reflectance = vec3<f32>(0.35);
            // Each lies at its own small angle.
            let tilt = (vec3<f32>(own, hash2(vec2<f32>(own * 17.0, 1.0)), hash2(vec2<f32>(own * 31.0, 2.0))) - 0.5) * 0.13;
            pbr.N = bumped(normalize(pbr.N + tilt), p, near * split * 0.0012);
        } else {
            // Boards on the underside, and the edge.
            let plank = u / 0.16;
            let own = hash2(vec2<f32>(floor(plank), 7.0));
            let line = 1.0 - smoothstep(0.004, 0.014, min(fract(plank), 1.0 - fract(plank)) * 0.16);
            let grain = noise2(vec2<f32>(u * 90.0, v * 3.0 + own * 9.0)) + noise2(vec2<f32>(u * 31.0, v * 1.1)) * 0.7;
            pbr.material.base_color = vec4<f32>(vec3<f32>(0.120, 0.090, 0.068) * (0.75 + 0.5 * own) * (1.0 + grain * 0.2 * near) * (1.0 - line * 0.7), 1.0);
            pbr.material.perceptual_roughness = 0.9;
            pbr.material.reflectance = vec3<f32>(0.2);
        }
    }

    if sort() == 10.0 || sort() == 11.0 {
        // Wood in a fire: charred into scales, with embers breathing between.
        // Laid on from whichever side the face looks, so it never smears.
        let side = abs(pbr.N);
        let flat = select(select(place.xy, place.zy, side.x > side.z), place.xz, side.y > max(side.x, side.z));
        let q = flat * vec2<f32>(24.0, 30.0);
        let crack = 1.0 - smoothstep(0.01, 0.15, walls2(q + vec2<f32>(noise2(q * 0.7), noise2(q * 0.7 + 9.0)) * 0.4));
        let breath = 0.55 + 0.45 * noise2(vec2<f32>(q.x * 0.35 + globals.time * 0.9, q.y * 0.35 - globals.time * 0.6));
        let area = smoothstep(-0.35, 0.55, noise2(q * 0.16 + globals.time * 0.12));
        var hot = crack * breath * area + area * area * 0.10 * breath;
        if sort() == 11.0 {
            // Coals glow from underneath and between; ash settles on their tops.
            let deep = 1.0 - smoothstep(-0.2, 0.9, pbr.N.y + noise2(place.xz * 9.0) * 0.4);
            var shut = 0.5;
            @if(VERTEX_COLORS)
            shut = 1.0 - smoothstep(0.05, 0.75, in.color.a);
            hot = clamp(hot * 0.5 + (deep * 0.75 + shut * 1.1) * breath * (0.45 + 0.55 * area), 0.0, 1.0);
        }
        if surface.prints[3].z > 0.0 {
            // Burnt through at that moment (`char_it` in painted.rs): the embers go out, the deepest last. The clock starts anew each hour.
            var cools = globals.time + 1.0 - surface.prints[3].z;
            cools -= 3600.0 * round(cools / 3600.0);
            hot *= 1.0 - smoothstep(area * 22.0, 14.0 + area * 30.0, cools);
        }
        let ash = smoothstep(0.1, 0.6, noise2(q * 2.3)) * 0.5;
        pbr.material.base_color = vec4<f32>(mix(vec3<f32>(0.010, 0.008, 0.007), vec3<f32>(0.075, 0.070, 0.068), ash * (1.0 - crack)), 1.0);
        pbr.material.emissive = vec4<f32>(mix(vec3<f32>(1.1, 0.10, 0.008), vec3<f32>(3.4, 0.95, 0.12), hot) * hot * select(420.0, 800.0, sort() == 11.0), 1.0);
        pbr.material.perceptual_roughness = 0.95;
        pbr.material.reflectance = vec3<f32>(0.1);
    }

    @if(VERTEX_COLORS) {
        if sort() == 12.0 {
            // Colour says where across and along the limb this is: scenery.py.
            let dist = distance(p, view.world_position.xyz);
            let near = 1.0 - smoothstep(3.0, 14.0, dist);
            let mid = 1.0 - smoothstep(12.0, 40.0, dist);
            let g = vec3<f32>(in.color.rg - 0.5, in.color.b * 8.0);
            let sway = noise2(vec2<f32>(g.z * 1.6, g.x * 6.0)) * 0.022 + noise2(vec2<f32>(g.z * 5.0, g.y * 14.0 + g.x * 9.0)) * 0.007;
            let u = g.xy + sway;
            // How much of the fine detail one dot of the screen can hold: finer than that it broke up into pinstripes.
            let foot = max(length(dpdx(g.xy)), length(dpdy(g.xy)));
            let holds = 1.0 - smoothstep(0.0012, 0.0050, foot);
            // Where the wood is rough and where the sea has rubbed it smooth: no stripe is as strong as the next.
            let rough = smoothstep(-0.45, 0.55, noise2(vec2<f32>(g.z * 2.3 + 3.0, (u.x + u.y) * 11.0)));
            let wide = noise2(vec2<f32>(u.x * 27.0, g.z * 1.7)) * 0.8 + noise2(vec2<f32>(u.y * 23.0 + 9.0, g.z * 1.4)) * 0.8 + noise2(vec2<f32>((u.x - u.y) * 61.0, g.z * 3.1)) * 0.5;
            var fine = 0.0;
            if near > 0.0 { fine = (noise2(vec2<f32>((u.x + u.y) * 190.0, g.z * 7.0)) + noise2(vec2<f32>((u.x - u.y) * 330.0 + 5.0, g.z * 13.0)) * 0.8) * holds; }
            // Drying opens it along the grain: few cracks, long, running out thin at both ends.
            let line = noise2(vec2<f32>(u.x * 26.0 + 3.0, g.z * 0.55)) + noise2(vec2<f32>(u.y * 26.0, g.z * 0.5 + 4.0));
            let open = smoothstep(0.02, 0.60, noise2(vec2<f32>(g.z * 1.7, u.x * 7.0 + u.y * 6.0)));
            let wider = foot * 14.0;
            let split = (1.0 - smoothstep(0.0, 0.028 * open + wider + 0.001, abs(line - 0.1))) * open * 0.028 / (0.028 + wider * 0.5);
            let old = smoothstep(0.0, 0.8, noise2(vec2<f32>(g.z * 1.3 + 7.0, u.x * 5.0 - u.y * 5.0)));
            var c = mix(vec3<f32>(0.395, 0.368, 0.328), vec3<f32>(0.265, 0.210, 0.155), old * 0.75);
            c *= 1.0 + wide * 0.19 * mid * (0.40 + 0.60 * rough) + fine * 0.22 * near * (0.4 + 0.6 * rough);
            c = mix(c, vec3<f32>(0.050, 0.037, 0.029), split * 0.88 * mid);
            // Sand stays lying in what looks up.
            let sand = smoothstep(0.45, 0.95, pbr.N.y) * smoothstep(0.25, 0.75, noise2(place.xz * 9.0) + noise2(place.xz * 41.0) * 0.45) * mid;
            c = mix(c, vec3<f32>(0.375, 0.300, 0.215) * (1.0 + noise2(place.xz * 170.0) * 0.2 * near), sand * 0.6);
            pbr.material.base_color = vec4<f32>(c, 1.0);
            pbr.material.perceptual_roughness = 0.92;
            pbr.material.reflectance = vec3<f32>(0.2);
            pbr.N = bumped(pbr.N, p, near * holds * (wide * 0.0010 * rough + fine * 0.0007 - split * 0.005));
        }
    }
    @if(SKINNED && VERTEX_UVS_A && !SKIN && !HAIR) {
        // What somebody wears: `Stuff` in cloth.wesl, told by `is_of` in painted.rs. Its pictures lie on it evenly, so they say where the threads run.
        if sort() == 0.0 && surface.prints[4].z > 0.0 {
            let m = in.uv * surface.prints[4].z;
            let drawn = dot(pbr.material.base_color.rgb, vec3<f32>(1.0)) * surface.prints[4].y;
            var made = stuff_of(surface.prints[4].x, m, max(length(dpdx(m)), length(dpdy(m))), drawn);
            @if(SCANNED) {
                // Threads and pores from a scan, and only folds, seams and worn places painted.
                let by = surface.prints[4].w;
                let it = scanned(pbr.N, p, m / by, dpdx(m) / by, dpdy(m) / by, 1.0);
                made.times = it.times * (1.0 + 0.10 * noise2(m * vec2<f32>(9.0, 7.0)));
                made.rough = it.rough;
                made.high = drawn * 0.0022 * (1.0 - smoothstep(0.0015, 0.0045, max(length(dpdx(m)), length(dpdy(m)))));
                pbr.N = it.n;
            }
            let edge = 1.0 - clamp(abs(dot(pbr.N, pbr.V)), 0.0, 1.0);
            pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * made.times * (1.0 + made.fuzz * edge * edge * edge), pbr.material.base_color.a);
            pbr.material.perceptual_roughness = clamp(made.rough, 0.2, 1.0);
            pbr.N = bumped(pbr.N, p, made.high);
        }
    }
    if sort() == 9.0 {
        // Pine bark: tall plates with dark furrows between, redder higher up.
        // UVs are metres round the limb and along it.
        @if(VERTEX_UVS_A) {
            let dist = distance(p, view.world_position.xyz);
            let seen = 1.0 - smoothstep(10.0, 30.0, dist);
            // How much of the way round one dot of the screen takes in: threads finer than that only flicker.
            let dot_wide = max(abs(dpdx(in.uv.x)), abs(dpdy(in.uv.x)));
            // Plates are ragged, and each is a pile of thinner flakes.
            // A redwood has a bark of its own, further down, and is spared the plates.
            var plated = true;
            @if(VERTEX_COLORS && !SMALL) { plated = !(in.color.b > 0.2 && in.color.b < 0.4) || special() == 5.0; }
            var torn = vec2<f32>(0.0);
            var q = vec2<f32>(0.0);
            var furrow = 0.0;
            if plated {
            torn = vec2<f32>(noise2(in.uv * 21.0), noise2(in.uv * 21.0 + 7.0)) * 0.30 + vec2<f32>(noise2(in.uv * 57.0), noise2(in.uv * 57.0 + 3.0)) * 0.13;
            q = vec2<f32>(in.uv.x * 11.0, in.uv.y * 4.4) + vec2<f32>(noise2(in.uv * 5.0), noise2(in.uv * 5.0 + 7.0)) * 0.55 + torn;
            furrow = (1.0 - smoothstep(0.0, 0.10 + 0.24 * smoothstep(-0.4, 0.5, noise2(in.uv * 6.0 + 2.0)), walls2(q)));
            }
            var ply = 0.0;
            var flake = 0.0;
            // Further off neither shows, and a wood is mostly trees further off.
            if seen > 0.0 && plated {
                ply = 1.0 - smoothstep(0.0, 0.07, walls2(q * 2.7 + 5.0 + torn));
                flake = noise2(vec2<f32>(in.uv.x * 26.0, in.uv.y * 60.0)) + noise2(in.uv * 90.0) * 0.5;
            }
            let tone = noise2(floor(q) * 3.1 + 0.5) * 0.25;
            var stout = 0.6;
            @if(VERTEX_COLORS)
            stout = in.color.r;
            var c = mix(vec3<f32>(0.190, 0.120, 0.082), vec3<f32>(0.158, 0.130, 0.112), smoothstep(0.15, 0.6, stout));
            // Weathered grey outside, red where a flake has come away.
            let fresh = hash2(floor(q * 2.7 + 5.0 + torn) + 3.0);
            c = mix(c, vec3<f32>(0.200, 0.108, 0.064), step(0.86, fresh) * 0.35 * seen);
            c = mix(c, vec3<f32>(0.185, 0.178, 0.168), smoothstep(0.0, 0.5, noise2(in.uv * 3.1 + 11.0)) * 0.45);
            c *= 1.0 - ply * 0.38 * seen;
            c *= 1.0 + tone * seen + flake * 0.13 * seen;
            var crack = vec3<f32>(0.030, 0.021, 0.019);
            if special() == 5.0 {
                // A thorn: small grey scales in its recipe's colours, as it is drawn further off, and moss to the north.
                c = mix(surface.sand.rgb, surface.wet.rgb, clamp(0.58 + tone * 1.1 + (flake * 0.16 - ply * 0.22) * seen, 0.0, 1.0));
                let green = clamp(dot(pbr.N, vec3<f32>(0.85, 0.1, 0.45)) * 1.2, 0.0, 1.0) * smoothstep(0.2, 0.5, stout) * 0.75;
                c = mix(c, surface.rock.rgb, green * smoothstep(-0.35, 0.25, noise2(in.uv * 9.0)));
                crack = surface.sand.rgb * 0.7;
            }
            c = mix(c, crack, furrow * 0.85 * mix(0.35, 1.0, seen));
            var deep = flake * 0.0013 - furrow * 0.009 - ply * 0.0025;
            @if(VERTEX_COLORS && !SMALL)
            if in.color.b > 0.5 && special() != 5.0 {
                // Birch: white paper with dark dashes across it, cracked black at
                // the foot, and twigs of dark purple brown. blender/birch.py.
                let across = vec2<f32>(in.uv.x * 7.0, in.uv.y * 46.0) + noise2(in.uv * 13.0) * 0.5;
                let dash = smoothstep(0.30, 0.52, noise2(across)) * smoothstep(-0.25, 0.25, noise2(in.uv * vec2<f32>(5.0, 2.3) + 3.0));
                let scar = smoothstep(0.42, 0.60, noise2(in.uv * vec2<f32>(6.5, 3.0) + 17.0) + noise2(in.uv * 31.0) * 0.22);
                let cracks = smoothstep(0.62, 0.92, in.color.g + noise2(in.uv * vec2<f32>(9.0, 3.4) + 5.0) * 0.55 + noise2(in.uv * 40.0) * 0.16);
                let dark = max(max(dash * 0.72 * mix(0.45, 1.0, seen), scar * 0.9), cracks);
                var white = mix(vec3<f32>(0.62, 0.60, 0.56), vec3<f32>(0.50, 0.42, 0.35), smoothstep(-0.1, 0.6, noise2(in.uv * vec2<f32>(2.0, 5.0) + 9.0)) * 0.6);
                white *= 1.0 + flake * 0.07 * seen;
                let rough = vec3<f32>(0.060, 0.050, 0.045) * (1.0 + flake * 0.5 * seen);
                c = mix(vec3<f32>(0.070, 0.040, 0.034), mix(white, rough, dark), smoothstep(0.08, 0.20, stout));
                deep = -dash * 0.0012 - cracks * (0.002 + furrow * 0.010) - scar * 0.002;
            }
            @if(VERTEX_COLORS && !SMALL)
            if in.color.b > 0.2 && in.color.b < 0.4 && special() != 5.0 {
                // Redwood: `redwood` below. Black where it burnt. blender/trees.py.
                let b = redwood(in.uv, dot_wide, seen, dist);
                let soot = smoothstep(0.30, 0.75, in.color.g + b.stands * 0.22);
                c = mix(b.color, vec3<f32>(0.016, 0.014, 0.014) * (1.0 + b.stands * 0.6), soot);
                deep = b.deep;
                // Moss at the foot, on the ridges and more to the north. Limbs are too thin to count as a foot.
                if in.uv.y < 2.6 && stout > 0.9 {
                    let green = smoothstep(1.9, 0.1, in.uv.y + noise2(in.uv * vec2<f32>(1.6, 1.1) + 41.0) * 1.1) * clamp(pbr.N.x * 0.7 + 0.45, 0.0, 1.0);
                    let moss = smoothstep(0.25, 0.60, green + b.stands * 0.30 + noise2(in.uv * 13.0) * 0.16) * (1.0 - soot);
                    c = mix(c, vec3<f32>(0.060, 0.082, 0.024) * (1.0 + noise2(in.uv * 60.0) * 0.35 * seen), moss * 0.85);
                    deep += moss * 0.004;
                }
            }
            @if(VERTEX_COLORS && !SMALL)
            if in.color.b > 0.1 && in.color.b < 0.2 && special() != 5.0 {
                // Rowan: a smooth silver-grey skin, short brown pores across it, grey-green lichen, a few cracks at the foot.
                let sheen = noise2(in.uv * vec2<f32>(4.0, 1.4) + 3.0);
                c = mix(vec3<f32>(0.098, 0.082, 0.066), vec3<f32>(0.150, 0.138, 0.118), smoothstep(-0.4, 0.5, sheen));
                let pore = smoothstep(0.42, 0.62, noise2(in.uv * vec2<f32>(34.0, 150.0))) * seen;
                let lichen = smoothstep(0.20, 0.42, noise2(in.uv * vec2<f32>(9.0, 6.0) + 31.0) + noise2(in.uv * 40.0) * 0.25);
                let split = (1.0 - smoothstep(0.0, 0.10, abs(noise2(in.uv * vec2<f32>(11.0, 1.6) + 5.0)))) * smoothstep(0.35, 0.8, stout);
                c = mix(c, vec3<f32>(0.075, 0.052, 0.038), pore * 0.35);
                c = mix(c, vec3<f32>(0.130, 0.148, 0.098), lichen * 0.45);
                c = mix(c, vec3<f32>(0.045, 0.036, 0.030), split * 0.7);
                deep = -split * 0.006 - pore * 0.0008 + lichen * 0.0008;
            }
            @if(VERTEX_COLORS && !SMALL)
            if in.color.b > 0.4 && in.color.b < 0.5 && special() != 5.0 {
                // Oak: short grey ridges that split and join again like a net, and moss where
                // the rain runs and nobody dries it: on top of the limbs and to the north.
                let bent = in.uv + vec2<f32>(noise2(in.uv * vec2<f32>(6.0, 2.2)), noise2(in.uv * 4.0 + 9.0)) * vec2<f32>(0.05, 0.10);
                // Furrows run up the trunk, wander, part and die out; smaller ones between them. A net of cells would be a snake's skin.
                let main = abs(noise2(bent * vec2<f32>(17.0, 2.6)) + 0.35 * noise2(bent * vec2<f32>(41.0, 9.0) + 3.0));
                let small = abs(noise2(bent * vec2<f32>(38.0, 6.5) + 17.0));
                let across = smoothstep(0.30, 0.55, noise2(bent * vec2<f32>(9.0, 27.0) + 8.0)) * 0.5;
                let cleft = max(max(1.0 - smoothstep(0.0, 0.20, main), (1.0 - smoothstep(0.0, 0.14, small)) * 0.55), across * (1.0 - smoothstep(0.1, 0.5, main)));
                var grain = 0.0;
                if seen > 0.0 { grain = noise2(in.uv * vec2<f32>(70.0, 17.0)) + noise2(in.uv * 44.0) * 0.5; }
                c = mix(vec3<f32>(0.128, 0.104, 0.082), vec3<f32>(0.176, 0.164, 0.144), smoothstep(-0.3, 0.45, noise2(in.uv * vec2<f32>(3.1, 1.2) + 4.0)));
                c *= 1.0 + tone * 0.6 * seen + grain * 0.16 * seen;
                c = mix(c, vec3<f32>(0.030, 0.023, 0.018), cleft * mix(0.45, 0.85, seen));
                let wet = clamp(dot(pbr.N, vec3<f32>(0.62, 0.66, -0.20)) * 1.5 - 0.25, 0.0, 1.0) * smoothstep(0.10, 0.35, stout);
                let moss = wet * smoothstep(-0.30, 0.30, noise2(in.uv * vec2<f32>(5.0, 3.0) + 21.0) + noise2(in.uv * 23.0) * 0.3);
                c = mix(c, vec3<f32>(0.066, 0.086, 0.024) * (1.0 + grain * 0.25), moss * 0.85);
                deep = -cleft * 0.013 + grain * 0.0016 + moss * 0.004;
            }
            pbr.material.base_color = vec4<f32>(c, 1.0);
            pbr.material.perceptual_roughness = 0.95;
            pbr.material.reflectance = vec3<f32>(0.15);
            let near = 1.0 - smoothstep(4.0, 14.0, dist);
            pbr.N = bumped(pbr.N, p, near * deep);
            @if(VERTEX_COLORS && !SMALL)
            if in.color.b > 0.1 && in.color.b < 0.5 {
                // Deep folds: where the drawn slope turns its back to the eye, the light of the sky's rim runs down it in dots.
                let to_eye = normalize(view.world_position.xyz - p);
                pbr.N = normalize(pbr.N + to_eye * max(0.30 - dot(pbr.N, to_eye), 0.0));
            }
        }
    }
    let dist_pane = distance(p, view.world_position.xyz);
    if sort() == 15.0 && special() == 0.0 && dist_pane < 5.5 {
        // Close by, a pane is only the sky it mirrors.
        let graze = pow(1.0 - abs(dot(pbr.N, pbr.V)), 4.0);
        var clear: FragmentOutput;
        clear.color = vec4<f32>(sky_at(reflect(-pbr.V, pbr.N)), 0.05 + 0.6 * graze);
        clear.color = main_pass_post_lighting_processing(pbr, clear.color);
        return clear;
    }
    @if(TOWER)
    if sort() == 8.0 && in_tower(view.world_position.xyz) {
        // From within the lighthouse the same panes look out: sky, and below it
        // sea and land in the haze, through glass that salt has dulled.
        let ray = -pbr.V;
        let low = sky_at(normalize(vec3<f32>(ray.x, 0.02, ray.z)));
        // Down there it is dark sea and dull turf, with the haze over it, not the colour of the horizon.
        let grey = dot(low, vec3<f32>(0.21, 0.72, 0.07));
        let below = grey * mix(vec3<f32>(0.24, 0.33, 0.37), vec3<f32>(0.20, 0.23, 0.15), smoothstep(-0.2, 0.5, noise2(ray.xz / max(-ray.y, 0.05) * 1.3)));
        let far = mix(low, below, smoothstep(0.02, -0.16, ray.y));
        let dull = fbm2(place.xz * 3.0 + p.yy * 4.0) * 0.5 + 0.5;
        var out_there: FragmentOutput;
        out_there.color = vec4<f32>(select(far, sky_at(ray), ray.y > 0.02) * (0.72 + 0.16 * dull), 1.0);
        out_there.color = main_pass_post_lighting_processing(pbr, out_there.color);
        return out_there;
    }
    if sort() == 8.0 || sort() == 15.0 {
        // Follow the line of sight through the pane to a wall that is not there.
        let n = steady_way(select(pbr.N, -pbr.N, dot(pbr.N, pbr.V) < 0.0), 256.0);
        let right = vec3<f32>(n.y, 0.0, -n.x);
        let ray = -pbr.V;
        let into = max(-dot(ray.xz, n), 0.2);
        let deep = 1.7;
        let hit = place + ray * (deep / into);
        let u = dot(hit, right);
        let v = hit.y;
        // Shelves of books, and bare boards between them.
        let shelf = v / 0.44;
        let row = floor(shelf);
        let up = fract(shelf);
        let bay = floor(u / 1.15 + hash2(vec2<f32>(row, 1.0)) * 0.3);
        let filled = step(0.5, hash2(vec2<f32>(bay, row + 3.0)));
        let book = floor(u / 0.075 + sin(u * 7.0) * 0.35);
        let luck = hash2(vec2<f32>(book, row));
        let tall = 0.42 + luck * 0.40;
        let spine = mix(vec3<f32>(0.20, 0.075, 0.035), vec3<f32>(0.085, 0.085, 0.055), hash2(vec2<f32>(book + 9.0, row))) * (0.45 + luck * 0.9);
        var c = vec3<f32>(0.36, 0.23, 0.12) * (0.85 + 0.15 * sin(u * 34.0));
        c = mix(c, spine, filled * step(up, tall) * step(0.10, up));
        c = mix(c, vec3<f32>(0.16, 0.085, 0.04), step(up, 0.10));
        // The lighthouse has a bare white stair, and no shelves: the nearer, the more the painted room is like that, so that
        // nobody sees the one give way to the other (`real_windows`).
        var bare = 0.0;
        if special() == 2.0 { bare = 1.0 - smoothstep(18.0, 55.0, dist_pane); }
        c = mix(c, vec3<f32>(0.40, 0.33, 0.29), bare * 0.92);
        // One lamp somewhere in the room, breathing as flames do.
        let lamp = vec2<f32>(floor(u / 2.6) * 2.6 + 1.3, floor((v + 0.4) / 2.6) * 2.6 + 1.25);
        let d = length(vec2<f32>(u, v) - lamp);
        let breath = 1.0 + 0.05 * sin(globals.time * 7.1) * sin(globals.time * 2.3);
        let lit = c * (vec3<f32>(1.0, 0.64, 0.30) * mix(4.2 / (0.55 + d * d * 1.3), 1.1, bare) * breath * air.hour.z + sky_light(vec3<f32>(0.0, 0.3, 0.0)) * mix(0.35, 1.1, bare));
        let bulb = vec3<f32>(2.6, 1.7, 0.7) * exp(-d * d * 26.0) * air.hour.z * (1.0 - bare);
        // Old panes ripple, and hold a little of the evening sky.
        let old = noise2(vec2<f32>(dot(place, right) * 7.0, p.y * 5.0)) * 0.05;
        let sky = sky_at(reflect(ray, normalize(pbr.N + vec3<f32>(old)))) * (0.05 + 0.6 * pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 4.0));
        var room: FragmentOutput;
        var solid = 1.0;
        var shown = lit + bulb + sky;
        if sort() == 15.0 {
            if special() > 0.0 {
                // `real_windows`: glass before the room that is really there. It mirrors a little of the sky, and in the corners
                // and in streaks salt and dust have stayed on it. From far off the painted room is there instead, by degrees.
                let painted_in = smoothstep(14.0, 24.0, dist_pane);
                let streaks = fbm2(vec2<f32>(dot(place, right) * 9.0, p.y * 1.7)) * 0.5 + 0.5;
                let dust = 0.03 + 0.13 * smoothstep(0.45, 0.85, streaks);
                let mirrors = 0.04 + 0.55 * pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 4.0);
                let glass = dust + mirrors;
                let on_glass = (sky_at(reflect(ray, normalize(pbr.N + vec3<f32>(old)))) * mirrors + sky_light(pbr.N) * 0.35 * dust) / glass;
                solid = mix(glass, 1.0, painted_in);
                // In the lighthouse the lamp on the stair lights the dust on the glass, more towards the top: so a window
                // does not lose its glow when one comes near, and from within nothing is different.
                var glow = vec3<f32>(0.0);
                if special() == 2.0 { glow = vec3<f32>(1.0, 0.52, 0.17) * air.hour.z * breath * (0.13 + 0.10 * smoothstep(-0.7, 0.7, sin(p.y * 2.24)) + 0.10 * streaks); }
                shown = mix(on_glass * glass + glow, shown, painted_in) / solid;
            } else {
                solid = mix(0.10, 1.0, smoothstep(5.5, 16.0, dist_pane));
            }
        }
        room.color = vec4<f32>(in_air(shown, p, pbr.material.flags), solid * over_the_sea(p, view.world_position.xyz));
        room.color = main_pass_post_lighting_processing(pbr, room.color);
        return room;
    }

    var out: FragmentOutput;
    if (pbr.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) != 0u {
        out.color = pbr.material.base_color;
    } else {
        var left = 1.0;
        if sort() != 2.0 && sort() != 3.0 && sort() != 13.0 && distance(p, view.world_position.xyz) < 17.0 {
            left = beside_things(p, pbr.N);
        }
        open *= left;
        // The laboratory's walls and floor have their light kept: what stands before them takes of that too.
        kept *= left;
        // Nothing is baked into a body: how much rock is over it, it is told (`shut_in` in painted.rs).
        @if(SKINNED) { open *= 1.0 - surface.prints[3].x; }
        @if(SKIN) { open = hollow(open * flesh_sky); }
        pbr.diffuse_occlusion = open;
        // Indoors the sky is only what the windows show of it.
        var indoors = -1;
        if sort() != 1.0 && sort() != 2.0 && sort() != 3.0 && sort() != 13.0 { indoors = select(room_of(p), 6, in_cellar(p) || in_tent(p)); }
        if indoors >= 0 && indoors < 6 && sort() == 7.0 {
            // Boards under a roof keep their colour: scrubbed and waxed, not silvered.
            let deep = dot(pbr.material.base_color.rgb, vec3<f32>(0.33));
            pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * mix(vec3<f32>(2.3, 1.85, 1.45), vec3<f32>(1.25, 1.05, 0.88), smoothstep(0.05, 0.20, deep)), 1.0);
        }
        if indoors == 5 && (sort() == 6.0 || sort() == 7.0) {
            // Flags and boards in the lighthouse are dry, and pale where feet have gone.
            pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * mix(1.9, 3.0, smoothstep(0.5, 0.9, pbr.N.y)), 1.0);
        }
        var puddle = 0.0;
        var film = 0.0;
        @if(!SKIN && !MULLEIN)
        if air.weather.x > 0.0 && indoors < 0 && (sort() == 2.0 || sort() == 3.0 || sort() == 13.0) {
            // Leaves and blades lie many over one another, and each layer pays: they are only darker, and shine a little more.
            // With all that the ground gets, the woods in rain were 1.2 ms dearer.
            let wets = air.weather.x * smoothstep(0.12, 0.42, open.x);
            pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * mix(vec3<f32>(1.0), vec3<f32>(0.74, 0.80, 0.72), wets), pbr.material.base_color.a);
            pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, min(pbr.material.perceptual_roughness, 0.42), wets);
        } else if air.weather.x > 0.0 && indoors < 0 {
            let up = pbr.N.y;
            let far_off = distance(p, view.world_position.xyz);
            // Whether a roof keeps it dry is only to be seen from near by.
            var gets = 1.0;
            if far_off < 60.0 { gets = rained_on(p); }
            // Where no sky looks in there is no rain either: the cave, the inside of things.
            let soaked = air.weather.x * gets * smoothstep(0.12, 0.42, open.x) * smoothstep(-0.75, 0.25, up) * smoothstep(-0.05, 0.25, p.y - surface.kind.z - air.sky[0].w);
            if soaked > 0.0 {
                // It does not dry, nor darken, all at once: in blots, and what stands upright stays paler under its ledges.
                var blots = 1.0;
                if soaked < 0.97 { blots = clamp(soaked * 1.7 - 0.35 - 0.35 * noise2(place.xz * 1.9 + place.y * 1.3) * (1.0 - soaked), 0.0, 1.0); }
                // Gleam and puddles only as far as one can make them out; beyond that it is just darker.
                let gleams = 1.0 - smoothstep(45.0, 70.0, far_off);
                var takes = select(0.52, 0.42, drinks > 0.5); // what is left of its light
                var slick = mix(0.30, 0.55, drinks); // how smooth the water makes it
                var skins = 1.0; // how much of a skin of water stays on it
                if air.tent[1].w > 0.5 {
                    // Each as it is (`rain_by_kind`): wood drinks where it stands upright, and only what looks up is glazed.
                    if sort() == 7.0 || sort() == 12.0 { slick = mix(0.78, 0.40, smoothstep(0.35, 0.85, up)); }
                    @if(SKINNED) {
                        // What people wear: wool and linen soak and do not gleam; leather a little; on oilskin it stands in drops.
                        if sort() == 0.0 && (special() == 0.0 || special() == 15.0) {
                            let stuff = surface.prints[4].x;
                            slick = 0.74;
                            skins = 0.0;
                            if stuff == 4.0 { slick = 0.56; takes = 0.64; skins = 0.3; }
                            if stuff == 5.0 {
                                takes = 0.82;
                                slick = 0.34;
                                @if(VERTEX_UVS_A) { slick = mix(0.46, 0.20, smoothstep(0.20, 0.45, noise2(in.uv * 190.0))); }
                            }
                        }
                    }
                }
                if sort() == 9.0 || sort() == 10.0 || sort() == 11.0 { takes = 0.85; }
                takes = mix(takes, 1.0, pbr.material.metallic * 0.6);
                let was = pbr.material.base_color.rgb;
                let grey = dot(was, vec3<f32>(0.2126, 0.7152, 0.0722));
                let was_rough = pbr.material.perceptual_roughness;
                // Darker, and deeper in colour.
                // Whitewash hardly takes any, and stays white.
                let pale = smoothstep(0.30, 0.60, grey);
                let deep = max(mix(vec3<f32>(grey), was, mix(1.22, 1.0, pale)), vec3<f32>(0.0)) * mix(takes, 0.84, pale);
                pbr.material.base_color = vec4<f32>(mix(was, deep, blots), pbr.material.base_color.a);
                pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, min(pbr.material.perceptual_roughness, slick), blots);
                // A thin skin of water on what lies flat and does not drink.
                film = blots * smoothstep(0.25, 0.90, up) * mix(0.30, 0.16, drinks) * gleams * skins;
                @if(SEA_BED)
                if gleams > 0.0 && up > 0.94 && path_here > 0.15 {
                    // It stands in the hollows of a trodden path: few long shallow puddles, that grow while it rains.
                    let lies = fbm2(place.xz * 0.62 + 71.0) + 0.16 * noise2(place.xz * 3.3) + 0.05 * noise2(place.xz * 11.0);
                    let full = mix(0.62, 0.10, blots * blots);
                    let brim = lies - full + (path_here - 1.0) * 0.55 + (up - 1.0) * 5.0;
                    // Mud round it, soaked black.
                    let rim = smoothstep(-0.22, 0.0, brim);
                    pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * mix(1.0, 0.62, rim), 1.0);
                    film = mix(film, 0.60, rim);
                    puddle = smoothstep(0.0, 0.11, brim) * gleams;
                    if puddle > 0.0 {
                        let rings = rain_rings(place.xz, globals.time, far_off);
                        pbr.N = normalize(mix(pbr.N, vec3<f32>(0.0, 1.0, 0.0), puddle) - vec3<f32>(rings.x, 0.0, rings.y) * 0.22 * puddle);
                        pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * mix(1.0, 0.55, puddle), 1.0);
                    }
                }
            }
        }
        let fades = shadows_fade(p);
        @if(SKIN) {
            flesh_faces = in.world_normal * inverseSqrt(max(dot(in.world_normal, in.world_normal), 0.0001));
            flesh = skin_here(p, flesh_faces, flesh_shines);
            flesh.strong *= flesh_bare;
        }
        @if(HAIR) {
            // Each hair's brightness in the picture is its own: so is its lean. What the vertices say of the roots is shade.
            var plain_hair = pbr.material.base_color.rgb;
            @if(VERTEX_COLORS) { plain_hair /= max(in.color.rgb, vec3<f32>(0.001)); }
            strand_here = Strand(hair_runs, one_hair(pbr.material.base_color.rgb), clamp(pbr.material.perceptual_roughness * 0.55, 0.22, 0.48), pbr.N, 0.0, hairs_own(plain_hair));
            hair_open = clamp(open.x, 0.0, 1.0);
            // Its picture (blender/people/kit/tufts3.py) has two rows of tufts, each with its roots on top: down there the others stand close.
            @if(VERTEX_UVS_A) { hair_open *= mix(0.45, 1.0, smoothstep(0.0, 0.55, fract(in.uv.y * 2.0))); }
        }
        @if(SKIN || (!SKINNED && !MULLEIN)) { out.color = sunlit(pbr, fades); }
        @if(!SKIN && (SKINNED || MULLEIN)) {
            out.color = vec4<f32>(0.0);
            var by_strands = false;
            @if(HAIR) { by_strands = surface.prints[3].y > 0.5; if by_strands { out.color = sunlit(pbr, fades); } }
            if !by_strands {
            if fades < 1.0 { out.color = apply_pbr_lighting(pbr); }
            if fades > 0.0 {
                pbr.flags &= ~MESH_FLAGS_SHADOW_RECEIVER_BIT;
                out.color = mix(apply_pbr_lighting(pbr), out.color, 1.0 - fades);
            }
            }
        }
        // So far that is the sun or moon alone, its shadows taken out, for no light
        // here comes from all sides. The waves gather only that into a net.
        let sunk = surface.kind.z + air.sky[0].w - p.y;
        if sunk > 0.0 && sunk < 4.5 && surface.kind.y >= 0.0 {
            let entry = came_in(p.xz, sunk);
            var stirred = vec3<f32>(0.0, 0.0, 1.0);
            @if(SEA_BED)
            if surface.pool.w > 0.0 { stirred = stirred_light(entry, sunk); }
            out.color = vec4<f32>(out.color.rgb * light_net(entry + place.xz - p.xz + stirred.xy, sunk) * stirred.z, out.color.a);
        }
        @if(MULLEIN) { pbr.material.base_color = vec4<f32>(shaded, 1.0); }
        let metal = pbr.material.metallic;
        // The panes round the great lamp let its light out; they are not lit up by it.
        let clear = select(1.0, 0.06, special() == 3.0);
        let shine = mix(0.16 * pbr.material.reflectance * pbr.material.reflectance, pbr.material.base_color.rgb, metal);
        out.color = vec4<f32>(out.color.rgb + lamp_light(p, pbr.N, pbr.V, pbr.material.base_color.rgb * (1.0 - metal) * clear, shine, max(pbr.material.perceptual_roughness, 0.12)), out.color.a);
        out.color = vec4<f32>(out.color.rgb * mix(0.55, 1.0, left), out.color.a);
        @if(SKINNED && !SKIN && !HAIR) {
            // The white of an eye and what they wear stand in the same light as the face: by a fire the eyes glowed red in it.
            if special() != 13.0 {
                let own = max(pbr.material.base_color.rgb, vec3<f32>(0.01));
                out.color = vec4<f32>(on_people(out.color.rgb / own) * own, out.color.a);
            }
        }
        var body = pbr.material.base_color.rgb * (1.0 - pbr.material.metallic * 0.6);
        @if(VERTEX_COLORS) {
            // Fur is dark at the roots and pale at the tips. Where all light is even, as under the ground, that is all one
            // sees of it, and it looks like gravel: there one hair is much like the next.
            if indoors == 6 && special() == 13.0 && (pbr.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK {
                // His face has a paint of its own, and keeps it.
                body *= 0.55 * pow(0.17 / max(dot(in.color.rgb, vec3<f32>(0.333)), 0.03), 0.6);
            }
        }
        var fill: vec3<f32>;
        // How much of the sky gets here: less in the laboratory's hall, which is no room of `indoors`.
        var sky_gets = 1.0;
        if indoors == 6 {
            // Under the ground no sky comes in: only what the rock gives back of the lamp there, and less where it is hollow.
            let from_lamp = from_hatch(p) - CELLAR_LAMP;
            fill = vec3<f32>(1.0, 0.60, 0.26) * fract(cellar_says()) * CELLAR_BACK / (1.0 + 0.055 * dot(from_lamp, from_lamp)) * (1.0 - 0.25 * pbr.N.y) * min(open.x * 1.4, 1.0) * left;
            // The rock has its shade baked in. A body has none and glowed among it: it is lit from where the lamp is, and least
            // on the side turned away.
            // The werewolf has numbers of his own.
            @if(SKINNED)
            if special() != 13.0 {
                let turned = 0.5 - 0.5 * dot(pbr.N, normalize(from_lamp + vec3<f32>(0.0, 0.0001, 0.0)));
                var gets = CELLAR_CLOTHES;
                @if(SKIN) { gets = CELLAR_SKIN; }
                fill *= mix(gets.x, gets.y, turned * turned);
            }
            // The cloth of the tent's hall hands its lanterns' light on, from everywhere about the same.
            if in_tent(p) {
                // From the floor at the middle of its front.
                let q = p + vec3<f32>(air.origin.x, 0.0, air.origin.z) - vec3<f32>(0.5 * (air.tent[0].x + air.tent[1].x), air.tent[0].y + 0.3, air.tent[1].z - 0.1);
                let lamps = hall_lamp(HALL_LAMP_0 - q, pbr.N) + hall_lamp(HALL_LAMP_1 - q, pbr.N) + hall_lamp(HALL_LAMP_2 - q, pbr.N) + 0.7 * hall_lamp(HALL_LAMP_3 - q, pbr.N);
                fill = vec3<f32>(1.0, 0.68, 0.38) * HALL_BACK * (0.07 * (1.0 - 0.25 * pbr.N.y) + 2.6 * lamps) * min(open.x * 1.4, 1.0) * left;
                fill += vec3<f32>(1.0, 0.40, 0.12) * (HALL_BACK * 1.5 * (1.0 + 0.07 * sin(globals.time * 3.1) + 0.06 * sin(globals.time * 7.3 + 1.0) + 0.04 * sin(globals.time * 13.7)) * hall_stove(HALL_STOVE - q, pbr.N)) * min(open.x * 1.4, 1.0) * left;
            }
            // And what falls in at the open hatch, straight down for the most part.
            let up = -from_hatch(p);
            let d2 = max(dot(up, up), 0.15);
            let way = up / sqrt(d2);
            fill += air.room_light[5].rgb * (floor(cellar_says()) - 1.0) * CELLAR_HATCH * max(way.y, 0.0) * way.y * way.y * (0.12 + max(dot(pbr.N, way), 0.0)) / (d2 + 0.4) * min(open.x * 1.4, 1.0) * left;
            open = vec3<f32>(1.0);
        } else if indoors >= 0 {
            // `open` is how much of a window this sees; the rest is what the
            // walls hand on, a little more of it upwards from the floor.
            var light = air.room_light[indoors];
            @if(SKIN || HAIR || SKINNED) { light = vec4<f32>(on_people(light.rgb), light.a); }
            fill = sky_light(vec3<f32>(0.0, 0.2, 0.0)) * open + light.rgb * (0.92 - 0.14 * pbr.N.y) * mix(select(0.55, 0.78, indoors == 5), 1.0, min(open.x * 3.0, 1.0)) * left;
            // A face has the lit walls of the room all round it, and is not one of them.
            @if(SKIN || HAIR) { fill += light.rgb * 0.45 * left; }
            open = vec3<f32>(1.0);
        } else {
            fill = sky_light(pbr.N) + window_light(p, pbr.N);
            // Sunlit sand and stone throw light sideways, on whatever stands upright.
            fill += air.ground.rgb * air.ground.w * 0.9 * (1.0 - pbr.N.y * pbr.N.y);
            // Slate in shade is grey: under the whole blue dome it came out like painted tin.
            if sort() == 14.0 { fill = mix(fill, vec3<f32>(dot(fill, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.5); }
            if surface.roof.z > 0.0 && sort() != 14.0 {
                // Under a roof the blue overhead is shut out. What comes in at the open side has been on the ground before.
                let within = surface.roof.zw - abs(place.xz - surface.roof.xy);
                let under = smoothstep(-0.3, 1.0, min(within.x, within.y));
                fill = mix(fill, dot(fill, vec3<f32>(0.2126, 0.7152, 0.0722)) * vec3<f32>(0.98, 1.0, 1.03), under * 0.85);
            }
            // What stands in the laboratory is lit as its walls are, day and night, a little more from above, where the tubes are;
            // of the sky it gets what the door and the glass let in. The walls have theirs kept: `kept`.
            if special() != 12.0 && sort() != 1.0 && sort() != 2.0 && sort() != 3.0 && sort() != 13.0 {
                let hall = in_hall(p);
                if hall.x > 0.0 {
                    let through_door = mix(0.08, 0.45, hall.y * hall.y);
                    fill = mix(fill, HALL_LIGHT * (0.95 + 0.30 * pbr.N.y) * left + fill * through_door + gem_light(p, pbr.N), hall.x);
                    sky_gets = mix(1.0, through_door, hall.x);
                    if pbr.material.metallic > 0.5 { kept += pbr.material.base_color.rgb * gem_mirror(p, reflect(-pbr.V, pbr.N)) * hall.x; }
                }
            }
        }
        @if(!MULLEIN)
        if sort() == 2.0 || sort() == 3.0 {
            // Light comes through leaves from behind.
            let through = pow(max(dot(-pbr.V, air.moon.xyz), 0.0), 3.0);
            fill += air.moon_color.rgb * through * 0.35;
        }
        if special() == 9.0 {
            // A single thin leaf, lit from its far side: the thorn's (src/world/hawthorn.rs).
            let far_side = max(-dot(pbr.N, air.moon.xyz) * sign(dot(pbr.N, pbr.V) + 0.0001), 0.0);
            fill += air.moon_color.rgb * vec3<f32>(1.5, 1.25, 0.35) * far_side * 0.7;
        }
        @if(VERTEX_COLORS) {
            if sort() == 13.0 && in.color.b < 0.8 {
                // Lit from the far side, a leaf glows yellow-green.
                let far_side = max(-dot(pbr.N, air.moon.xyz) * sign(dot(pbr.N, pbr.V)), 0.0);
                fill += air.moon_color.rgb * vec3<f32>(1.5, 1.25, 0.35) * far_side * 0.45 * in.color.r;
            }
        }
        if lets_through > 0.0 {
            // Weed lit from the far side.
            fill += air.moon_color.rgb * vec3<f32>(1.25, 1.1, 0.5) * max(-dot(pbr.N, air.moon.xyz), 0.0) * lets_through;
        }
        out.color = vec4<f32>(out.color.rgb + body * fill * open, out.color.a);
        if special() == 13.0 && indoors == 6 {
            // Down there the lamp far behind one draws his head and shoulders, thinly; the rest of him stays in the dark.
            let n = in.world_normal * inverseSqrt(max(dot(in.world_normal, in.world_normal), 0.0001));
            // On his bare face it would wash out the dark round his eyes.
            let furry = select(0.12, 1.0, (pbr.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK);
            let to_lamp = normalize(CELLAR_LAMP + vec3<f32>(0.0, 1.2, 0.0) - from_hatch(p));
            let edge = pow(1.0 - min(abs(dot(n, pbr.V)), 1.0), 2.4);
            let lit = smoothstep(-0.35, 0.8, dot(n, to_lamp) + 0.6 * n.y) * smoothstep(-2.9, -2.1, from_hatch(p).y);
            out.color = vec4<f32>(out.color.rgb + vec3<f32>(1.0, 0.62, 0.30) * fract(cellar_says()) * edge * lit * CELLAR_EDGE * furry, out.color.a);
        }
        if special() == 13.0 && indoors < 0 {
            // The werewolf by night, or nobody could tell him from the wood: moonlight in the tips of his fur, along his
            // edge alone, most where he is turned up or to the moon. Fur has two sides, so whichever is seen.
            let n = in.world_normal * inverseSqrt(max(dot(in.world_normal, in.world_normal), 0.0001));
            // Far off the edge would be thinner than a pixel: there it is broader.
            let away = smoothstep(6.0, 24.0, distance(p, view.world_position.xyz));
            let edge = pow(1.0 - min(abs(dot(n, pbr.V)), 1.0), mix(3.0, 1.7, away)) * mix(1.0, 1.4, away);
            let lit = 0.25 + 0.45 * clamp(n.y, 0.0, 1.0) + 0.60 * clamp(dot(n, air.moon.xyz) * 0.6 + 0.4, 0.0, 1.0);
            out.color = vec4<f32>(out.color.rgb + air.moon_color.rgb * edge * lit * 0.30 * air.hour.z * smoothstep(0.1, 0.5, open.x), out.color.a);
        }
        // A thin bright outline where a surface turns away towards the sky.
        // Not on one's own clothes: looked down on they turn away nearly everywhere, and in the fold of an armpit altogether.
        let graze = select(pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 4.0), 0.0, sort() == 0.0 && (special() == 15.0 || special() == 17.0 || (special() == 16.0 && surface.prints[3].y > 0.5)));
        // Under one part in five hundred of the sky's light nobody sees it.
        var mirror = vec3<f32>(0.0);
        if graze > 0.02 || wet_shine > 0.0 || film > 0.0 || puddle > 0.0 {
            mirror = sky_with(reflect(-pbr.V, pbr.N), select(0.0, 1.0, wet_shine > 0.0 || film > 0.0 || puddle > 0.0));
        }
        @if(!MULLEIN)
        if indoors < 0 { out.color = vec4<f32>(out.color.rgb + mirror * open * sky_gets * (graze * 0.10 + max(wet_shine, film) * (0.05 + graze * 0.8)), out.color.a); }
        if puddle > 0.0 {
            // Water: the colour of the sky it lies under, the more so the flatter one looks.
            let gives = 0.02 + 0.98 * pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 5.0);
            out.color = vec4<f32>(mix(out.color.rgb, mirror * mix(open, vec3<f32>(1.0), 0.5) * 0.74, puddle * clamp(gives, 0.0, 0.80)), out.color.a);
        }
    }
    @if(TOWER) { out.color = vec4<f32>(mix(out.color.rgb, glassy.rgb, glassy.a), out.color.a); }
    out.color = vec4<f32>(out.color.rgb + kept, out.color.a);
    out.color = vec4<f32>(in_air(out.color.rgb * through_water(p, view.world_position.xyz), p, pbr.material.flags), out.color.a * over_the_sea(p, view.world_position.xyz));
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    // Whatever is solid, but not the ground, leaves word how far off it is, for the still water that may lie before it:
    // `behind` in brook.wesl. On the way to the screen all above 1 is cut off.
    if sort() != 1.0 && (pbr.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) <= STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK {
        out.color.a = 1.0 + distance(p, view.world_position.xyz);
    }
    return out;
}
