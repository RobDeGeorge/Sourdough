//! Walk around a camp at dusk and listen: cargo run --release -p bevy-nature-sound --example walk
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};
use bevy_nature_sound::*;
use std::f32::consts::{PI, TAU};

const EYES: f32 = 1.7;
const HUT: Vec3 = Vec3::new(9.0, 0.0, -7.0);
const HUT_HALF: Vec2 = Vec2::new(2.6, 2.2);
const FIRE: Vec3 = Vec3::new(0.0, 0.0, -5.0);
/// Centres of the floors, 5 metres square.
const FLOORS: [(Surface, &str, Vec2, Color); 9] = [
    (Surface::Gravel, "gravel", Vec2::new(-12.5, 6.0), Color::srgb(0.42, 0.41, 0.39)),
    (Surface::Wood, "wood", Vec2::new(-7.5, 6.0), Color::srgb(0.42, 0.26, 0.14)),
    (Surface::Snow, "snow", Vec2::new(-2.5, 6.0), Color::srgb(0.85, 0.89, 0.95)),
    (Surface::DryLeaves, "leaves", Vec2::new(2.5, 6.0), Color::srgb(0.55, 0.30, 0.10)),
    (Surface::Pavement, "pavement", Vec2::new(7.5, 6.0), Color::srgb(0.24, 0.25, 0.27)),
    (Surface::Sand, "sand", Vec2::new(12.5, 6.0), Color::srgb(0.76, 0.64, 0.42)),
    (Surface::Grass, "grass", Vec2::new(-12.5, 11.5), Color::srgb(0.16, 0.34, 0.10)),
    (Surface::Mud, "mud", Vec2::new(-7.5, 11.5), Color::srgb(0.15, 0.10, 0.06)),
    (Surface::Water, "shallow water", Vec2::new(-2.5, 11.5), Color::srgb(0.12, 0.24, 0.32)),
];
/// Wooden stairs up to a landing and down again: where they start, and their size.
const STAIRS: Vec2 = Vec2::new(3.0, 11.5);
const STAIR: Vec2 = Vec2::new(0.32, 0.18);
const FLIGHT: usize = 9;
const LANDING: f32 = 2.4;
const HALF_WIDTH: f32 = 1.2;

#[derive(Component, Default)]
struct Player {
    yaw: f32,
    pitch: f32,
    up: f32,
    in_air: bool,
    /// How wet the ground is outside.
    soaked: f32,
}
#[derive(Component)]
struct Feet;
#[derive(Component)]
struct Stranger;
#[derive(Component)]
struct Flame(f32);
#[derive(Component)]
struct Glow(f32);
#[derive(Component)]
struct Weather;
#[derive(Component)]
struct Drop;
#[derive(Component)]
struct Help;

