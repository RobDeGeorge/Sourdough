//! The spell book (the owner's note 136): heavy and old, it lies on a stand of its own in the laboratory and is taken with G like all
//! that one holds (`in_hand.rs`). In use it floats open over the left hand; the right one casts. The right mouse button turns to the next
//! spell, whose sign glows on the page and in the palm; the left one casts it, and held down for a moment it grows. What flies is a line
//! of `SHOTS` (`shots.rs`); here is the book, which spells are in it, and how they leave the hand.
//!
//! The book, the leaf that turns and the desk are `assets/things/spell-book.glb`, from blender/spell_book.py: `HIGH`, `LEANS`,
//! `OPENS` and `LEAF` are the same there.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::gusts::{Air, Gust};
use super::quake::{Quake, Rocks};
use super::hearing::happens;
use super::in_hand::{Carried, Place, pieces};
use super::lab::Lab;
use super::layers::Layer;
use super::painted::Painted;
use super::spell_wheel::{self, Asked, Lives, Mote, Ring, Seal, Shines, Wheel};
use super::shots::{self, FALLS, Faces, Flickers, Lit, SHOTS, Sort, What, glow_paint};
use super::swing::{Heft, Pose, SWORD, Sway};
use crate::area::{CurrentArea, InArea};
use crate::feel::Feel;
use crate::messages::ToUi;
use crate::player::motion::{Motion, met_by_blows};
use crate::player::{CameraSystems, MoveMode, Player, PlayerCamera, PlayerIntent};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

/// Its stand in the hall, in line with those of the guns, and how high the book lies on it. As the laboratory counts.
const STANDS: Vec3 = Vec3::new(1.2, 0.0, -2.6);
const HIGH: f32 = 1.10;
const LEANS: f32 = 0.85;
const FILE: &str = "things/spell-book.glb";
/// Over the left hand: left of the eye, below it and before it, so that the thumb on its lower edge is seen beside the figure
/// with one's health.
pub(super) const HELD: Vec3 = Vec3::new(-0.215, -0.175, -0.60);
/// The palm of the right one.
pub(super) const PALM: Vec3 = Vec3::new(0.24, -0.20, -0.50);
/// How far below `PALM` the foot of the waiting ice is, in the hollow of the hand.
const ICE_FOOT: f32 = 0.07;
/// How the open hand stands away from `PALM` just now, as the eye sees it; the hand itself is in `gloves.rs`.
#[derive(Resource, Clone, Copy, Default)]
pub(super) struct Casting(pub Transform);
/// Seconds to grow to its strongest, for the page to fill again, and to turn it.
const GROWS: f32 = 1.0;
const RESTS: f32 = 0.6;
const TURNS: f32 = 0.50;
/// Metres to which one aims.
const AIMS: f32 = 60.0;

/// What a spell does.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Flies(What),
    /// `gusts.rs`
    Blows,
    /// `quake.rs`
    Rises,
}

struct Spell {
    does: Kind,
    /// How many leave the hand, one after the other, and seconds between them.
    many: u32,
    apart: f32,
    /// Its sign: how bright at a place on the page, both from -1 to 1, up being 1.
    sign: fn(Vec2) -> f32,
    /// What is heard as it comes to the front of the ring.
    note: &'static str,
}

const SPELLS: [Spell; 4] = [
    Spell { does: Kind::Flies(What::Fireball), many: 1, apart: 0.0, sign: flame, note: "wheel_fire" },
    Spell { does: Kind::Flies(What::IceSpike), many: 3, apart: 0.10, sign: shards, note: "wheel_ice" },
    Spell { does: Kind::Blows, many: 1, apart: 0.0, sign: spiral, note: "wheel_wind" },
    Spell { does: Kind::Rises, many: 1, apart: 0.0, sign: peaks, note: "wheel_earth" },
];
/// The page of the earth spell, turned over while its switch is off.
const EARTH: usize = 3;

impl Spell {
    fn what(&self) -> Option<What> {
        if let Kind::Flies(what) = self.does { Some(what) } else { None }
    }
}
/// Ochre: not to be taken for the fire's.
pub(super) const OCHRE: LinearRgba = LinearRgba::rgb(0.80, 0.66, 0.16);
pub(super) const WIND: LinearRgba = LinearRgba::rgb(0.42, 0.95, 0.66);

/// 1 inside, 0 outside, soft over a little way; `d` is how far outside.
fn within(d: f32) -> f32 {
    (0.5 - d / 0.05).clamp(0.0, 1.0)
}

/// A tongue of fire with a smaller one left out of it, in a ring.
fn flame(p: Vec2) -> f32 {
    let tongue = |p: Vec2, size: f32| {
        let p = p / size;
        let up = ((p.y + 0.75) / 1.5).clamp(0.0, 1.0);
        let wide = 0.52 * (up * std::f32::consts::PI).sin().max(0.0).powf(0.8) * (1.15 - up);
        ((p.x - 0.16 * (up * 5.0).sin() * up).abs() - wide).max(p.y.abs() - 0.75) * size
    };
    let one = within(tongue(p, 0.85)) * (1.0 - within(tongue(p + Vec2::Y * 0.22, 0.42)));
    one.max(ring(p))
}

/// Three long shards side by side, in a ring.
fn shards(p: Vec2) -> f32 {
    let shard = |x: f32, high: f32| {
        let q = p - Vec2::new(x, 0.0);
        within((q.x.abs() / 0.13 + q.y.abs() / high - 1.0) * 0.12)
    };
    shard(-0.32, 0.45).max(shard(0.0, 0.68)).max(shard(0.32, 0.45)).max(ring(p))
}

/// Two arms of wind that run out from the middle, in a ring.
fn spiral(p: Vec2) -> f32 {
    use std::f32::consts::PI;
    let out = p.length();
    // Across an arm, from its middle, 0 to half the way to the next.
    let turn = (p.y.atan2(p.x) - out * 7.0).rem_euclid(PI);
    let across = turn.min(PI - turn) * out / (1.0 + (7.0 * out).powi(2)).sqrt();
    let thick = 0.075 * (1.0 - out / 0.80);
    within((across - thick).max(out - 0.74)).max(ring(p))
}

