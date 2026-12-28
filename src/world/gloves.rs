//! The gloved hands round whatever one holds: `assets/things/hands.glb` (claude, `models/hands`).
//! Each hand in the file has the origin and the axes of its own thing, `Hand_R_Sword` those of the sword,
//! so it hangs on that without a number of its own, and swings, kicks and sways along with it.

use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::in_hand::{Carried, Place, Shows, pieces};
use super::painted::Painted;
use crate::area::{CurrentArea, InArea};
use crate::state::AppState;
use crate::switches::{Switch, Switches};

const FILE: &str = "things/hands.glb";

#[derive(Resource)]
struct Coming(Handle<Gltf>);

/// What there is to put on, by the name it has in the file.
#[derive(Resource)]
struct Pairs(Vec<(String, Handle<Mesh>, Handle<Painted>, Transform)>);

/// It has been given its hands.
#[derive(Component)]
struct Gloved;

/// The hands of one thing: seen only while one holds that.
#[derive(Component)]
struct Glove;

pub struct GlovesPlugin;

impl Plugin for GlovesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Building), send_for).add_systems(
            Update,
            (
                set_up.run_if(resource_exists::<Coming>.and_then(resource_exists::<CurrentArea>)),
                (put_on.run_if(resource_exists::<Pairs>), show).chain().after(Shows).run_if(in_state(AppState::Playing)),
            ),
        );
    }
}

fn send_for(mut commands: Commands, area: Res<CurrentArea>, switches: Res<Switches>, assets: Res<AssetServer>) {
    commands.remove_resource::<Coming>();
    commands.remove_resource::<Pairs>();
    if area.def.tiles && switches.on("gloves") {
        commands.insert_resource(Coming(assets.load(FILE)));
    }
}

fn set_up(
    mut commands: Commands,
    coming: Res<Coming>,
    assets: Res<AssetServer>,
    area: Res<CurrentArea>,
    (gltfs, nodes, shapes, looks): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>, Res<Assets<StandardMaterial>>),
    mut painted: ResMut<Assets<Painted>>,
) {
    if !assets.is_loaded_with_dependencies(&coming.0) {
        return;
    }
    let Some(gltf) = gltfs.get(&coming.0) else { return };
    commands.remove_resource::<Coming>();
    let paints = super::yard::paints(FILE, gltf, &assets, &looks, &mut painted, &area);
    commands.insert_resource(Pairs(pieces(gltf, &paints, &nodes, &shapes)));
}

/// `Hand_R_Portal_Gun` holds the `Portal_Gun`. The laser rifle's are called after a rifle.
fn holds(hand: &str, thing: &str) -> bool {
    let thing = if thing == "Laser_Rifle" { "Rifle" } else { thing };
    ["Hand_R_", "Hand_L_"].iter().any(|side| hand.strip_prefix(side) == Some(thing))
}

/// The sword and the guns come in their own time, so each gets its hands when it is there.
fn put_on(mut commands: Commands, pairs: Res<Pairs>, bare: Query<(Entity, &Carried), Without<Gloved>>) {
    for (thing, carried) in &bare {
        commands.entity(thing).insert(Gloved);
        // Called after the thing, so that `merge.rs` leaves them alone as it does the rest of it.
        let hands = commands
            .spawn((InArea, Glove, Name::new(format!("{}_Gloves", carried.name)), Switch::new("gloves"), Transform::default(), Visibility::Hidden, ChildOf(thing)))
            .id();
        for (_, shape, paint, at) in pairs.0.iter().filter(|p| holds(&p.0, carried.name)) {
            commands.spawn((Name::new(format!("{}_Glove", carried.name)), Mesh3d(shape.clone()), MeshMaterial3d(paint.clone()), *at, NotShadowCaster, ChildOf(hands)));
        }
    }
}

fn show(things: Query<&Carried>, mut hands: Query<(&ChildOf, &mut Visibility), With<Glove>>) {
    for (of, mut seen) in &mut hands {
        let held = things.get(of.parent()).is_ok_and(|t| t.place == Place::Hand);
        seen.set_if_neq(if held { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_one_can_hold_has_a_hand_in_the_file() {
        let file = std::fs::read(format!("assets/{FILE}")).unwrap();
        let long = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        let model: serde_json::Value = serde_json::from_slice(&file[20..20 + long]).unwrap();
        let names: Vec<&str> = model["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).collect();
        for (thing, hands) in [("Sword", 1), ("Axe", 1), ("Hammer", 1), ("Portal_Gun", 2), ("Laser_Rifle", 2)] {
            assert_eq!(names.iter().filter(|n| holds(n, thing)).count(), hands, "{thing}: {names:?}");
        }
    }
}