fn main() {
    App::new()
        .add_plugins((
            // this demo has no other sounds, so Bevy's own audio can stay off
            DefaultPlugins.set(WindowPlugin { primary_window: Some(Window { title: "Nature sound camp".into(), ..default() }), ..default() }).disable::<bevy::audio::AudioPlugin>(),
            NatureSoundPlugin::default(),
        ))
        .insert_resource(ClearColor(Color::srgb(0.20, 0.24, 0.34)))
        .insert_resource(GlobalAmbientLight { color: Color::srgb(0.8, 0.82, 1.0), brightness: 900.0, ..default() })
        .add_systems(Startup, setup)
        .add_systems(Update, (look, step_out, stranger, weather, indoors, flames, help).chain())
        .run();
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // these glow or shine through; everything else is plain and matt
    let hot = [(1.6, 0.20, 0.01), (2.2, 0.55, 0.03), (2.6, 1.1, 0.12)].map(|(r, g, b)| materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(r, g, b), ..default() }));
    let water = materials.add(StandardMaterial { base_color: Color::srgba(0.6, 0.7, 0.85, 0.35), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    let mut paint = |c: Color| materials.add(StandardMaterial { base_color: c, perceptual_roughness: 0.95, ..default() });
    let cube = meshes.add(Cuboid::from_length(1.0));

    // you: the camera has the ears, and below it are your feet
    commands
        .spawn((
            Camera3d::default(),
            NatureListener,
            Player::default(),
            Transform::from_xyz(0.0, EYES, 2.5),
            DistanceFog { color: Color::srgb(0.20, 0.24, 0.34), falloff: FogFalloff::Linear { start: 14.0, end: 48.0 }, ..default() },
        ))
        .with_child((Feet, WalkSteps::default(), SoundSettings { volume: 0.6, ..default() }, Transform::from_xyz(0.0, -EYES, 0.0)));

    commands.spawn((DirectionalLight { color: Color::srgb(0.85, 0.85, 1.0), illuminance: 2600.0, shadow_maps_enabled: true, ..default() }, Transform::default().looking_to(Vec3::new(0.5, -0.8, -0.4), Vec3::Y)));
    commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(120.0, 120.0))), MeshMaterial3d(paint(Color::srgb(0.17, 0.15, 0.09)))));
    for (_, _, at, color) in FLOORS {
        commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(paint(color)), Transform::from_xyz(at.x, 0.01, at.y).with_scale(Vec3::new(4.8, 0.04, 4.8))));
    }

    let tread = paint(Color::srgb(0.36, 0.24, 0.14));
    let flight = FLIGHT as f32 * STAIR.x;
    for i in 0..=FLIGHT {
        let top = (i + 1).min(FLIGHT) as f32 * STAIR.y;
        let (x, wide) = (STAIRS.x + i as f32 * STAIR.x, if i == FLIGHT { LANDING } else { STAIR.x });
        for x in [x, STAIRS.x + 2.0 * flight + LANDING - (x - STAIRS.x) - wide] {
            commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(tread.clone()), Transform::from_xyz(x + wide / 2.0, top - 0.05, STAIRS.y).with_scale(Vec3::new(wide + 0.03, 0.1, HALF_WIDTH * 2.0))));
        }
    }

    // the fire
    let log = meshes.add(Cylinder::new(0.09, 1.1));
    let bark = paint(Color::srgb(0.13, 0.08, 0.05));
    let flame = meshes.add(Cone::new(0.17, 0.8));
    commands.spawn((NatureSound::fire(), Transform::from_translation(FIRE), Visibility::default())).with_children(|c| {
        for i in 0..5 {
            let turn = Quat::from_rotation_y(i as f32 * TAU / 5.0);
            c.spawn((Mesh3d(log.clone()), MeshMaterial3d(bark.clone()), Transform::from_translation(turn * Vec3::new(0.24, 0.32, 0.0)).with_rotation(turn * Quat::from_rotation_z(0.75))));
        }
        for i in 0..7 {
            let a = i as f32 * 2.4;
            c.spawn((Flame(i as f32), Mesh3d(flame.clone()), MeshMaterial3d(hot[i % 3].clone()), Transform::from_xyz(a.cos() * 0.045 * i as f32, 0.6, a.sin() * 0.045 * i as f32)));
        }
        c.spawn((Glow(0.0), PointLight { color: Color::srgb(1.0, 0.55, 0.22), intensity: 420_000.0, range: 24.0, shadow_maps_enabled: true, ..default() }, Transform::from_xyz(0.0, 1.1, 0.0)));
    });

    // someone walking around it
    commands.spawn((Stranger, WalkSteps::new(Step { surface: Surface::DryLeaves, gear: 0.4, ..default() }), Transform::default(), Visibility::default())).with_children(|c| {
        c.spawn((Mesh3d(meshes.add(Capsule3d::new(0.22, 0.95))), MeshMaterial3d(paint(Color::srgb(0.30, 0.16, 0.12))), Transform::from_xyz(0.0, 0.75, 0.0)));
        c.spawn((Mesh3d(meshes.add(Sphere::new(0.16))), MeshMaterial3d(paint(Color::srgb(0.65, 0.46, 0.34))), Transform::from_xyz(0.0, 1.62, 0.0)));
    });

    // a hut with an open door towards the fire
    let (plank, roof) = (paint(Color::srgb(0.30, 0.20, 0.12)), paint(Color::srgb(0.13, 0.10, 0.09)));
    let (w, d) = (HUT_HALF.x, HUT_HALF.y);
    for (x, y, z, sx, sy, sz) in [
        (0.0, 1.2, -d, w * 2.0, 2.4, 0.12), (w, 1.2, 0.0, 0.12, 2.4, d * 2.0), (-w, 1.2, 0.0, 0.12, 2.4, d * 2.0),
        (-1.6, 1.2, d, 2.0, 2.4, 0.12), (1.6, 1.2, d, 2.0, 2.4, 0.12), (0.0, 2.25, d, 1.4, 0.3, 0.12), (0.0, 0.02, 0.0, w * 2.0, 0.04, d * 2.0),
    ] {
        commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(plank.clone()), Transform::from_translation(HUT + Vec3::new(x, y, z)).with_scale(Vec3::new(sx, sy, sz))));
    }
    let gable = meshes.add(Extrusion::new(Triangle2d::new(Vec2::new(-w, 0.0), Vec2::new(w, 0.0), Vec2::new(0.0, 1.22)), 0.1));
    for z in [-d, d] {
        commands.spawn((Mesh3d(gable.clone()), MeshMaterial3d(plank.clone()), Transform::from_translation(HUT + Vec3::new(0.0, 2.4, z))));
    }
    for side in [-1.0, 1.0] {
        commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(roof.clone()), Transform::from_translation(HUT + Vec3::new(side * 1.5, 2.95, 0.0)).with_rotation(Quat::from_rotation_z(-side * 0.5)).with_scale(Vec3::new(3.6, 0.12, d * 2.0 + 0.8))));
    }
    commands.spawn((PointLight { color: Color::srgb(1.0, 0.75, 0.45), intensity: 25_000.0, range: 7.0, ..default() }, Transform::from_translation(HUT + Vec3::Y * 2.0)));

    // trees
    let (trunk, crown) = (meshes.add(Cylinder::new(0.2, 3.0)), meshes.add(Cone::new(1.5, 2.6)));
    let (wood, leaf) = (paint(Color::srgb(0.16, 0.11, 0.08)), paint(Color::srgb(0.07, 0.16, 0.10)));
    for i in 0..90 {
        let a = i as f32 * 2.399;
        let r = 17.0 + (i as f32 * 0.7).sin().abs() * 5.0 + i as f32 * 0.2;
        let size = 1.0 + (i as f32 * 1.7).sin() * 0.3;
        commands.spawn((Transform::from_xyz(a.cos() * r, 0.0, a.sin() * r).with_scale(Vec3::splat(size)), Visibility::default())).with_children(|c| {
            c.spawn((Mesh3d(trunk.clone()), MeshMaterial3d(wood.clone()), Transform::from_xyz(0.0, 1.5, 0.0)));
            for (y, s) in [(2.6, 1.0), (3.9, 0.78), (5.0, 0.55)] {
                c.spawn((Mesh3d(crown.clone()), MeshMaterial3d(leaf.clone()), Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::splat(s))));
            }
        });
    }

    // weather comes from all around, so it has no transform
    commands.spawn((Weather, NatureSound(Sound::Wind(Wind { strength: 0.35, ..default() })), SoundSettings { volume: 0.5, ..default() }));
    let drop = meshes.add(Cuboid::new(0.008, 0.45, 0.008));
    for i in 0..500 {
        let h = |k: f32| (i as f32 * k).sin().mul_add(43758.547, 0.0).rem_euclid(1.0);
        commands.spawn((Drop, NotShadowCaster, Mesh3d(drop.clone()), MeshMaterial3d(water.clone()), Transform::from_xyz(h(12.9) * 20.0 - 10.0, h(78.2) * 9.0, h(37.7) * 20.0 - 10.0), Visibility::Hidden));
    }

    commands.spawn((
        Help,
        Text::default(),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        TextColor(Color::srgb(0.92, 0.90, 0.84)),
        Node { position_type: PositionType::Absolute, left: px(12), top: px(12), padding: UiRect::all(px(10)), ..default() },
        BackgroundColor(Color::srgba(0.03, 0.04, 0.07, 0.72)),
    ));
}

