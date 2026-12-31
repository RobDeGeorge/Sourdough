//! Feeding the fire. Wood that lands in it catches, makes it flare, chars and
//! falls to embers. Later, when nobody is looking, the tide brings another.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::breaking::{Breaks, Crumbles};
use super::hearing::heard;
use super::loose::{Hands, Loose};
use super::painted::Painted;
use super::{Blaze, Burst};
use crate::area::CurrentArea;
use crate::messages::ToUi;
use crate::player::PlayerCamera;
use crate::state::AppState;
use crate::switches::Switches;

/// Names of loose things made of wood.
const WOOD: [&str; 5] = ["stick_", "Prop_crate", "Prop_bucket", "Prop_stool", "driftwood"];
/// How near the heart of the fire counts as in it.
const IN_IT: f32 = 0.62;
/// Out of sight, before the tide brings it back.
const AWAY: f32 = 14.0;

#[derive(Component)]
pub struct Burning {
    age: f32,
    life: f32,
    fuel: f32,
    /// What it looked like before, so it can again.
    looks: Vec<(Entity, Handle<Painted>)>,
    pub gone: bool,
}

impl Burning {
    /// How much of it there still is, 1 to 0.
    pub fn left(&self) -> f32 {
        (1.0 - self.age / self.life).max(0.0)
    }

    #[cfg(test)]
    pub fn nearly_out(looks: Vec<(Entity, Handle<Painted>)>) -> Self {
        Self { age: 19.0, life: 20.0, fuel: 0.5, looks, gone: false }
    }

    /// The paint it had before, for whoever puts it out by breaking it.
    pub fn looks(self) -> Vec<(Entity, Handle<Painted>)> {
        self.looks
    }

    /// As it was before the fire. Where it goes is for the caller to say.
    pub fn undo(&mut self, commands: &mut Commands, thing: Entity) {
        for (part, look) in self.looks.drain(..) {
            commands.entity(part).insert(MeshMaterial3d(look));
        }
        commands.entity(thing).insert((GravityScale(1.0), Visibility::Inherited)).remove::<(Burning, Sleeping)>();
    }
}

pub struct BurningPlugin;

impl Plugin for BurningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Blaze>()
            .add_message::<Burst>()
            .add_message::<super::Ignite>()
            .add_systems(OnEnter(AppState::Building), |mut b: ResMut<Blaze>| b.0 = 0.0)
            .add_systems(Update, (catch, burn).chain().run_if(in_state(AppState::Playing)));
    }
}

/// Where each fire is, and how near is in it: a hearth is smaller, and logs lie beside it.
pub(super) fn hearts(area: &CurrentArea) -> impl Iterator<Item = (Vec3, f32)> + '_ {
    area.layout.lights.iter().filter(|l| l.embers > 0).map(|l| {
        let near = if area.room_at(l.pos.into()).is_some() { 0.30 } else { IN_IT };
        (Vec3::from(l.pos) - Vec3::Y * 0.25, near)
    })
}

fn catch(
    mut commands: Commands,
    time: Res<Time>,
    area: Res<CurrentArea>,
    hands: Res<Hands>,
    ear: Single<&Transform, With<PlayerCamera>>,
    things: Query<(Entity, &Name, &Transform, &Loose, &Mass), Without<Burning>>,
    children: Query<&Children>,
    parts: Query<&MeshMaterial3d<Painted>>,
    mut painted: ResMut<Assets<Painted>>,
    mut bursts: MessageWriter<Burst>,
    mut ui: MessageWriter<ToUi>,
    mut ignites: MessageReader<super::Ignite>,
) {
    let lit = ignites.read().map(|i| i.0).collect::<Vec<_>>();
    for (thing, name, at, loose, mass) in &things {
        if hands.0 == Some(thing) || !WOOD.iter().any(|w| name.starts_with(w)) {
            continue;
        }
        let middle = at.transform_point(loose.middle());
        let Some((heart, _)) = hearts(&area).find(|(h, near)| {
            let off = middle - *h;
            off.xz().length() < near + loose.half().max_element() * if *near < IN_IT { 0.3 } else { 0.8 } && off.y.abs() < 0.75
        }).or_else(|| lit.contains(&thing).then_some((middle, IN_IT))) else {
            continue;
        };
        let fuel = (mass.0 / 3.0).clamp(0.45, 1.3);
        let life = 12.0 + 14.0 * fuel;
        let mut looks = Vec::new();
        for part in children.iter_descendants(thing) {
            let Ok(look) = parts.get(part) else { continue };
            let Some(mut black) = painted.get(&look.0).cloned() else { continue };
            black.extension.char_it(time.elapsed_secs_wrapped() + life);
            looks.push((part, look.0.clone()));
            commands.entity(part).insert(MeshMaterial3d(painted.add(black)));
        }
        commands.entity(thing).insert(Burning { age: 0.0, life, fuel, looks, gone: false });
        bursts.write(Burst { at: heart + Vec3::Y * 0.3, sparks: (30.0 * fuel) as u32 });
        let (gain, way) = heard(&ear, heart, 8.0);
        ui.write(ToUi::Sound { what: "flare", gain, way });
    }
}

pub(super) fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut blaze: ResMut<Blaze>,
    mut hands: ResMut<Hands>,
    eye: Single<&Transform, (With<PlayerCamera>, Without<Burning>)>,
    mut things: Query<(Entity, &mut Burning, &mut Transform, &Loose, &mut Visibility, &mut LinearVelocity, &mut AngularVelocity, Has<Breaks>)>,
    switches: Res<Switches>,
    mut bursts: MessageWriter<Burst>,
) {
    let dt = time.delta_secs();
    let mut want = 0.0f32;
    for (thing, mut it, mut at, loose, mut seen, mut vel, mut spin, breaks) in &mut things {
        it.age += dt;
        if it.gone {
            let home = loose.home.translation;
            let to = home - eye.translation;
            if to.length() > AWAY || (to.length() > 5.0 && eye.forward().dot(to.normalize_or_zero()) < 0.2) {
                *at = loose.home;
                (vel.0, spin.0) = (Vec3::ZERO, Vec3::ZERO);
                it.undo(&mut commands, thing);
            }
            continue;
        }
        // Up fast, down slowly.
        let k = it.age / it.life;
        want = want.max(it.fuel * (it.age * 1.6).min(1.0) * (1.0 - k * k));
        // Burnt through, it falls apart into its own boards, black as they are by then.
        if k >= 1.0 && breaks && switches.on("things_break") {
            commands.entity(thing).insert(Crumbles);
            continue;
        }
        if k >= 1.0 {
            it.gone = true;
            *seen = Visibility::Hidden;
            if hands.0 == Some(thing) {
                hands.0 = None;
            }
            bursts.write(Burst { at: at.transform_point(loose.middle()), sparks: 14 });
            // Out of the world, high up, where it waits weightless.
            at.translation.y += 400.0;
            (vel.0, spin.0) = (Vec3::ZERO, Vec3::ZERO);
            commands.entity(thing).insert(GravityScale(0.0));
        }
    }
    let now = blaze.0;
    blaze.0 += (want.min(1.3) - now) * (1.0 - (-if want > now { 4.0 } else { 0.8 } * dt).exp());
}
