//! The werewolf, grey and starved, two metres tall. The model is `assets/things/werewolf.glb`, one skin on bones,
//! and brings its gaits along: `stand`, `stalk` on two legs, `four` on hands and feet (`models/werewolf/real`).
//! When and where he shows himself is not decided yet: until then he only comes when a picture calls him.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

use crate::area::InArea;
use crate::state::AppState;

const FILE: &str = "things/werewolf.glb";

/// Where he is wanted for a picture, and in which moment of which gait.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Call {
    /// Where his feet are.
    pub at: [f32; 3],
    /// Degrees; 0 looks to -z.
    #[serde(default)]
    pub faces: f32,
    #[serde(default = "standing")]
    pub gait: String,
    /// How far through it, 0 to 1.
    #[serde(default)]
    pub share: f32,
}

fn standing() -> String {
    "stand".into()
}

#[derive(Resource, Default)]
pub struct Called(pub Option<Call>);

#[derive(Resource)]
struct File(Handle<Gltf>);

#[derive(Component)]
struct Werewolf;

pub struct WerewolfPlugin;

impl Plugin for WerewolfPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Called>()
            .add_observer(whole)
            .add_systems(OnEnter(AppState::Loading), |mut commands: Commands| commands.remove_resource::<File>())
            .add_systems(Update, (come, pose).chain().run_if(in_state(AppState::Playing).and_then(|called: Res<Called>| called.0.is_some())));
    }
}

fn come(mut commands: Commands, called: Res<Called>, file: Option<Res<File>>, assets: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, mut here: Query<&mut Transform, With<Werewolf>>) {
    let (Some(call), Some(file)) = (&called.0, file) else {
        commands.insert_resource(File(assets.load(FILE)));
        return;
    };
    let place = Transform::from_translation(call.at.into()).with_rotation(Quat::from_rotation_y(call.faces.to_radians()));
    if let Ok(mut at) = here.single_mut() {
        at.set_if_neq(place);
    } else if let Some(scene) = gltfs.get(&file.0).and_then(|gltf| gltf.scenes.first()) {
        commands.spawn((InArea, Name::new("Werewolf"), Werewolf, WorldAssetRoot(scene.clone()), place, Visibility::Inherited));
    }
}

/// Limbs reach out of the box of the shape at rest, so what is out of view cannot be told by it.
fn whole(ready: On<WorldInstanceReady>, wolves: Query<(), With<Werewolf>>, children: Query<&Children>, shapes: Query<(), With<Mesh3d>>, mut commands: Commands) {
    if wolves.contains(ready.entity) {
        for part in children.iter_descendants(ready.entity).filter(|e| shapes.contains(*e)) {
            commands.entity(part).insert(NoFrustumCulling);
        }
    }
}

/// Holds him still in the moment asked for.
fn pose(
    mut commands: Commands,
    called: Res<Called>,
    file: Option<Res<File>>,
    (gltfs, clips): (Res<Assets<Gltf>>, Res<Assets<AnimationClip>>),
    mut graphs: ResMut<Assets<AnimationGraph>>,
    wolves: Query<Entity, With<Werewolf>>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    mut shown: Local<Option<(Entity, Call)>>,
) {
    let (Some(call), Some(gltf)) = (&called.0, file.and_then(|f| gltfs.get(&f.0))) else { return };
    let Some(player) = wolves.iter().flat_map(|w| children.iter_descendants(w)).find(|e| players.contains(*e)) else { return };
    if shown.as_ref().is_some_and(|(who, what)| *who == player && what == call) {
        return;
    }
    let Some(clip) = gltf.named_animations.get(call.gait.as_str()) else {
        warn!("the werewolf has no gait called {}", call.gait);
        *shown = Some((player, call.clone()));
        return;
    };
    let (Some(long), Ok(mut plays)) = (clips.get(clip).map(AnimationClip::duration), players.get_mut(player)) else { return };
    let (graph, node) = AnimationGraph::from_clip(clip.clone());
    commands.entity(player).insert(AnimationGraphHandle(graphs.add(graph)));
    plays.stop_all();
    plays.play(node).seek_to(long * call.share.clamp(0.0, 1.0)).pause();
    *shown = Some((player, call.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_can_call_him_with_no_more_than_a_place() {
        let call: Call = serde_json::from_str(r#"{ "at": [1, 2, 3] }"#).unwrap();
        assert_eq!(call, Call { at: [1.0, 2.0, 3.0], faces: 0.0, gait: "stand".into(), share: 0.0 });
    }
}