/// Three peaks that stand on one line, the middle one highest, in a ring.
fn peaks(p: Vec2) -> f32 {
    let peak = |x: f32, foot: f32, high: f32, wide: f32| {
        let up = (p.y - foot) / high;
        let side = (p.x - x).abs() - wide * (1.0 - up);
        within(side.max(foot - p.y).max(p.y - foot - high) * 0.8)
    };
    let gap = |x: f32| 1.0 - within((p.x - x).abs() - 0.02);
    let all = (peak(-0.34, -0.42, 0.62, 0.18) * gap(-0.17)).max(peak(0.0, -0.42, 1.02, 0.25)).max(peak(0.34, -0.42, 0.50, 0.18) * gap(0.17));
    all.max(ring(p))
}

fn ring(p: Vec2) -> f32 {
    within((p.length() - 0.90).abs() - 0.03)
}

pub(super) fn drawn(sign: fn(Vec2) -> f32) -> Image {
    const SIZE: u32 = 128;
    let at = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
    let dots = (0..SIZE * SIZE)
        .flat_map(|i| {
            let much = (sign(Vec2::new(at(i % SIZE), -at(i / SIZE))) * 255.0).round() as u8;
            // Ready for what is added to the picture, and as strong for what covers it.
            [much, much, much, much]
        })
        .collect();
    Image::new(Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 }, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

/// A sign in ink: the picture as `drawn`, but it covers a little more than it shines, so that a dark line runs round it.
fn inked(sign: fn(Vec2) -> f32) -> Image {
    let mut image = drawn(sign);
    let (wide, high) = (image.width() as i32, image.height() as i32);
    if let Some(dots) = &mut image.data {
        let lit: Vec<u8> = dots.iter().step_by(4).copied().collect();
        for (i, dot) in dots.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as i32 % wide, i as i32 / wide);
            let round = (-3..=3).flat_map(|v| (-3..=3).map(move |u| (u, v))).filter(|(u, v)| u * u + v * v <= 10);
            dot[3] = round.filter(|(u, v)| (0..wide).contains(&(x + u)) && (0..high).contains(&(y + v))).map(|(u, v)| lit[((y + v) * wide + x + u) as usize]).max().unwrap_or(0);
        }
    }
    image
}

#[derive(Component, Default)]
struct Book {
    page: usize,
    /// How far the leaf is over, 0 to 1; at 1 it lies.
    turned: f32,
    /// How long the button has been held, if it is.
    grows: Option<f32>,
    rests: f32,
    /// What is still to leave the hand: how many, how strong, and seconds until the next.
    leaves: Option<(u32, f32, f32)>,
    /// The right button was down already.
    held: bool,
    sway: Sway,
    /// Seconds since something left the hand, and how strong it was.
    kick: Option<(f32, f32)>,
    /// Where the hand is in its gesture: aside, and turned.
    hand: (Vec3, Vec3),
    /// How far the signs have left the pages for the ring, `spell_wheel.rs`.
    lifted: f32,
}

#[derive(PartialEq, Debug)]
enum Does {
    Nothing,
    Turns,
    /// So strong, 1 to 2.
    Casts(f32),
}

impl Book {
    /// What one asks of it by the two buttons: `tapped` in this picture, `down` still, and the other one.
    fn asked(&mut self, tapped: bool, down: bool, other: bool, dt: f32) -> Does {
        let turns = !std::mem::replace(&mut self.held, other) && other;
        self.turned = (self.turned + dt / TURNS).min(1.0);
        self.rests = (self.rests - dt).max(0.0);
        if turns && self.turned >= 1.0 && self.leaves.is_none() {
            (self.page, self.turned, self.grows) = ((self.page + 1) % SPELLS.len(), 0.0, None);
            return Does::Turns;
        }
        if self.turned < 1.0 || self.rests > 0.0 || self.leaves.is_some() {
            return Does::Nothing;
        }
        if tapped && self.grows.is_none() {
            self.grows = Some(0.0);
        }
        let Some(t) = self.grows else { return Does::Nothing };
        if down {
            self.grows = Some(t + dt);
            return Does::Nothing;
        }
        (self.grows, self.rests) = (None, RESTS);
        Does::Casts(1.0 + (t / GROWS).min(1.0))
    }

    /// How full the sign on its page is.
    fn full(&self) -> f32 {
        (1.0 - self.rests / RESTS).min((self.turned * 2.0 - 1.0).clamp(0.0, 1.0)).min(1.0 - self.lifted)
    }
}

/// What its pages are drawn with, and the light the sign throws on them now.
#[derive(Component)]
struct Paper(Handle<Painted>, LinearRgba);

/// What the pages shine of themselves, and how much of the colour of a full sign falls on them.
const PAGES: LinearRgba = LinearRgba::rgb(0.10, 0.095, 0.085);
const CATCHES: f32 = 0.09;

/// The leaf that turns, and the sign of one spell on the page.
#[derive(Component)]
struct Leaf;
#[derive(Component)]
struct Sign(usize);

/// The glow in the right hand, and in it that of one spell.
#[derive(Component)]
struct Palm;
#[derive(Component, Clone, Copy)]
struct Gleam(usize);
#[derive(Component)]
struct Splinter(u32);
#[derive(Component)]
struct Breath(u32);
/// Turns about Y, so many radians a second.
#[derive(Component)]
struct Whirls(f32);

pub struct SpellsPlugin;

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Casting>().init_resource::<Wheel>();
        app.add_systems(OnExit(AppState::Playing), |mut wheel: ResMut<Wheel>, mut intent: ResMut<PlayerIntent>| {
            wheel.shut();
            intent.lent = None;
        });
        app.add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<Coming>());
        app.add_systems(OnEnter(AppState::Building), |mut commands: Commands, assets: Res<AssetServer>, area: Res<CurrentArea>, switches: Res<Switches>| {
            if area.def.tiles && switches.on("spells") {
                commands.insert_resource(Coming(assets.load(FILE)));
            }
        });
        app.add_systems(
            Update,
            (
                set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<shots::Kit>).and_then(resource_exists::<Air>).and_then(resource_exists::<Rocks>).and_then(resource_exists::<CurrentArea>)),
                (wield.in_set(super::in_hand::Holds), turn, chill).chain().after(CameraSystems).after(super::in_hand::Shows).before(shots::Flies).in_set(crate::state::Playing),
                // Whoever is seen from outside holds the book elsewhere.
                lay_ring.after(turn).after(super::gloves::Wears).in_set(crate::state::Playing),
            ),
        );
    }
}

#[derive(Resource)]
struct Coming(Handle<Gltf>);

