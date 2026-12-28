//! A small game without a window, whose sound can be looked at.
use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_nature_sound::*;
use std::time::Duration;

fn game_with(plugin: NatureSoundPlugin) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, NatureSoundPlugin { air: 0.0, ..plugin }));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(16_667)));
    app.world_mut().spawn(NatureListener);
    app.update();
    app
}
fn game() -> App {
    game_with(NatureSoundPlugin { output: SoundOutput::Capture, ..default() })
}
/// Runs for a while and returns how loud the left and right ears were.
fn hear(app: &mut App, sec: f32) -> (f32, f32) {
    app.world_mut().resource_mut::<CapturedSound>().0.clear();
    for _ in 0..(sec * 60.0) as usize {
        app.update();
    }
    let x = &app.world().resource::<CapturedSound>().0;
    assert!((x.len() as f32 / 96_000.0 - sec).abs() < 0.05, "{} s of sound in {sec} s", x.len() as f32 / 96_000.0);
    let rms = |ear: usize| (x.iter().skip(ear).step_by(2).map(|v| v * v).sum::<f32>() / (x.len() / 2) as f32).sqrt();
    (rms(0), rms(1))
}
fn count<M: Message + Copy>(app: &mut App, sec: f32) -> Vec<M> {
    let mut all = vec![];
    let mut cursor = app.world().resource::<Messages<M>>().get_cursor_current();
    for _ in 0..(sec * 60.0) as usize {
        app.update();
        all.extend(cursor.read(app.world().resource::<Messages<M>>()).copied());
    }
    all
}

#[test]
fn a_sound_follows_its_entity_and_ends_with_it() {
    let mut app = game();
    let parent = app.world_mut().spawn(Transform::from_xyz(5.0, 0.0, 0.0)).id();
    let fire = app.world_mut().spawn((NatureSound::fire(), Transform::default(), ChildOf(parent))).id();
    hear(&mut app, 0.5);
    let (l, r) = hear(&mut app, 2.0);
    assert!(r > l * 2.0, "to the right: {l} {r}");
    app.world_mut().get_mut::<Transform>(parent).unwrap().translation.x = -5.0;
    hear(&mut app, 0.5);
    let (l, r) = hear(&mut app, 2.0);
    assert!(l > r * 2.0, "moved to the left: {l} {r}");
    app.world_mut().entity_mut(fire).despawn();
    hear(&mut app, 2.0);
    assert!(hear(&mut app, 0.5).0 < 1e-5);
    assert!(app.world().resource::<NatureAudio>().is_empty());
}

#[test]
fn the_camera_decides_what_is_left_and_right() {
    let mut app = game();
    app.world_mut().spawn((NatureSound::fire(), Transform::from_xyz(5.0, 0.0, 0.0)));
    let ears = app.world_mut().query_filtered::<Entity, With<NatureListener>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(ears).insert(Transform::default().looking_to(Vec3::Z, Vec3::Y));
    hear(&mut app, 0.5);
    let (l, r) = hear(&mut app, 2.0);
    assert!(l > r * 2.0, "{l} {r}");
}

#[test]
fn without_a_transform_it_is_all_around() {
    let mut app = game();
    let rain = app.world_mut().spawn(NatureSound::rain()).id();
    app.world_mut().query_filtered::<&mut Transform, With<NatureListener>>().single_mut(app.world_mut()).unwrap().translation.x = 5000.0;
    hear(&mut app, 0.5);
    let (l, r) = hear(&mut app, 2.0);
    assert!(l > 0.005 && (l / r - 1.0).abs() < 0.3, "{l} {r}");
    // it can turn into something else entirely, or be taken away
    *app.world_mut().get_mut::<NatureSound>(rain).unwrap() = NatureSound::wind();
    hear(&mut app, 1.0);
    assert!(hear(&mut app, 1.0).0 > 0.003);
    app.world_mut().entity_mut(rain).remove::<NatureSound>();
    hear(&mut app, 2.0);
    assert!(hear(&mut app, 0.5).0 < 1e-5);
}

#[test]
fn settings_and_soundscape_take_effect() {
    let mut app = game();
    let fire = app.world_mut().spawn((NatureSound::fire(), Transform::from_xyz(0.0, 0.0, -3.0))).id();
    hear(&mut app, 0.5);
    let open = hear(&mut app, 3.0).0;
    app.world_mut().get_mut::<SoundSettings>(fire).unwrap().blocked = 1.0;
    hear(&mut app, 0.5);
    assert!(hear(&mut app, 3.0).0 < open * 0.4);
    app.world_mut().get_mut::<SoundSettings>(fire).unwrap().blocked = 0.0;
    app.world_mut().resource_mut::<Soundscape>().paused = true;
    hear(&mut app, 1.0);
    assert_eq!(hear(&mut app, 0.5), (0.0, 0.0));
    app.world_mut().resource_mut::<Soundscape>().paused = false;
    hear(&mut app, 0.5);
    assert!(hear(&mut app, 2.0).0 > open * 0.5);
}