fn look(mouse: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>, moved: Res<AccumulatedMouseMotion>, time: Res<Time>, mut cursor: Single<&mut CursorOptions>, mut you: Single<(&mut Player, &mut Transform)>) {
    if mouse.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    let (p, t) = &mut *you;
    let turn = keys.pressed(KeyCode::ArrowLeft) as i32 - keys.pressed(KeyCode::ArrowRight) as i32;
    p.yaw += turn as f32 * 1.8 * time.delta_secs();
    if cursor.grab_mode != CursorGrabMode::None {
        p.yaw -= moved.delta.x * 0.0025;
        p.pitch = (p.pitch - moved.delta.y * 0.0025).clamp(-1.4, 1.4);
    }
    t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
}

fn inside(p: Vec3) -> bool {
    let d = (p - HUT).xz().abs();
    d.x < HUT_HALF.x && d.y < HUT_HALF.y
}

fn ground(p: Vec3) -> (Surface, &'static str) {
    if inside(p) {
        return (Surface::Wood, "wood");
    }
    if height(p) > 0.0 {
        return (Surface::Wood, "stairs");
    }
    FLOORS.iter().find(|f| (p.xz() - f.2).abs().max_element() < 2.5).map_or((Surface::DryLeaves, "forest floor"), |f| (f.0, f.1))
}