/// On its desk as soon as the laboratory and its own file are there.
fn set_up(
    mut commands: Commands,
    (coming, assets): (Res<Coming>, Res<AssetServer>),
    lab: Query<&Transform, With<Lab>>,
    (area, kit, air, rocks): (Res<CurrentArea>, Res<shots::Kit>, Res<Air>, Res<Rocks>),
    (gltfs, nodes, shapes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    (mut painted, mut looks, mut images): (ResMut<Assets<Painted>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>),
) {
    let Ok(lab) = lab.single() else { return };
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = super::yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    // Its pages shine a little of themselves, ink and all: one reads them in the dark too.
    let paper = gltf.named_materials.get("Book_Paper").and_then(|m| paints.get(&m.id())).cloned().unwrap_or_default();
    if let Some(mut paper) = painted.get_mut(&paper) {
        paper.base.emissive = PAGES;
        paper.base.emissive_exposure_weight = 0.0;
        paper.base.emissive_texture = paper.base.base_color_texture.clone();
    }

    // One looks at it from the hall, and it leans back a little.
    let lies = Transform::from_translation(Vec3::Y * HIGH).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-LEANS));
    let foot = *lab * Transform::from_translation(STANDS);
    let rack = foot * lies;
    let desk = commands
        .spawn(((InArea, Layer::Things), Name::new("Spell_Book_Stand"), Switch::new("spells"), foot, Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::Y * 0.5, Quat::IDENTITY, Collider::cylinder(0.17, 1.0))])))
        .id();
    let book = commands.spawn(((InArea, Layer::Things), Name::new("Spell_Book"), Switch::new("spells"), Carried::new("Spell_Book", 5, Some(rack)), Book { turned: 1.0, ..default() }, Paper(paper, LinearRgba::BLACK), rack, Visibility::default())).id();
    for (name, shape, paint, at) in pieces(gltf, &paints, &nodes, &shapes) {
        let part = (Name::new("Spell_Book_Part"), Mesh3d(shape), MeshMaterial3d(paint));
        match name.as_str() {
            "Spell_Book_Stand" => _ = commands.spawn((part, at, ChildOf(desk))),
            "Spell_Book_Leaf" => _ = commands.spawn((part, at.with_translation(Vec3::Z * LEAF), NotShadowCaster, Leaf, Visibility::Hidden, ChildOf(book))),
            _ => _ = commands.spawn((part, at, NotShadowCaster, ChildOf(book))),
        }
    }

    let palm = commands.spawn(((InArea, Layer::Things), Palm, Name::new("Spell_Book_Palm"), Lit { sort: Sort::Hand, colour: LinearRgba::BLACK, lumens: 0.0 }, Transform::default(), Visibility::Hidden)).id();
    let burning = looks.add(shots::hand_fire(&mut images));
    let ring = commands.spawn(((InArea, Layer::Things), Ring, Name::new("Spell_Wheel"), Transform::default(), Visibility::Hidden)).id();
    let behind = looks.add(StandardMaterial { base_color: Color::srgba(0.035, 0.028, 0.022, 0.72), base_color_texture: Some(images.add(drawn(|p| ((1.0 - p.length()) / 0.22).clamp(0.0, 1.0)))), alpha_mode: AlphaMode::Blend, reflectance: 0.0, cull_mode: None, fog_enabled: false, ..default() });
    for (i, spell) in SPELLS.iter().enumerate() {
        let colour = its(spell);
        let mut sign = glow_paint(&mut images, colour, 1_500.0);
        // Drawn in dark ink, and the ink glows: light alone would be lost on a bright page by day.
        let ink = images.add(inked(spell.sign));
        (sign.emissive_texture, sign.base_color_texture, sign.alpha_mode) = (Some(ink.clone()), Some(ink), AlphaMode::Blend);
        sign.base_color = Color::linear_rgb(colour.red * 0.10, colour.green * 0.10, colour.blue * 0.10);
        let sign_of = sign.clone();
        commands.spawn((Sign(i), Name::new("Spell_Book_Sign"), Mesh3d(kit.sheet.clone()), MeshMaterial3d(looks.add(sign)), on_page(), Visibility::Hidden, NotShadowCaster, ChildOf(book)));
        let (burns, icy) = (spell.what() == Some(What::Fireball), spell.what() == Some(What::IceSpike));
        let gleam = looks.add(glow_paint(&mut images, if burns { LinearRgba::rgb(1.0, 0.62, 0.22) } else { colour }, if burns { 3_500.0 } else if icy { 1_400.0 } else { 700.0 }));
        // Only ice has a breath of its own.
        let breath = if icy { looks.add(StandardMaterial { emissive_texture: Some(images.add(drawn(shots::tongues))), ..glow_paint(&mut images, colour, 700.0) }) } else { gleam.clone() };
        let paints = [gleam, burning.clone(), breath];
        living(&mut commands, palm, Gleam(i), spell, &paints, (&*kit, &*air, &*rocks));

        // The same on a seal of the ring, before its sign; dark behind, or by day it would be lost against the sky.
        let seal = commands.spawn((Seal(i), Name::new("Spell_Wheel_Seal"), Transform::default(), Visibility::Hidden, ChildOf(ring))).id();
        commands.spawn((Mesh3d(kit.sheet.clone()), MeshMaterial3d(behind.clone()), Transform::from_xyz(0.0, 0.0, -0.03).with_scale(Vec3::splat(1.12)), NotShadowCaster, ChildOf(seal)));
        let full = colour * 1_500.0;
        let ink = images.add(spell_wheel::sealed(inked(spell.sign)));
        let own = looks.add(StandardMaterial { emissive: LinearRgba::BLACK, emissive_texture: Some(ink.clone()), base_color_texture: Some(ink), ..sign_of.clone() });
        commands.spawn((Shines(i, own.clone(), full, 0.0), Mesh3d(kit.sheet.clone()), MeshMaterial3d(own), Transform::default(), NotShadowCaster, ChildOf(seal)));
        let before = commands.spawn((Transform::from_xyz(0.0, -0.04, 0.24).with_scale(Vec3::splat(3.5)), Visibility::Inherited, ChildOf(seal))).id();
        living(&mut commands, before, Lives, spell, &paints, (&*kit, &*air, &*rocks));
    }
    let spark = looks.add(glow_paint(&mut images, LinearRgba::rgb(1.0, 0.70, 0.28), 5_000.0));
    let flake = looks.add(StandardMaterial { base_color: Color::srgba(0.86, 0.78, 0.60, 0.8), base_color_texture: Some(images.add(drawn(|p| within(p.length() - 0.7)))), alpha_mode: AlphaMode::Blend, reflectance: 0.0, cull_mode: None, ..default() });
    spell_wheel::motes(&mut commands, ring, &kit.sheet, [spark, flake]);
}

