//! The spell book (the owner's note 136): heavy and old, it lies on a stand of its own in the laboratory and is taken with G like all
//! that one holds (`in_hand.rs`). In use it floats open over the left hand; the right one casts. The right mouse button turns to the next
//! spell, whose sign glows on the page and in the palm; the left one casts it, and held down for a moment it grows. What flies is a line
//! of `SHOTS` (`shots.rs`); here is the book, which spells are in it, and how they leave the hand.
//!
//! Built of plain pieces until its model is there.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::hearing::{happens, heard};
use super::in_hand::{Carried, Place, dark_wood, paint};
use super::lab::Lab;
use super::layers::Layer;
use super::painted::{Kind, Painted};
use super::shots::{self, FALLS, Faces, Flickers, Lit, SHOTS, Sort, What, fire_paint, glow_paint};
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
/// Over the left hand: left of the eye, below it and before it.
pub(super) const HELD: Vec3 = Vec3::new(-0.26, -0.225, -0.60);
/// The palm of the right one.
const PALM: Vec3 = Vec3::new(0.24, -0.20, -0.50);
/// Seconds to grow to its strongest, for the page to fill again, and to turn it.
const GROWS: f32 = 1.0;
const RESTS: f32 = 0.6;
const TURNS: f32 = 0.38;
/// Metres to which one aims.
const AIMS: f32 = 60.0;

struct Spell {
    what: What,
    /// How many leave the hand, one after the other, and seconds between them.
    many: u32,
    apart: f32,
    /// Its sign: how bright at a place on the page, both from -1 to 1, up being 1.
    sign: fn(Vec2) -> f32,
}

const SPELLS: [Spell; 2] = [Spell { what: What::Fireball, many: 1, apart: 0.0, sign: flame }, Spell { what: What::IceSpike, many: 3, apart: 0.10, sign: shards }];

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

fn ring(p: Vec2) -> f32 {
    within((p.length() - 0.90).abs() - 0.03)
}

fn drawn(sign: fn(Vec2) -> f32) -> Image {
    const SIZE: u32 = 128;
    let at = |i: u32| (i as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
    let dots = (0..SIZE * SIZE)
        .flat_map(|i| {
            let much = (sign(Vec2::new(at(i % SIZE), -at(i / SIZE))) * 255.0).round() as u8;
            [much, much, much, 255]
        })
        .collect();
    Image::new(Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 }, TextureDimension::D2, dots, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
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
        (1.0 - self.rests / RESTS).min((self.turned * 2.0 - 1.0).clamp(0.0, 1.0))
    }
}

/// The leaf that turns, and the sign of one spell on the page.
#[derive(Component)]
struct Leaf;
#[derive(Component)]
struct Sign(usize);

/// The glow in the right hand, and in it that of one spell.
#[derive(Component)]
struct Palm;
#[derive(Component)]
struct Gleam(usize);

pub struct SpellsPlugin;

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                set_up.run_if(resource_exists::<shots::Kit>.and_then(resource_exists::<CurrentArea>)),
                (wield, turn).chain().after(CameraSystems).after(super::in_hand::Shows).before(shots::Flies).run_if(in_state(AppState::Playing)),
            ),
        );
    }
}