/// How high the ground is.
fn height(p: Vec3) -> f32 {
    let flight = FLIGHT as f32 * STAIR.x;
    let x = p.x - STAIRS.x;
    let x = x.min(2.0 * flight + LANDING - x);
    if x < 0.0 || (p.z - STAIRS.y).abs() > HALF_WIDTH { 0.0 } else { (x / STAIR.x + 1.0).floor().min(FLIGHT as f32) * STAIR.y }
}

/// Walls you cannot walk through, except at the door.
fn hits_wall(from: Vec3, to: Vec3) -> bool {
    let door = (to.x - HUT.x).abs() < 0.5 && to.z > HUT.z;
    let near = |p: Vec3| {
        let d = (p - HUT).xz().abs() - HUT_HALF;
        d.max_element() < 0.25 && d.max_element() > -0.25
    };
    !door && near(to) && !near(from)
}

fn step_out(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, sky: Query<&NatureSound, With<Weather>>, mut you: Single<(&mut Player, &mut Transform)>, mut feet: Single<&mut WalkSteps, With<Feet>>) {
    let (p, t) = &mut *you;
    let axis = |a: KeyCode, b: KeyCode| (keys.pressed(a) as i32 - keys.pressed(b) as i32) as f32;
    let go = Quat::from_rotation_y(p.yaw) * Vec3::new(axis(KeyCode::KeyD, KeyCode::KeyA), 0.0, axis(KeyCode::KeyS, KeyCode::KeyW)).normalize_or_zero();
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 4.2 } else if keys.pressed(KeyCode::ControlLeft) { 0.8 } else { 1.7 };
    let dt = time.delta_secs().min(0.05);
    for axis in [Vec3::X, Vec3::Z] {
        let to = t.translation + go * axis * speed * dt;
        if !hits_wall(t.translation, to) && height(to) < t.translation.y - EYES + 0.4 && to.xz().length() < 45.0 {
            t.translation = to;
        }
    }
    let floor = height(t.translation) + EYES;
    if keys.just_pressed(KeyCode::Space) && !p.in_air {
        p.up = 3.6;
        p.in_air = true;
    }
    if !p.in_air && t.translation.y - floor < 0.4 {
        // up and down stairs without falling
        t.translation.y += (floor - t.translation.y).clamp(-2.5 * dt, 2.5 * dt);
        p.up = 0.0;
    } else {
        p.in_air = true;
        p.up -= 9.8 * dt;
        t.translation.y += p.up * dt;
        if t.translation.y <= floor {
            t.translation.y = floor;
            p.in_air = false;
        }
    }
    feet.grounded = !p.in_air;
    // rain soaks the ground outside, which then dries slowly
    let rain = sky.iter().find_map(|s| if let Sound::Rain(r) = s.0 { Some(r.intensity) } else { None });
    p.soaked = match rain {
        Some(i) => (p.soaked + 0.06 * dt).min(p.soaked.max(i * 0.8)),
        None => (p.soaked - 0.01 * dt).max(0.0),
    };
    feet.step.wet = if inside(t.translation) { 0.0 } else { p.soaked };
    feet.step.surface = ground(t.translation).0;
    if feet.step.surface == Surface::Mud {
        feet.step.wet = feet.step.wet.max(0.6);
    }
    feet.step.force = if keys.pressed(KeyCode::ControlLeft) { 0.3 } else { 0.6 };
}

fn stranger(time: Res<Time>, mut who: Single<&mut Transform, With<Stranger>>) {
    let a = time.elapsed_secs() * 0.35;
    who.translation = FIRE + Vec3::new(a.cos(), 0.0, a.sin()) * 3.6;
    who.translation.y = (a * 3.6 / 0.75 * PI).sin().abs() * 0.05;
}

