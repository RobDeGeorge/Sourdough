//! The triangles that things are made of, drawn as lines over the picture, or alone. For the Dev page (note 142).
//! Bevy draws them (`bevy::pbr::wireframe`); here every mesh gets its lines while it is on, coloured by how fine the model is that is
//! shown just now. While it is off nothing carries any, and then neither Bevy's steps nor these have anything to do.
//!
//! What it cannot show is what is not drawn as a plain mesh, and leaves and grass stand still in it while they sway in the picture.

use bevy::camera::visibility::VisibilityRange;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::pbr::wireframe::{Mesh3dWireframe, NoWireframe, Wireframe, Wireframe3d, WireframeMaterial, WireframePlugin, wireframe_3d};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_phase::ViewBinnedRenderPhases;
use bevy::render::render_resource::{LoadOp, Operations, RenderPassDescriptor, StoreOp, WgpuFeatures};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::dev::{DevList, Tool};
use crate::messages::ToGame;

/// Not kept: the next start shows the world as it is.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub enum Wires {
    #[default]
    Off,
    Over,
    Alone,
}

impl Wires {
    fn turned(self, back: bool) -> Self {
        match (self, back) {
            (Self::Off, false) | (Self::Alone, true) => Self::Over,
            (Self::Over, false) | (Self::Off, true) => Self::Alone,
            (Self::Alone, false) | (Self::Over, true) => Self::Off,
        }
    }

    fn says(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Over => "over the picture",
            Self::Alone => "lines only",
        }
    }
}

/// From how far off a model is shown, in metres, and its colour: with one shape for everywhere first.
const COLOURS: [(f32, &str, [f32; 3]); 5] =
    [(0.0, "white", [0.75, 0.78, 0.80]), (0.0, "green", [0.10, 0.85, 0.25]), (6.0, "yellow", [0.95, 0.75, 0.08]), (16.0, "orange", [1.0, 0.33, 0.04]), (f32::MAX, "red", [0.95, 0.05, 0.05])];

/// Which of the colours.
fn fineness(range: Option<&VisibilityRange>) -> usize {
    let Some(range) = range else { return 0 };
    let begins = range.start_margin.end;
    if begins <= 0.0 {
        return if range.end_margin.start.is_finite() { 1 } else { 0 };
    }
    2 + COLOURS[2..4].iter().filter(|(to, ..)| begins > *to).count()
}

/// Those colours as Bevy wants them; not there where the card cannot do it.
#[derive(Resource)]
struct Paints([Handle<WireframeMaterial>; 5]);

pub struct WiresPlugin;

impl Plugin for WiresPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wires>().dev_list("Wireframes", tools);
        // Walks without a picture have no card to ask.
        if app.get_sub_app(RenderApp).is_none() {
            return;
        }
        app.add_plugins((WireframePlugin::default(), ExtractResourcePlugin::<Wires>::default()))
            .add_systems(Update, asked.before(put_on))
            .add_systems(Update, steps());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_systems(Core3d, blank.after(Core3dSystems::MainPass).before(wireframe_3d))
                .add_systems(Render, nothing_to_do.in_set(RenderSystems::PrepareMeshes));
        }
    }

    fn finish(&self, app: &mut App) {
        let can = app
            .get_sub_app(RenderApp)
            .and_then(|r| r.world().get_resource::<RenderDevice>())
            .is_some_and(|d| d.features().contains(WgpuFeatures::POLYGON_MODE_LINE | WgpuFeatures::IMMEDIATES));
        if can && let Some(mut all) = app.world_mut().get_resource_mut::<Assets<WireframeMaterial>>() {
            let paints = COLOURS.map(|(_, _, [r, g, b])| all.add(WireframeMaterial { color: Color::linear_rgb(r, g, b), ..default() }));
            app.insert_resource(Paints(paints));
        }
    }
}

type Bare = (With<Mesh3d>, Without<Wireframe>, Without<NoWireframe>);

fn asked(mut asks: MessageReader<ToGame>, mut wires: ResMut<Wires>) {
    for ask in asks.read() {
        if let ToGame::Wires { how } = ask {
            *wires = [Wires::Off, Wires::Over, Wires::Alone][(*how).min(2) as usize];
        }
    }
}

/// Not only at the moment it goes off: what came into the world in that very frame got its lines after all, and kept them
/// (red grass on the hill, 30 December). While nothing carries any, this only asks whether there is anything.
fn steps() -> ScheduleConfigs<ScheduleSystem> {
    (put_on.run_if(not(are_off)), take_off.run_if(are_off).run_if(any_with_component::<Wireframe>)).chain()
}

fn are_off(wires: Res<Wires>) -> bool {
    *wires == Wires::Off
}