/// What is seen of a spell before it is cast: a flame, splinters of ice, a whirl, stones. `tag` is on all that is shown and hidden.
fn living<T: Component + Copy>(commands: &mut Commands, on: Entity, tag: T, spell: &Spell, [gleam, burning, cold]: &[Handle<StandardMaterial>; 3], (kit, air, rocks): (&shots::Kit, &Air, &Rocks)) {
    commands.spawn((tag, Faces::Round, Mesh3d(kit.sheet.clone()), MeshMaterial3d(gleam.clone()), Transform::from_scale(Vec3::new(0.13, 0.13, 1.0)), Visibility::Hidden, NotShadowCaster, ChildOf(on)));
    // It burns upwards as long as it lies in the hand: the tongues that stream behind a ball in flight, stood on their heads.
    for (seed, size) in [(4, Vec2::new(0.17, -0.30)), (5, Vec2::new(0.12, -0.21))].into_iter().filter(|_| spell.what() == Some(What::Fireball)) {
        let up = Transform::from_xyz(0.0, size.y * -0.28, 0.0).with_scale(size.extend(1.0));
        commands.spawn((tag, Faces::Along, Flickers { seed, size }, Mesh3d(kit.sheet.clone()), MeshMaterial3d(burning.clone()), up, Visibility::Hidden, NotShadowCaster, ChildOf(on)));
    }
    if spell.does == Kind::Rises {
        // Three stones go round each other, heavy and slowly.
        let round = commands.spawn((tag, Whirls(0.9), Transform::default(), Visibility::Hidden, ChildOf(on))).id();
        for (k, size) in [(0u32, 0.062), (1, 0.045), (2, 0.036)] {
            let turn = Quat::from_rotation_y(k as f32 * 2.1);
            let at = Transform::from_translation(turn * Vec3::X * 0.046 + Vec3::Y * (0.014 * k as f32 - 0.014)).with_rotation(Quat::from_euler(EulerRot::YXZ, k as f32 * 1.3, 0.5, k as f32)).with_scale(Vec3::splat(size));
            commands.spawn((Mesh3d(rocks.pebble()), MeshMaterial3d(rocks.paint.clone()), at, NotShadowCaster, ChildOf(round)));
        }
    }
    if spell.does == Kind::Blows {
        for (mesh, paint, round) in [(&air.whirl.0, &air.whirl.1, 5.5), (&air.leaves.0, &air.leaves.1, 3.4)] {
            commands.spawn((tag, Whirls(round), Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), Transform::from_scale(Vec3::splat(1.6)), Visibility::Hidden, NotShadowCaster, ChildOf(on)));
        }
    }
    if spell.what() == Some(What::IceSpike) {
        // Three splinters turn slowly round each other, and their cold sinks from them.
        for k in 0..3 {
            commands.spawn((tag, Splinter(k), Mesh3d(kit.ice.0.clone()), MeshMaterial3d(kit.ice.1.clone()), splinter(k, 0.0), Visibility::Hidden, NotShadowCaster, ChildOf(on)));
            // At its size from the start: it is shown before `chill` has laid it for the first time.
            let (at, size) = breath(k, 0.0);
            commands.spawn((tag, Breath(k), Faces::Along, Mesh3d(kit.sheet.clone()), MeshMaterial3d(cold.clone()), Transform { translation: at, scale: size, ..default() }, Visibility::Hidden, NotShadowCaster, ChildOf(on)));
        }
    }
}

/// The ring over the book, `spell_wheel.rs`: it hangs on the book, wherever that is held, and stands as the eye looks.
#[allow(clippy::type_complexity)]
fn lay_ring(
    (wheel, apart): (Res<Wheel>, Res<super::apart::Apart>),
    (feel, switches): (Res<Feel>, Res<Switches>),
    camera: Single<&Transform, (With<PlayerCamera>, Without<Ring>, Without<Seal>, Without<Mote>)>,
    books: Query<&Transform, (With<Book>, Without<Ring>, Without<Seal>, Without<Mote>)>,
    mut rings: Query<(&mut Transform, &mut Visibility), With<Ring>>,
    mut lives: Query<&mut Visibility, (With<Lives>, Without<Ring>)>,
    mut looks: ResMut<Assets<StandardMaterial>>,
    mut seals: Query<(&Seal, &mut Transform, &mut Visibility), (Without<Ring>, Without<Mote>, Without<Lives>)>,
    mut signs: Query<&mut Shines>,
    mut specks: Query<(&Mote, &mut Transform, &mut Visibility), (Without<Ring>, Without<Seal>, Without<Lives>)>,
    mut was: Local<bool>,
) {
    let (Some(book), Ok((mut at, mut seen))) = (books.iter().next(), rings.single_mut()) else { return };
    let shows = wheel.seen();
    if shows != std::mem::replace(&mut *was, shows) {
        let to = if shows { Visibility::Inherited } else { Visibility::Hidden };
        seen.set_if_neq(to);
        lives.iter_mut().for_each(|mut one| _ = one.set_if_neq(to));
    }
    if !shows {
        return;
    }
    *at = hangs(book, &camera, apart.near());
    // Where the book is from it, and its sign: under the ring, or nearer to the body than that.
    let back = at.rotation.inverse();
    let page = Transform { translation: back * (book.translation - at.translation), rotation: back * book.rotation, scale: Vec3::ONE } * on_page();
    let (palm, eye) = (PALM + apart.palm() - HELD, -HELD);
    spell_wheel::lay(&wheel, pages(&switches), (page, palm, eye, feel.get("spells.wheel_size", 1.0)), &mut looks, &mut seals, &mut signs, &mut specks);
}

/// Where the ring hangs: on the book. Before a wall the book is drawn in (`apart.rs`), and with it the ring would stand round one's head: so
/// it stays where the book was for the eye, and `spell_wheel::nearer` keeps it out of the wall.
fn hangs(book: &Transform, camera: &Transform, drawn_in: f32) -> Transform {
    let k = (drawn_in * 4.0).min(1.0);
    let (at, turn) = (book.translation, book.rotation * turn_of().inverse());
    Transform { translation: at.lerp(camera.transform_point(HELD), k), rotation: turn.slerp(camera.rotation, k), scale: Vec3::ONE }
}