/// On its stand as soon as the laboratory is there.
fn set_up(
    mut commands: Commands,
    there: Query<(), With<Book>>,
    lab: Query<&Transform, With<Lab>>,
    (area, switches, kit): (Res<CurrentArea>, Res<Switches>, Res<shots::Kit>),
    (mut meshes, mut painted, mut looks, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<Painted>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>),
) {
    let Ok(lab) = lab.single() else { return };
    if !there.is_empty() || !switches.on("spells") {
        return;
    }
    // One looks at it from the hall, and it leans back a little.
    let lies = Transform::from_translation(Vec3::Y * HIGH).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.85));
    let foot = *lab * Transform::from_translation(STANDS);

    let mut look = |kind, colour, rough, metal| painted.add(paint(&area, kind, colour, rough, metal));
    let leather = look(Kind::Plain, [0.065, 0.022, 0.018], 0.62, 0.0);
    // Its pages shine a little of themselves: one reads them in the dark too, and in the laboratory no lamp reaches them.
    let mut pages = paint(&area, Kind::Plain, [0.56, 0.45, 0.28], 0.95, 0.0);
    (pages.base.emissive, pages.base.emissive_exposure_weight) = (LinearRgba::rgb(0.075, 0.054, 0.030), 0.0);
    let brass = look(Kind::Plain, [0.62, 0.40, 0.13], 0.38, 1.0);
    let paper = painted.add(pages);
    let wood = painted.add(dark_wood(&area));

    let stand = commands
        .spawn(((InArea, Layer::Things), Name::new("Spell_Book_Stand"), Switch::new("spells"), foot, Visibility::default(), RigidBody::Static, Collider::compound(vec![(Vec3::Y * 0.5, Quat::IDENTITY, Collider::cylinder(0.17, 1.0))])))
        .id();
    let rest = Transform::from_translation(lies.translation + lies.rotation * Vec3::new(0.0, 0.0, -0.034)).with_rotation(lies.rotation);
    for (shape, at) in [
        (Mesh::from(Cylinder::new(0.20, 0.05)), Transform::from_xyz(0.0, 0.025, 0.0)),
        (Cylinder::new(0.05, 1.02).into(), Transform::from_xyz(0.0, 0.53, 0.0)),
        (Cuboid::new(0.42, 0.30, 0.024).into(), rest),
    ] {
        commands.spawn((Name::new("Spell_Book_Part"), Mesh3d(meshes.add(shape)), MeshMaterial3d(wood.clone()), at, ChildOf(stand)));
    }

    let rack = foot * lies;
    let book = commands.spawn(((InArea, Layer::Things), Name::new("Spell_Book"), Switch::new("spells"), Carried::new("Spell_Book", 5, Some(rack)), Book { turned: 1.0, ..default() }, rack, Visibility::default())).id();
    let mut part = |shape: Mesh, look: &Handle<Painted>, at: Transform| commands.spawn((Name::new("Spell_Book_Part"), Mesh3d(meshes.add(shape)), MeshMaterial3d(look.clone()), at, NotShadowCaster, ChildOf(book))).id();
    let [covers, pages, corners] = bound();
    part(covers, &leather, Transform::IDENTITY);
    part(pages, &paper, Transform::IDENTITY);
    part(corners, &brass, Transform::IDENTITY);
    let leaf = part(Mesh::from(Cuboid::new(0.158, 0.226, 0.0015)).translated_by(Vec3::X * 0.081), &paper, Transform::from_xyz(0.0, 0.0, LEAF));
    commands.entity(leaf).insert((Leaf, Visibility::Hidden));

    let palm = commands.spawn(((InArea, Layer::Things), Palm, Name::new("Spell_Book_Palm"), Lit { sort: Sort::Hand, colour: LinearRgba::BLACK, lumens: 0.0 }, Transform::default(), Visibility::Hidden)).id();
    for (i, spell) in SPELLS.iter().enumerate() {
        let colour = its(spell);
        let mut sign = glow_paint(&mut images, colour, 1_500.0);
        sign.emissive_texture = Some(images.add(drawn(spell.sign)));
        commands.spawn((Sign(i), Name::new("Spell_Book_Sign"), Mesh3d(kit.sheet.clone()), MeshMaterial3d(looks.add(sign)), on_page(), Visibility::Hidden, NotShadowCaster, ChildOf(book)));
        let burns = spell.what == What::Fireball;
        let gleam = looks.add(if burns { fire_paint(&mut images, 14_000.0) } else { glow_paint(&mut images, colour, 9_000.0) });
        let mut in_palm = commands.spawn((Gleam(i), Faces::Round, Mesh3d(kit.sheet.clone()), MeshMaterial3d(gleam), Transform::from_scale(Vec3::new(0.13, 0.13, 1.0)), Visibility::Hidden, NotShadowCaster, ChildOf(palm)));
        if burns {
            in_palm.insert(Flickers { seed: 4, size: Vec2::splat(0.20) });
        }
    }
}