#[test]
fn walking_makes_steps_and_feet_wait_for_them() {
    let mut app = game();
    let who = app.world_mut().spawn((WalkSteps::new(Step { surface: Surface::Snow, ..default() }), Transform::from_xyz(0.0, 0.0, -2.0))).id();
    hear(&mut app, 0.5);
    assert!(hear(&mut app, 1.0).0 < 1e-5, "standing still");
    app.add_systems(Update, move |time: Res<Time>, mut t: Query<&mut Transform, With<WalkSteps>>| {
        for mut t in &mut t {
            t.translation.x += 1.4 * time.delta_secs();
        }
    });
    let steps = count::<Footstep>(&mut app, 6.0);
    assert!((10..=12).contains(&steps.len()), "{} steps", steps.len());
    assert!(steps.iter().all(|s| s.entity == who && s.step.surface == Surface::Snow && s.step.pace > 100.0));
    assert!(hear(&mut app, 1.0).0 > 0.002);
}

#[test]
fn single_steps_and_pops_are_heard() {
    let mut app = game();
    app.world_mut().write_message(FootstepAt { at: Vec3::new(1.0, 0.0, 0.0), step: Step { surface: Surface::Wood, ..default() } });
    let (l, r) = hear(&mut app, 0.5);
    assert!(r > 0.01 && r > l, "{l} {r}");
    let fire = app.world_mut().spawn((NatureSound(Sound::Fire(Fire { size: 0.0, crackle: 0.0 })), Transform::from_xyz(0.0, 0.0, -2.0))).id();
    hear(&mut app, 3.0);
    let before = hear(&mut app, 0.5).0;
    app.world_mut().write_message(PopLog { entity: fire, loudness: 1.0 });
    assert!(hear(&mut app, 0.5).0 > before * 1.5);
}

#[test]
fn cues_arrive_when_the_sound_does() {
    let mut app = game();
    let who = app.world_mut().spawn((NatureSound::walker(Step { pace: 120.0, ..default() }), Transform::default())).id();
    let fire = app.world_mut().spawn((NatureSound(Sound::Fire(Fire { size: 0.5, crackle: 1.0 })), Transform::default())).id();
    let all = count::<SoundCue>(&mut app, 20.0);
    let steps: Vec<_> = all.iter().filter(|c| c.entity == who).collect();
    assert!((38..=42).contains(&steps.len()), "{} steps in 20 s", steps.len());
    assert!(steps.windows(2).all(|w| w[0].kind != w[1].kind), "left and right take turns");
    assert!(all.iter().filter(|c| c.entity == fire).count() > 5);
}

#[test]
fn a_missing_pack_can_come_later() {
    let mut app = game_with(NatureSoundPlugin { packs: vec![packs::RAIN, b"damaged"], output: SoundOutput::Capture, ..default() });
    app.world_mut().spawn((NatureSound::fire(), Transform::default()));
    assert!(hear(&mut app, 0.5).0 < 1e-5);
    app.world_mut().resource_mut::<NatureAudio>().add_pack(packs::FIRE).unwrap();
    hear(&mut app, 0.5);
    assert!(hear(&mut app, 1.0).0 > 0.005);
}

#[test]
fn a_computer_without_a_sound_device_still_runs_the_game() {
    // where this runs there may or may not be a device, and either has to be fine
    let mut app = game_with(NatureSoundPlugin::default());
    let _ = app.world_mut().spawn((NatureSound::walker(Step::default()), Transform::default())).id();
    let cues = count::<SoundCue>(&mut app, 5.0);
    println!("{} cues", cues.len());
    assert!(!app.world().resource::<NatureAudio>().is_empty());
}

#[test]
fn hundreds_of_sounds_come_and_go() {
    let mut app = game();
    for round in 0..4 {
        let all: Vec<_> = (0..400).map(|i| app.world_mut().spawn((if i % 2 == 0 { NatureSound::fire() } else { NatureSound::feet() }, Transform::from_xyz(i as f32 * 0.3, 0.0, round as f32))).id()).collect();
        hear(&mut app, 0.5);
        for e in all {
            app.world_mut().entity_mut(e).despawn();
        }
        hear(&mut app, 1.5);
        assert!(app.world().resource::<NatureAudio>().is_empty());
    }
    app.world_mut().spawn((NatureSound::fire(), Transform::default()));
    hear(&mut app, 0.5);
    assert!(hear(&mut app, 1.0).0 > 0.005);
}