/// No ring any more, at once: the signs are on their pages, and the hand turns the view again.
fn put_back(book: &mut Book, wheel: &mut Wheel, intent: &mut PlayerIntent) {
    book.lifted = 0.0;
    if wheel.seen() {
        wheel.shut();
        intent.lent = None;
    }
}

/// How many spells there are to choose from.
fn pages(switches: &Switches) -> usize {
    if switches.on("earth_spell") { SPELLS.len() } else { EARTH }
}

/// The colour of a spell is that of what it lets fly.
fn its(spell: &Spell) -> LinearRgba {
    match spell.does {
        Kind::Flies(what) => SHOTS.iter().find(|s| s.what == what).map_or(WIND, |s| s.look.halo.0),
        Kind::Blows => WIND,
        Kind::Rises => OCHRE,
    }
}

/// How far each half lies back from the spine, and where the leaf turns.
const OPENS: f32 = 0.14;
const LEAF: f32 = 0.016;

fn half(side: f32) -> Transform {
    Transform::from_rotation(Quat::from_rotation_y(-side * OPENS))
}

fn on_page() -> Transform {
    half(1.0) * Transform::from_xyz(0.086, 0.0, LEAF + 0.003).with_scale(Vec3::new(0.125, 0.125, 1.0))
}

/// Which way it has to leave to get there, falling as it does.
fn way(from: Vec3, to: Vec3, speed: f32, falls: f32) -> Vec3 {
    let to = to - from;
    let t = to.length().min(AIMS / 2.0) / speed.max(1.0);
    to + Vec3::Y * 0.5 * falls * t * t * (to.length() / (speed * t).max(0.1))
}

fn wield(
    mut commands: Commands,
    (time, kit, feel, switches): (Res<Time>, Res<shots::Kit>, Res<Feel>, Res<Switches>),
    (mut intent, mut wheel, apart): (ResMut<PlayerIntent>, ResMut<Wheel>, Res<super::apart::Apart>),
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    mut books: Query<(&mut Carried, &mut Book, &mut Transform), Without<PlayerCamera>>,
    mut palm: Query<(&mut Transform, &mut Visibility, &mut Lit), (With<Palm>, Without<Book>, Without<PlayerCamera>)>,
    (mut ui, mut gusts, mut quakes, mut casting): (MessageWriter<ToUi>, MessageWriter<Gust>, MessageWriter<Quake>, ResMut<Casting>),
) {
    let (me, motion, mode) = *player;
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    for (mut carried, mut book, mut at) in &mut books {
        let held = carried.place == Place::Hand && matches!(mode, MoveMode::Walk | MoveMode::Fly);
        let ready = held && carried.draw.ready();
        for (_, mut seen, _) in &mut palm {
            seen.set_if_neq(if ready { Visibility::Inherited } else { Visibility::Hidden });
        }
        if !held {
            (book.grows, book.leaves, book.kick, book.hand) = (None, None, None, default());
            palm.iter_mut().for_each(|(_, _, mut lit)| lit.lumens = 0.0);
            put_back(&mut book, &mut wheel, &mut intent);
            continue;
        }
        let pace = if motion.ground.is_some() { motion.vel.with_y(0.0).length() } else { 0.0 };
        book.sway.step(&Heft { lags: 1.6, ..SWORD }, Vec2::new(intent.yaw, intent.pitch), pace, dt);
        let mut pose = book.sway.put_on(rests());
        // It floats.
        pose.at.y += 0.007 * (t * 1.7).sin();
        pose.turn *= Quat::from_rotation_z(0.018 * (t * 1.1).sin());
        if ready {
            carried.pose = rests();
        }
        // What grows in the hand shakes it, more and more; and what leaves it throws both back.
        let grown = (book.grows.unwrap_or(0.0) / GROWS).min(1.0);
        let shiver = Vec3::new((t * 67.0).sin(), (t * 83.0 + 1.0).sin(), 0.0) * 0.0022 * grown * grown;
        let back = book.kick.map_or(0.0, |(gone, much)| kicked(gone) * much) * feel.get("spells.kick", 1.0);
        book.kick = book.kick.map(|(gone, much)| (gone + dt, much)).filter(|k| k.0 < 0.5);
        pose.at += Vec3::new(-0.010, -0.012, 0.030) * back + shiver;
        pose.turn = Quat::from_rotation_x(0.10 * back) * pose.turn;
        let pose = carried.draw.put_on(pose);
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };

        // The hand gathers while it grows, and throws, pushes or lifts what it lets go.
        let spell = &SPELLS[book.page];
        let to = gesture(spell.does, grown, book.kick);
        let (k, much) = (1.0 - (-45.0 * dt).exp(), feel.get("spells.hand", 1.0));
        let was = book.hand;
        book.hand = (was.0.lerp(to.0, k), was.1.lerp(to.1, k));
        let (aside, turned) = (book.hand.0 * much + shiver, book.hand.1 * much);
        casting.0 = Transform::from_translation(aside).with_rotation(Quat::from_scaled_axis(turned));
        // Ice hangs down from this point as far as the palm: while it is small the point is lower, so that its foot stays in the hand.
        let sinks = if spell.what() == Some(What::IceSpike) { ICE_FOOT * (1.0 - book.full().max(0.15)) } else { 0.0 };
        // Before a wall it comes back with the hand it lies in.
        let from = camera.transform_point(PALM + apart.palm() + aside - Vec3::Y * sinks);
        for (mut palm, _, mut lit) in &mut palm {
            palm.translation = from;
            // Faint while it waits, and it swells with what it is to become.
            palm.scale = Vec3::splat((0.45 + if spell.what() == Some(What::Fireball) { 0.60 } else { 1.1 } * grown + 0.04 * (t * 9.0).sin()) * book.full().max(0.15));
            (lit.colour, lit.lumens) = (its(spell), (3_000.0 + 40_000.0 * grown * grown) * book.full());
        }
        if !ready {
            continue;
        }
        let spins = switches.on("spell_wheel");
        if spins {
            // Nothing is chosen while something grows in the hand or still leaves it.
            let free = book.grows.is_none() && book.leaves.is_none();
            let asked = Asked { down: intent.second && (free || wheel.busy()), pixels: intent.hand.x, notches: -intent.notches, each: feel.get("spells.wheel_turn", spell_wheel::PIXELS) };
            let came = wheel.step(asked, book.page, pages(&switches), dt);
            if wheel.busy() {
                let filter = met_by_blows(me);
                let free = space.cast_ray(camera.translation, camera.forward(), 2.0, true, &filter).map_or(2.0, |h| h.distance);
                wheel.near = if came.opened { spell_wheel::room(free) } else { wheel.near + (spell_wheel::room(free) - wheel.near) * (1.0 - (-18.0 * dt).exp()) };
            }
            if came.opened {
                ui.write(happens(&camera, "wheel_rises", at.translation, 0.6, 5.0));
            }
            if let Some(front) = came.passes {
                ui.write(happens(&camera, SPELLS[front].note, at.translation, 0.6, 5.0));
            }
            if let Some(page) = came.chosen {
                ui.write(happens(&camera, "wheel_taken", at.translation, 0.6, 5.0));
                book.page = page;
            }
            book.lifted = wheel.open();
            let lent = wheel.busy().then(|| feel.get("spells.wheel_view", 0.12));
            if intent.lent != lent {
                intent.lent = lent;
            }
        } else {
            // Switched off while it was open.
            put_back(&mut book, &mut wheel, &mut intent);
        }
        // As soon as one is chosen it can be cast, also while the seals still go back.
        let click = !wheel.busy();
        match book.asked(intent.use_hand && click, intent.using && click, intent.second && !spins, dt) {
            Does::Turns => {
                if book.page == EARTH && !switches.on("earth_spell") {
                    book.page = 0;
                }
                ui.write(happens(&camera, "page_turns", at.translation, 0.6, 5.0));
            }
            Does::Casts(much) => book.leaves = Some((spell.many, much, 0.0)),
            Does::Nothing => {}
        }
        let Some((left, much, next)) = book.leaves else { continue };
        if next > dt {
            book.leaves = Some((left, much, next - dt));
            continue;
        }
        book.leaves = (left > 1).then_some((left - 1, much, spell.apart));
        // Three splinters are three small ones.
        book.kick = Some((0.0, much / (spell.many as f32).sqrt()));
        if spell.does == Kind::Rises {
            quakes.write(Quake { feet: motion.feet(), eye: camera.translation, look: camera.forward(), much });
            continue;
        }
        let filter = met_by_blows(me);
        let look = camera.forward();
        let far = space.cast_ray(camera.translation, look, AIMS, true, &filter).map_or(AIMS, |h| h.distance);
        let Some(shot) = SHOTS.iter().find(|s| Some(s.what) == spell.what()) else {
            gusts.write(Gust { at: from, way: Dir3::new(camera.translation + look * far.min(8.0) - from).unwrap_or(look), much });
            ui.write(happens(&camera, "gust_cast", from, 0.5 * much, 12.0));
            continue;
        };
        // Those after the first go a little to one side and the other.
        let nth = spell.many - left;
        let aside = camera.right() * [0.0, 0.022, -0.022][nth as usize % 3];
        let to = way(from, camera.translation + look * far, feel.get(shot.speed.1, shot.speed.0), FALLS * shot.falls);
        if let Ok(way) = Dir3::new(to.normalize_or_zero() + aside) {
            kit.throw(&mut commands, &feel, shot.what, from, way, filter, much);
        }
        ui.write(happens(&camera, if shot.what == What::Fireball { "fire_cast" } else { "ice_cast" }, from, 0.5 * much, 14.0));
    }
}