/// The colour of a spell is that of what it lets fly.
fn its(spell: &Spell) -> LinearRgba {
    SHOTS.iter().find(|s| s.what == spell.what).map_or(LinearRgba::WHITE, |s| s.look.halo.0)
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

/// Open, with its pages towards +Z and up being +Y: the covers and the spine, the pages, the corners.
fn bound() -> [Mesh; 3] {
    let all = |pieces: Vec<Mesh>| {
        pieces
            .into_iter()
            .reduce(|mut a, b| {
                a.merge(&b).expect("cuboids have the same lines");
                a
            })
            .expect("there is one")
    };
    let of = |shape: Cuboid, at: Vec3, side: f32| Mesh::from(shape).translated_by(at).transformed_by(half(side));
    let covers = [-1.0, 1.0].map(|side| of(Cuboid::new(0.178, 0.252, 0.008), Vec3::new(side * 0.089, 0.0, -0.014), side));
    let spine = Mesh::from(Cuboid::new(0.036, 0.252, 0.012)).translated_by(Vec3::Z * -0.018);
    let pages = [-1.0, 1.0].map(|side| of(Cuboid::new(0.164, 0.232, 0.024), Vec3::new(side * 0.083, 0.0, 0.002), side));
    let corners = [-1.0, 1.0].into_iter().flat_map(|side| [-1.0, 1.0].map(|up| of(Cuboid::new(0.034, 0.034, 0.011), Vec3::new(side * 0.163, up * 0.111, -0.0145), side)));
    [all(covers.into_iter().chain([spine]).collect()), all(pages.into()), all(corners.collect())]
}

/// Which way it has to leave to get there, falling as it does.
fn way(from: Vec3, to: Vec3, speed: f32, falls: f32) -> Vec3 {
    let to = to - from;
    let t = to.length().min(AIMS / 2.0) / speed.max(1.0);
    to + Vec3::Y * 0.5 * falls * t * t * (to.length() / (speed * t).max(0.1))
}

fn wield(
    mut commands: Commands,
    (time, kit, feel): (Res<Time>, Res<shots::Kit>, Res<Feel>),
    intent: Res<PlayerIntent>,
    player: Single<(Entity, &Motion, &MoveMode), With<Player>>,
    camera: Single<&Transform, With<PlayerCamera>>,
    space: SpatialQuery,
    mut books: Query<(&mut Carried, &mut Book, &mut Transform), Without<PlayerCamera>>,
    mut palm: Query<(&mut Transform, &mut Visibility, &mut Lit), (With<Palm>, Without<Book>, Without<PlayerCamera>)>,
    mut ui: MessageWriter<ToUi>,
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
            (book.grows, book.leaves) = (None, None);
            palm.iter_mut().for_each(|(_, _, mut lit)| lit.lumens = 0.0);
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
        let pose = carried.draw.put_on(pose);
        *at = Transform { translation: camera.transform_point(pose.at), rotation: camera.rotation * pose.turn, scale: Vec3::ONE };

        let from = camera.transform_point(PALM);
        let spell = &SPELLS[book.page];
        let grown = (book.grows.unwrap_or(0.0) / GROWS).min(1.0);
        for (mut palm, _, mut lit) in &mut palm {
            palm.translation = from;
            // Faint while it waits, and it swells with what it is to become.
            palm.scale = Vec3::splat((0.45 + 1.1 * grown + 0.04 * (t * 9.0).sin()) * book.full().max(0.15));
            (lit.colour, lit.lumens) = (its(spell), (3_000.0 + 40_000.0 * grown * grown) * book.full());
        }
        if !ready {
            continue;
        }
        match book.asked(intent.use_hand, intent.using, intent.second, dt) {
            Does::Turns => _ = ui.write(happens(&camera, "joint", at.translation, 0.25, 5.0)),
            Does::Casts(much) => book.leaves = Some((spell.many, much, 0.0)),
            Does::Nothing => {}
        }
        let Some((left, much, next)) = book.leaves else { continue };
        if next > dt {
            book.leaves = Some((left, much, next - dt));
            continue;
        }
        book.leaves = (left > 1).then_some((left - 1, much, spell.apart));
        let filter = met_by_blows(me);
        let look = camera.forward();
        let far = space.cast_ray(camera.translation, look, AIMS, true, &filter).map_or(AIMS, |h| h.distance);
        let Some(shot) = SHOTS.iter().find(|s| s.what == spell.what) else { continue };
        // Those after the first go a little to one side and the other.
        let nth = spell.many - left;
        let aside = camera.right() * [0.0, 0.022, -0.022][nth as usize % 3];
        let to = way(from, camera.translation + look * far, feel.get(shot.speed.1, shot.speed.0), FALLS * shot.falls);
        if let Ok(way) = Dir3::new(to.normalize_or_zero() + aside) {
            kit.throw(&mut commands, &feel, spell.what, from, way, filter, much);
        }
        let (gain, side) = heard(&camera, from, 22.0);
        match spell.what {
            What::Fireball => _ = ui.write(ToUi::Sound { what: "flare", gain, way: side }),
            _ => _ = ui.write(happens(&camera, "hiss", from, 0.5, 9.0)),
        }
    }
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
    books: Query<&Book>,
    mut leaves: Query<(&mut Transform, &mut Visibility), (With<Leaf>, Without<Sign>)>,
    mut signs: Query<(&Sign, &mut Transform, &mut Visibility), Without<Leaf>>,
    mut gleams: Query<(&Gleam, &mut Visibility), (Without<Sign>, Without<Leaf>)>,
) {
    let Some(book) = books.iter().next() else { return };
    for (mut at, mut seen) in &mut leaves {
        seen.set_if_neq(if book.turned < 1.0 { Visibility::Inherited } else { Visibility::Hidden });
        let k = book.turned * book.turned * (3.0 - 2.0 * book.turned);
        let to = Quat::from_rotation_y(-OPENS - k * (std::f32::consts::PI - 2.0 * OPENS));
        if at.rotation != to {
            at.rotation = to;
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
    fn nothing_is_drawn_beside_a_sign() {
        for spell in &SPELLS {
            for k in 0..400 {
                let y = k as f32 / 200.0 - 1.0;
                for x in [-0.6, 0.6] {
                    assert!(Vec2::new(x, y).length() > 0.8 || (spell.sign)(Vec2::new(x, y)) == 0.0, "{:?} at {x} {y}", spell.what);
                }
            }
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
        assert_eq!((book.page, book.asked(true, false, true, DT)), (0, Does::Nothing), "nothing is cast from a page that turns");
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
        assert!(all[0].iter().zip(&all[1]).filter(|(a, b)| (**a - **b).abs() > 0.5).count() > 60);
    }

    #[test]
    fn its_pages_are_within_its_covers() {
        let size = |mesh: &Mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap().iter().fold(Vec2::ZERO, |m, p| m.max(Vec2::new(p[0].abs(), p[1].abs())));
        let [covers, pages, corners] = bound().map(|m| size(&m));
        assert!(pages.cmplt(covers).all() && corners.cmpge(covers).all(), "{covers} {pages} {corners}");
        // Its pages look at the eye.
        assert!((turn_of() * Vec3::Z).dot(-HELD.normalize()) > 0.85);
    }

    #[test]
    fn no_system_is_in_its_own_way() {
        let mut world = World::new();
        _ = IntoSystem::into_system(wield).initialize(&mut world);
        _ = IntoSystem::into_system(turn).initialize(&mut world);
        _ = IntoSystem::into_system(set_up).initialize(&mut world);
    }
}