fn weather(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut scape: ResMut<Soundscape>, mut sky: Query<(Entity, &mut NatureSound), With<Weather>>, you: Single<&Transform, (With<Player>, Without<Drop>)>, mut drops: Query<(&mut Transform, &mut Visibility), With<Drop>>) {
    let raining = sky.iter().find_map(|(e, s)| if let Sound::Rain(r) = s.0 { Some((e, r.intensity)) } else { None });
    if keys.just_pressed(KeyCode::KeyR) {
        match raining {
            None => drop(commands.spawn((Weather, NatureSound(Sound::Rain(Rain { intensity: 0.5, ..default() })), SoundSettings { volume: 0.7, ..default() }))),
            Some((_, i)) if i < 0.9 => {
                for (_, mut s) in &mut sky {
                    if let Sound::Rain(r) = &mut s.0 {
                        r.intensity = 1.0;
                    }
                }
            }
            Some((e, _)) => commands.entity(e).despawn(),
        }
    }
    if keys.just_pressed(KeyCode::KeyT) {
        for (_, mut s) in &mut sky {
            if let Sound::Wind(w) = &mut s.0 {
                w.strength = if w.strength > 0.8 { 0.15 } else { w.strength + 0.35 };
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyH) {
        scape.hearing = if scape.hearing == Hearing::Headphones { Hearing::Speakers } else { Hearing::Headphones };
    }
    if keys.just_pressed(KeyCode::KeyP) {
        scape.paused = !scape.paused;
    }
    let shown = raining.map_or(0, |(_, i)| (i * 500.0) as usize);
    for (i, (mut t, mut v)) in drops.iter_mut().enumerate() {
        t.translation.y -= 9.0 * time.delta_secs();
        if t.translation.y < 0.0 {
            t.translation.y += 9.0;
        }
        for k in [0, 2] {
            t.translation[k] = you.translation[k] + (t.translation[k] - you.translation[k] + 10.0).rem_euclid(20.0) - 10.0;
        }
        *v = if i < shown && !inside(t.translation) && t.translation.xz().distance(you.translation.xz()) > 1.5 { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// The hut keeps weather and fire out, and answers with the echo of a room.
fn indoors(you: Single<&Transform, With<Player>>, mut scape: ResMut<Soundscape>, mut sounds: Query<(&mut SoundSettings, Option<&GlobalTransform>), Without<Feet>>) {
    let here = inside(you.translation);
    let space = if here { Space::Room } else { Space::Forest };
    if scape.space != space {
        scape.space = space;
    }
    for (mut s, at) in &mut sounds {
        let blocked = if at.is_none() { if here { 0.6 } else { 0.0 } } else if at.is_some_and(|t| inside(t.translation()) != here) { 0.45 } else { 0.0 };
        if s.blocked != blocked {
            s.blocked = blocked;
        }
    }
}

/// Flames flicker, and the light jumps at the very moment a log is heard to pop.
fn flames(time: Res<Time>, mut cues: MessageReader<SoundCue>, mut flames: Query<(&Flame, &mut Transform)>, glow: Single<(&mut Glow, &mut PointLight)>) {
    let t = time.elapsed_secs();
    let (mut g, mut light) = glow.into_inner();
    for c in cues.read() {
        if let CueKind::Pop { loudness } = c.kind {
            g.0 += loudness;
        }
    }
    g.0 *= (-time.delta_secs() / 0.12).exp();
    let flicker = 1.0 + 0.12 * (t * 9.0).sin() * (t * 5.3).sin() + 0.08 * (t * 23.0).sin();
    light.intensity = 420_000.0 * flicker * (1.0 + g.0 * 1.6);
    for (f, mut at) in &mut flames {
        let s = 0.75 + 0.3 * (t * (7.0 + f.0) + f.0 * 1.9).sin() * (t * 3.1 + f.0).cos() + g.0 * 0.5;
        at.scale = Vec3::new(1.0, s, 1.0);
        at.translation.y = 0.18 + 0.4 * s;
    }
}

fn help(you: Single<&Transform, With<Player>>, scape: Res<Soundscape>, audio: Res<NatureAudio>, feet: Single<&WalkSteps, With<Feet>>, sky: Query<&NatureSound, With<Weather>>, mut text: Single<&mut Text, With<Help>>) {
    let rain = sky.iter().find_map(|s| if let Sound::Rain(r) = s.0 { Some(r.intensity) } else { None });
    let wind = sky.iter().find_map(|s| if let Sound::Wind(w) = s.0 { Some(w.strength) } else { None }).unwrap_or(0.0);
    let now = format!(
        "WASD walk, Shift run, Ctrl sneak, Space jump\nClick then mouse, or arrows: look around. Esc frees the mouse\nR rain: {}\nT wind: {:.0}%\nH listening with: {}\nP pause{}\nYou are on: {}{}\nSounds: {}",
        match rain { None => "off", Some(i) if i < 0.9 => "light", _ => "heavy" },
        wind * 100.0,
        if scape.hearing == Hearing::Headphones { "headphones" } else { "speakers" },
        if scape.paused { " (paused)" } else { "" },
        if feet.step.wet > 0.1 && feet.step.surface != Surface::Mud { "wet " } else { "" },
        ground(you.translation).1,
        audio.len(),
    );
    if text.0 != now {
        text.0 = now;
    }
}