/// Where one of the three splinters of ice in the palm is at this time: none is as long as the next, and each leans outwards.
fn splinter(k: u32, t: f32) -> Transform {
    let turn = t * 0.9 + k as f32 / 3.0 * std::f32::consts::TAU;
    let long = [0.23, 0.17, 0.20][k as usize % 3];
    Transform::from_xyz(turn.cos() * 0.045, 0.012 * (t * 1.6 + k as f32 * 2.1).sin(), turn.sin() * 0.045)
        .with_rotation(Quat::from_rotation_y(-turn) * Quat::from_rotation_z(-0.22) * Quat::from_rotation_y(t * 0.7))
        .with_scale(Vec3::new(0.021, long, 0.021))
}

/// A wisp of cold: it leaves the ice, sinks and widens, and is gone.
fn breath(k: u32, t: f32) -> (Vec3, Vec3) {
    let gone = (t * 0.42 + k as f32 / 3.0).fract();
    let much = (gone * std::f32::consts::PI).sin();
    (Vec3::new([-0.03, 0.035, 0.0][k as usize % 3], -0.05 - 0.13 * gone, 0.0), Vec3::new((0.09 + 0.08 * gone) * much, 0.17 * much, 1.0))
}

/// `face` turns the wisps to the eye; here they only move.
#[allow(clippy::type_complexity)]
fn chill(time: Res<Time>, mut ice: Query<(&Splinter, &mut Transform, &Visibility), Without<Breath>>, mut cold: Query<(&Breath, &mut Transform, &Visibility), Without<Splinter>>, mut wind: Query<(&Whirls, &mut Transform, &Visibility), (Without<Splinter>, Without<Breath>)>) {
    for (one, mut at, _) in wind.iter_mut().filter(|(.., seen)| **seen != Visibility::Hidden) {
        at.rotate_y(-one.0 * time.delta_secs());
    }
    let t = time.elapsed_secs_wrapped();
    for (one, mut at, _) in ice.iter_mut().filter(|(.., seen)| **seen != Visibility::Hidden) {
        *at = splinter(one.0, t);
    }
    for (one, mut at, _) in cold.iter_mut().filter(|(.., seen)| **seen != Visibility::Hidden) {
        (at.translation, at.scale) = breath(one.0, t);
    }
}

/// How far hand and book are thrown back so long after a spell has left, 0 to 1: at once, and slowly home again.
fn kicked(t: f32) -> f32 {
    const BACK: f32 = 0.045;
    if t < BACK { t / BACK } else { (1.0 - (t - BACK) / 0.42).max(0.0).powi(2) }
}