/// Whatever has none yet, and whatever comes into the world meanwhile.
fn put_on(mut commands: Commands, paints: Option<Res<Paints>>, bare: Query<(Entity, Option<&VisibilityRange>), Bare>) {
    let Some(paints) = paints else { return };
    let lines: Vec<_> = bare.iter().map(|(e, range)| (e, (Wireframe, Mesh3dWireframe(paints.0[fineness(range)].clone())))).collect();
    commands.try_insert_batch(lines);
}

fn take_off(mut commands: Commands, all: Query<Entity, With<Wireframe>>) {
    all.iter().for_each(|e| _ = commands.entity(e).try_remove::<(Wireframe, Mesh3dWireframe)>());
}

/// Bevy makes a list of what gets lines for every camera and every frame, and goes through its steps for it, empty or not: 0.4 to 0.9 ms
/// (measured 30 December). Without the list each of them stops at once. Only some frames after they went off, so that Bevy still hears
/// what lost its lines; and the list is there again in the first frame in which they are on.
fn nothing_to_do(wires: Option<Res<Wires>>, lists: Option<ResMut<ViewBinnedRenderPhases<Wireframe3d>>>, mut off: Local<u32>) {
    *off = still_off(*off, wires.is_none_or(|w| *w == Wires::Off));
    if *off >= HEARD && let Some(mut lists) = lists {
        lists.clear();
    }
}

const HEARD: u32 = 10;

fn still_off(so_far: u32, off: bool) -> u32 {
    if off { (so_far + 1).min(HEARD) } else { 0 }
}

/// With the lines alone the picture is wiped before they are drawn. How far off everything was stays, so what is hidden stays hidden.
fn blank(view: ViewQuery<&ViewTarget>, wires: Option<Res<Wires>>, mut ctx: RenderContext) {
    if !wires.is_some_and(|w| *w == Wires::Alone) {
        return;
    }
    let mut wiped = view.into_inner().get_color_attachment();
    wiped.ops = Operations { load: LoadOp::Clear(LinearRgba::rgb(0.004, 0.005, 0.007).into()), store: StoreOp::Store };
    ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("only_the_wires"),
        color_attachments: &[Some(wiped)],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

fn tools(world: &World) -> Vec<Tool> {
    if !world.contains_resource::<Paints>() {
        return vec![Tool::button("Wireframes", "This graphics card can't draw them.", |_| ())];
    }
    let what = "The triangles that everything is made of. Enter or a click: over the picture, lines only, off.\n\n\
        White: the same model from everywhere.\nGreen: the finest, close by.\nYellow, orange, red: simpler ones, for further and further off. Walk up to something and you see them change.\n\n\
        It goes along with Layers: hide the grass there and its lines go too. Missing are smoke, sparks, spray and the sky, which aren't made that way; leaves and grass don't sway in it. \
        It costs a lot while it's on, and nothing when it's off.";
    vec![Tool::moved("Wireframes", what, |w| w.resource::<Wires>().says().into(), |w, step| {
        let to = w.resource::<Wires>().turned(step < 0);
        *w.resource_mut::<Wires>() = to;
    })]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_round_both_ways() {
        for from in [Wires::Off, Wires::Over, Wires::Alone] {
            assert_eq!(from.turned(false).turned(false).turned(false), from);
            assert_eq!(from.turned(false).turned(true), from);
        }
    }

    #[test]
    fn its_list_goes_a_while_after_the_lines_and_comes_back_at_once() {
        let mut off = 0;
        (1..HEARD).for_each(|_| off = still_off(off, true));
        assert!(off < HEARD);
        off = still_off(still_off(off, true), true);
        assert_eq!(off, HEARD);
        assert_eq!(still_off(off, false), 0);
    }

    #[test]
    fn simpler_models_have_other_colours() {
        let named = |a: f32, b: f32| COLOURS[fineness(Some(&VisibilityRange::abrupt(a, b)))].1;
        assert_eq!((named(0.0, 3.0), named(3.0, 9.0), named(9.0, 25.0), named(25.0, 80.0)), ("green", "yellow", "orange", "red"));
        assert_eq!((COLOURS[fineness(None)].1, named(0.0, f32::INFINITY)), ("white", "white"));
    }

    #[test]
    fn whatever_is_drawn_gets_lines_and_loses_them_again() {
        let mut app = App::new();
        app.init_resource::<Wires>().insert_resource(Paints(default()));
        app.add_systems(Update, steps());
        let thing = app.world_mut().spawn(Mesh3d::default()).id();
        app.update();
        assert!(!app.world().entity(thing).contains::<Wireframe>());
        app.insert_resource(Wires::Over);
        app.update();
        assert!(app.world().entity(thing).contains::<Mesh3dWireframe>());
        app.insert_resource(Wires::Off);
        app.update();
        assert!(!app.world().entity(thing).contains::<Wireframe>());

        // One that got its lines in the frame in which they went off, and is only there after that.
        let late = app.world_mut().spawn((Mesh3d::default(), Wireframe, Mesh3dWireframe(default()))).id();
        app.update();
        assert!(!app.world().entity(late).contains::<Mesh3dWireframe>());
    }
}