/// What the hand does for a spell, as the eye sees it: how far from where it rests, and round which axis by how much. `grown`: how far
/// what is in it has grown; `gone`: seconds since it left, and how strong it was. Fire is thrown from a palm that opens forward, ice
/// flicked from the fingers, the wind pushed away across the view, and the earth pressed down and pulled up.
fn gesture(does: Kind, grown: f32, gone: Option<(f32, f32)>) -> (Vec3, Vec3) {
    let v = Vec3::new;
    let (gathers, lets_go) = match does {
        Kind::Flies(What::IceSpike) => ((v(0.012, 0.010, 0.030), v(0.16, 0.0, 0.0)), (v(-0.010, 0.030, -0.050), v(-0.10, 0.05, 0.0))),
        Kind::Flies(_) => ((v(0.010, 0.012, 0.045), v(-0.10, 0.0, 0.0)), (v(-0.018, 0.024, -0.080), v(0.32, 0.06, 0.0))),
        Kind::Blows => ((v(0.045, 0.004, 0.035), v(0.0, -0.18, 0.0)), (v(-0.060, 0.020, -0.065), v(0.24, 0.26, 0.0))),
        Kind::Rises => ((v(0.0, -0.040, -0.010), v(-0.14, 0.0, 0.0)), (v(0.0, 0.075, -0.015), v(0.22, 0.0, 0.0))),
    };
    // A strong one is thrown a little further, not twice as far.
    let k = gone.map_or(0.0, |(t, much)| goes(t) * (0.75 + 0.25 * much).min(1.25));
    (gathers.0 * grown + lets_go.0 * k, gathers.1 * grown + lets_go.1 * k)
}

/// So long after it has let go: out quickly, there for a moment, and slowly home.
fn goes(t: f32) -> f32 {
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    if t < 0.06 { ease(t / 0.06) } else { 1.0 - ease(((t - 0.14) / 0.36).clamp(0.0, 1.0)) }
}

/// How it is held: its pages look up at the eye, and a little to the middle.
fn rests() -> Pose {
    Pose { at: HELD, turn: turn_of() }
}

pub(super) fn turn_of() -> Quat {
    Quat::from_rotation_y(0.30) * Quat::from_rotation_x(-0.62)
}

/// The leaf goes over, and only the sign of the open page is seen: full, or filling again.
#[allow(clippy::type_complexity)]
fn turn(
    mut books: Query<(&Book, &mut Paper)>,
    mut painted: ResMut<Assets<Painted>>,
    mut leaves: Query<(&mut Transform, &mut Visibility), (With<Leaf>, Without<Sign>)>,
    mut signs: Query<(&Sign, &mut Transform, &mut Visibility), Without<Leaf>>,
    mut gleams: Query<(&Gleam, &mut Visibility), (Without<Sign>, Without<Leaf>)>,
) {
    let Some((book, mut paper)) = books.iter_mut().next() else { return };
    // As the sign fills the page takes on its light; paint is not touched while nothing changes.
    let catches = its(&SPELLS[book.page]) * (CATCHES * book.full() * (1.0 + 2.0 * book.grows.unwrap_or(0.0).min(GROWS)));
    if (catches.to_vec3() - paper.1.to_vec3()).abs().max_element() > 0.004
        && let Some(mut paint) = painted.get_mut(&paper.0)
    {
        paint.base.emissive = PAGES + catches;
        paper.1 = catches;
    }
    for (mut at, mut seen) in &mut leaves {
        seen.set_if_neq(if book.turned < 1.0 { Visibility::Inherited } else { Visibility::Hidden });
        let k = book.turned * book.turned * (3.0 - 2.0 * book.turned);
        let to = Quat::from_rotation_y(-OPENS - k * (std::f32::consts::PI - 2.0 * OPENS));
        // The air bends it while it goes over: its bow is in the mesh, and is drawn flat or full.
        let bends = (k * std::f32::consts::PI).sin().max(0.04);
        if at.rotation != to {
            (at.rotation, at.scale.z) = (to, bends);
        }
    }
    let full = book.full();
    for (sign, mut at, mut seen) in &mut signs {
        seen.set_if_neq(if sign.0 == book.page && full > 0.05 { Visibility::Inherited } else { Visibility::Hidden });
        let to = on_page().scale * Vec3::new(full.sqrt(), full.sqrt(), 1.0);
        if sign.0 == book.page && full > 0.05 && at.scale != to {
            at.scale = to;
        }
    }
    for (gleam, mut seen) in &mut gleams {
        seen.set_if_neq(if gleam.0 == book.page { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn open() -> Book {
        Book { turned: 1.0, ..default() }
    }

    #[test]
    fn a_click_casts_at_once_and_a_held_one_is_stronger_but_not_for_ever() {
        let mut book = open();
        assert_eq!(book.asked(true, false, false, DT), Does::Casts(1.0), "down and up within one picture");
        assert_eq!(book.asked(true, false, false, DT), Does::Nothing, "the page is empty");
        let held = |seconds: f32| {
            let mut book = open();
            assert_eq!(book.asked(true, true, false, DT), Does::Nothing);
            (0..(seconds / DT) as u32).for_each(|_| assert_eq!(book.asked(false, true, false, DT), Does::Nothing));
            book.asked(false, false, false, DT)
        };
        let (Does::Casts(half), Does::Casts(long)) = (held(0.5), held(5.0)) else { panic!("nothing left the hand") };
        assert!((1.4..1.6).contains(&half) && long == 2.0, "{half} {long}");
    }

    #[test]
    fn hand_and_book_are_thrown_back_and_come_home() {
        assert_eq!((kicked(0.0), kicked(0.5)), (0.0, 0.0));
        assert!(kicked(0.045) > 0.95 && (0.1..0.5).contains(&kicked(0.2)));
    }

    /// The hand comes back to where it rests, never leaves the view, and does something else for each spell.
    #[test]
    fn every_spell_has_a_gesture_of_its_own() {
        for spell in &SPELLS {
            assert_eq!(gesture(spell.does, 0.0, None), (Vec3::ZERO, Vec3::ZERO));
            assert!(gesture(spell.does, 0.0, Some((0.5, 2.0))).0.length() < 1e-4);
            let far = gesture(spell.does, 0.0, Some((0.10, 1.0)));
            assert!(far.0.length() > 0.045, "one has to see it");
            for (grown, much) in [(0.0, 1.0), (1.0, 2.0)] {
                for i in 0..50 {
                    let (at, turned) = gesture(spell.does, grown, Some((i as f32 * 0.01, much)));
                    assert!(at.length() < 0.13 && turned.length() < 0.5, "{at} {turned}");
                }
            }
        }
        let way = |i: usize| gesture(SPELLS[i].does, 0.0, Some((0.10, 1.0))).0;
        assert!(way(0).z < -0.06 && way(2).x < -0.04 && way(EARTH).y > 0.06);
    }

    #[test]
    fn nothing_is_drawn_beside_a_sign() {
        // The arms of the wind do run out to the ring.
        for spell in SPELLS.iter().filter(|s| s.does != Kind::Blows) {
            for k in 0..400 {
                let y = k as f32 / 200.0 - 1.0;
                for x in [-0.6, 0.6] {
                    assert!(Vec2::new(x, y).length() > 0.8 || (spell.sign)(Vec2::new(x, y)) == 0.0, "{:?} at {x} {y}", spell.what());
                }
            }
        }
    }

    #[test]
    fn the_splinters_keep_clear_of_each_other_and_the_cold_sinks() {
        for t in (0..200).map(|i| i as f32 * 0.1) {
            let at = [0, 1, 2].map(|k| splinter(k, t).translation);
            assert!(at[0].distance(at[1]) > 0.05 && at[1].distance(at[2]) > 0.05 && at[0].distance(at[2]) > 0.05);
            assert!((0..3).all(|k| breath(k, t).0.y < 0.0 && breath(k, t).1.min_element() >= 0.0));
        }
    }

    #[test]
    fn the_other_button_turns_one_page_however_long_it_is_down() {
        let mut book = open();
        assert_eq!(book.asked(false, false, true, DT), Does::Turns);
        (0..100).for_each(|_| assert_eq!(book.asked(false, false, true, DT), Does::Nothing));
        assert_eq!((book.page, book.full()), (1, 1.0));
        book.asked(false, false, false, DT);
        assert_eq!(book.asked(false, false, true, DT), Does::Turns);
        assert_eq!((book.page, book.asked(true, false, true, DT)), (2, Does::Nothing), "nothing is cast from a page that turns");
    }

    #[test]
    fn what_falls_comes_down_where_one_looks() {
        let shot = SHOTS.iter().find(|s| s.what == What::Fireball).unwrap();
        for to in [Vec3::new(6.0, -1.0, 0.0), Vec3::new(18.0, 0.5, 6.0), Vec3::new(-24.0, 3.0, 0.0)] {
            let (mut at, g) = (Vec3::ZERO, FALLS * shot.falls);
            let mut vel = way(at, to, shot.speed.0, g).normalize() * shot.speed.0;
            let mut near = f32::MAX;
            for _ in 0..600 {
                vel.y -= g / 240.0;
                at += vel / 240.0;
                near = near.min(at.distance(to));
            }
            assert!(near < 0.5, "{near} m beside {to}");
        }
    }

    #[test]
    fn each_sign_is_there_and_another_one() {
        let dots = |sign: fn(Vec2) -> f32| (0..1024).map(|i| sign(Vec2::new((i % 32) as f32, (i / 32) as f32) / 15.5 - 1.0)).collect::<Vec<_>>();
        let all: Vec<_> = SPELLS.iter().map(|s| dots(s.sign)).collect();
        for one in &all {
            let part = one.iter().sum::<f32>() / 1024.0;
            assert!((0.12..0.6).contains(&part), "{part}");
        }
        for [a, b] in [[0, 1], [1, 2], [0, 2], [0, 3], [1, 3], [2, 3]] {
            assert!(all[a].iter().zip(&all[b]).filter(|(a, b)| (**a - **b).abs() > 0.5).count() > 60, "{a} looks like {b}");
        }
    }

    #[test]
    fn a_dark_line_runs_round_each_sign() {
        for spell in &SPELLS {
            let dots = inked(spell.sign).data.unwrap();
            let dark = dots.chunks(4).filter(|d| d[0] < 20 && d[3] > 200).count();
            assert!(dots.chunks(4).all(|d| d[3] >= d[0]) && (400..8000).contains(&dark), "{dark}");
        }
    }

    #[test]
    fn its_pages_look_at_the_eye() {
        assert!((turn_of() * Vec3::Z).dot(-HELD.normalize()) > 0.85);
    }

    #[test]
    fn its_file_has_the_parts_that_are_looked_for() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/things/spell-book.glb")).unwrap();
        let names = String::from_utf8_lossy(&file[..file.len().min(8192)]).into_owned();
        for part in ["\"Spell_Book\"", "\"Spell_Book_Leaf\"", "\"Spell_Book_Stand\"", "\"Book_Paper\""] {
            assert!(names.contains(part), "{part} is not in {FILE}");
        }
    }

    /// Switched off, or the book put away, with the ring open: nothing of it may stay, or one could neither cast nor turn.
    #[test]
    fn put_back_the_ring_leaves_nothing_behind() {
        let (mut book, mut wheel, mut intent) = (Book::default(), Wheel::default(), PlayerIntent::default());
        wheel.step(Asked { down: true, each: 100.0, ..default() }, 1, 4, 0.1);
        (book.lifted, intent.lent) = (wheel.open(), Some(1.0));
        assert!(wheel.busy() && book.lifted > 0.0);
        put_back(&mut book, &mut wheel, &mut intent);
        assert!(!wheel.busy() && !wheel.seen() && book.lifted == 0.0 && intent.lent.is_none());
    }

    /// Before a wall one chooses as anywhere: the ring stays before the eye while the book goes to the body; and in the open it hangs on the book.
    #[test]
    fn the_ring_stays_where_it_is_seen() {
        let camera = Transform::from_xyz(3.0, 2.0, 1.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.7, -0.5, 0.0));
        let held = Transform { translation: camera.transform_point(HELD), rotation: camera.rotation * turn_of(), scale: Vec3::ONE };
        let close = Transform { translation: camera.transform_point(Vec3::new(-0.16, -0.32, -0.15)), ..held };
        let sways = Transform { translation: held.translation + Vec3::X * 0.02, ..held };
        assert!(hangs(&close, &camera, 1.0).translation.distance(held.translation) < 1e-4);
        assert_eq!(hangs(&sways, &camera, 0.0).translation, sways.translation);
        for book in [held, close] {
            assert!(hangs(&book, &camera, 1.0).rotation.angle_between(camera.rotation) < 1e-3);
        }
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(wield).initialize(&mut world);
        _ = IntoSystem::into_system(turn).initialize(&mut world);
        _ = IntoSystem::into_system(set_up).initialize(&mut world);
        _ = IntoSystem::into_system(lay_ring).initialize(&mut world);
    }
}
