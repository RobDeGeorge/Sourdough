use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};

use crate::meta::BiomeMeta;

const EYE_HEIGHT: f32 = 1.68;
const WALK_SPEED: f32 = 4.6;
const SPRINT_SPEED: f32 = 8.4;
const FLY_SPEED: f32 = 10.5;
const FLY_FAST_SPEED: f32 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Walk,
    FreeFly,
}

#[derive(Component)]
pub struct PlayerCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub mode: CameraMode,
    pub vel_y: f32,
    pub grounded: bool,
    pub bob_phase: f32,
    pub foot_y: f32,
    pub sensitivity: f32,
}

#[derive(Resource, Default)]
pub struct InteractionState {
    pub nearby_id: Option<String>,
    pub nearby_name: Option<String>,
    pub hud_timer: f32,
}

pub fn setup_player(mut commands: Commands, meta: Res<BiomeMeta>) {
    let spawn_pos = Vec3::from_array(meta.spawn.pos);
    let look_at = Vec3::from_array(meta.spawn.look_at);
    let ground_y = meta.sample_ground_y(spawn_pos.x, spawn_pos.z);
    let foot_y = spawn_pos.y.max(ground_y);
    let eye_pos = Vec3::new(spawn_pos.x, foot_y + EYE_HEIGHT, spawn_pos.z);

    let dir = (look_at - eye_pos).normalize_or(Vec3::NEG_Z);
    let yaw = (-dir.x).atan2(-dir.z);
    let pitch = dir.y.clamp(-0.98, 0.98).asin();

    let rot = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);

    commands.spawn((
        Camera3d::default(),
        Camera {
            hdr: true,
            ..default()
        },
        Msaa::Off,
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.15,
            low_frequency_boost: 0.45,
            low_frequency_boost_curvature: 0.9,
            high_pass_frequency: 0.85,
            ..Bloom::NATURAL
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 60.0_f32.to_radians(),
            near: 0.1,
            far: 650.0,
            ..default()
        }),
        DistanceFog {
            color: Color::srgba(0.18, 0.13, 0.20, 1.0),
            directional_light_color: Color::srgba(0.95, 0.68, 0.44, 0.35),
            directional_light_exponent: 10.0,
            falloff: FogFalloff::ExponentialSquared { density: 0.0054 },
        },
        Transform::from_translation(eye_pos).with_rotation(rot),
        PlayerCamera {
            yaw,
            pitch,
            mode: CameraMode::Walk,
            vel_y: 0.0,
            grounded: true,
            bob_phase: 0.0,
            foot_y,
            sensitivity: 0.0024,
        },
    ));
}

pub fn player_controls(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut window_q: Query<&mut Window, With<PrimaryWindow>>,
    mut cam_q: Query<(&mut Transform, &mut Projection, &mut PlayerCamera)>,
    meta: Res<BiomeMeta>,
    mut interact: ResMut<InteractionState>,
) {
    let Ok((mut tf, mut proj, mut player)) = cam_q.get_single_mut() else {
        return;
    };

    // Check JS-driven commands (teleport, reset dock, mode, settings, bookmark)
    if let Some(cmd) = poll_bridge_command() {
        match cmd {
            BridgeCommand::Teleport { pos, target } => {
                let p = Vec3::from_array(pos);
                let t = Vec3::from_array(target);
                let d = (t - p).normalize_or(Vec3::NEG_Z);
                player.yaw = (-d.x).atan2(-d.z);
                player.pitch = d.y.clamp(-0.98, 0.98).asin();
                player.mode = CameraMode::FreeFly;
                tf.translation = p;
                tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
            }
            BridgeCommand::ResetDock => {
                let sp = Vec3::from_array(meta.spawn.pos);
                let lt = Vec3::from_array(meta.spawn.look_at);
                let gy = meta.sample_ground_y(sp.x, sp.z);
                player.foot_y = sp.y.max(gy);
                player.vel_y = 0.0;
                player.mode = CameraMode::Walk;
                let eye = Vec3::new(sp.x, player.foot_y + EYE_HEIGHT, sp.z);
                let d = (lt - eye).normalize_or(Vec3::NEG_Z);
                player.yaw = (-d.x).atan2(-d.z);
                player.pitch = d.y.clamp(-0.98, 0.98).asin();
                tf.translation = eye;
                tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
            }
            BridgeCommand::ToggleMode => {
                player.mode = match player.mode {
                    CameraMode::Walk => CameraMode::FreeFly,
                    CameraMode::FreeFly => {
                        let gy = meta.sample_ground_y(tf.translation.x, tf.translation.z);
                        player.foot_y = gy.max(0.35);
                        player.vel_y = 0.0;
                        CameraMode::Walk
                    }
                };
            }
            BridgeCommand::RequestBookmark => {
                let forward = tf.forward().as_vec3();
                let target = tf.translation + forward * 12.0;
                emit_bookmark(tf.translation, target);
            }
            BridgeCommand::UpdateSettings { sensitivity, fov_deg } => {
                if let Some(s) = sensitivity {
                    player.sensitivity = (s * 0.0024).clamp(0.0005, 0.008);
                }
                if let Some(fov) = fov_deg {
                    if let Projection::Perspective(ref mut p) = *proj {
                        p.fov = fov.clamp(45.0, 95.0).to_radians();
                    }
                }
            }
        }
    }

    // Pause gameplay input while pause menu, enter prompt, dialogue, or studio modal is open
    if is_ui_modal_open() {
        let _ = take_locked_mouse_delta();
        if let Ok(mut win) = window_q.get_single_mut() {
            win.cursor_options.grab_mode = CursorGrabMode::None;
            win.cursor_options.visible = true;
        }
        return;
    }

    // Toggle Walk <-> Free-Fly with Tab
    if keys.just_pressed(KeyCode::Tab) {
        player.mode = match player.mode {
            CameraMode::Walk => CameraMode::FreeFly,
            CameraMode::FreeFly => {
                let gy = meta.sample_ground_y(tf.translation.x, tf.translation.z);
                player.foot_y = gy.max(0.35);
                player.vel_y = 0.0;
                CameraMode::Walk
            }
        };
    }

    // Pure 1-to-1 Pointer Lock mouse look (raw browser movementX/movementY while locked to center)
    let look_delta = take_locked_mouse_delta();
    if look_delta != Vec2::ZERO {
        let sens = player.sensitivity;
        player.yaw -= look_delta.x * sens;
        player.pitch = (player.pitch - look_delta.y * sens).clamp(-1.38, 1.38);
    }

    // Arrow key look fallback for trackpads/keyboards
    let dt = time.delta_secs().min(0.05);
    let key_look_speed = 1.65;
    if keys.pressed(KeyCode::ArrowLeft) {
        player.yaw += key_look_speed * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        player.yaw -= key_look_speed * dt;
    }
    if keys.pressed(KeyCode::ArrowUp) {
        player.pitch = (player.pitch + key_look_speed * 0.8 * dt).clamp(-1.38, 1.38);
    }
    if keys.pressed(KeyCode::ArrowDown) {
        player.pitch = (player.pitch - key_look_speed * 0.8 * dt).clamp(-1.38, 1.38);
    }

    tf.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);

    // Movement vectors
    let flat_forward = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos()).normalize_or(Vec3::NEG_Z);
    let flat_right = Vec3::new(player.yaw.cos(), 0.0, -player.yaw.sin()).normalize_or(Vec3::X);

    let mut wish = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        wish += flat_forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        wish -= flat_forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        wish += flat_right;
    }
    if keys.pressed(KeyCode::KeyA) {
        wish -= flat_right;
    }

    let sprinting = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    match player.mode {
        CameraMode::Walk => {
            let speed = if sprinting { SPRINT_SPEED } else { WALK_SPEED };
            let move_xz = if wish.length_squared() > 0.001 {
                wish.normalize() * speed * dt
            } else {
                Vec3::ZERO
            };

            let next_x = (tf.translation.x + move_xz.x).clamp(-42.0, 42.0);
            let next_z = (tf.translation.z + move_xz.z).clamp(-42.0, 42.0);

            // Prevent walking straight into deep water unless on the Lantern Dock
            let next_ground = meta.sample_ground_y(next_x, next_z);
            let on_deck = meta.is_on_walkable_deck(next_x, next_z);
            let slope = (next_ground - player.foot_y).abs();

            if (next_ground >= 0.12 || on_deck) && slope < 2.2 {
                tf.translation.x = next_x;
                tf.translation.z = next_z;
            } else {
                // Try sliding along X or Z independently so cliffs & dock edges feel smooth
                let gx = meta.sample_ground_y(next_x, tf.translation.z);
                if (gx >= 0.12 || meta.is_on_walkable_deck(next_x, tf.translation.z))
                    && (gx - player.foot_y).abs() < 2.2
                {
                    tf.translation.x = next_x;
                }
                let gz = meta.sample_ground_y(tf.translation.x, next_z);
                if (gz >= 0.12 || meta.is_on_walkable_deck(tf.translation.x, next_z))
                    && (gz - player.foot_y).abs() < 2.2
                {
                    tf.translation.z = next_z;
                }
            }

            let cur_ground = meta.sample_ground_y(tf.translation.x, tf.translation.z);

            if player.grounded && keys.just_pressed(KeyCode::Space) {
                player.vel_y = 5.4;
                player.grounded = false;
            }

            player.vel_y -= 14.5 * dt;
            player.foot_y += player.vel_y * dt;

            if player.foot_y <= cur_ground {
                player.foot_y = cur_ground;
                player.vel_y = 0.0;
                player.grounded = true;
            } else if player.grounded && (player.foot_y - cur_ground).abs() < 0.8 {
                player.foot_y = cur_ground;
            }

            // Gentle cozy head-bob while walking
            let moving = move_xz.length_squared() > 0.00001 && player.grounded;
            if moving {
                player.bob_phase += dt * if sprinting { 11.5 } else { 7.8 };
            }
            let bob = if moving {
                player.bob_phase.sin() * 0.042
            } else {
                0.0
            };

            tf.translation.y = player.foot_y + EYE_HEIGHT + bob;
        }
        CameraMode::FreeFly => {
            let speed = if sprinting { FLY_FAST_SPEED } else { FLY_SPEED };
            let look_forward = tf.forward().as_vec3();
            let mut fly_dir = Vec3::ZERO;
            if keys.pressed(KeyCode::KeyW) {
                fly_dir += look_forward;
            }
            if keys.pressed(KeyCode::KeyS) {
                fly_dir -= look_forward;
            }
            if keys.pressed(KeyCode::KeyD) {
                fly_dir += flat_right;
            }
            if keys.pressed(KeyCode::KeyA) {
                fly_dir -= flat_right;
            }
            if keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::KeyR) {
                fly_dir += Vec3::Y;
            }
            if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyQ) {
                fly_dir -= Vec3::Y;
            }
            if fly_dir.length_squared() > 0.001 {
                tf.translation += fly_dir.normalize() * speed * dt;
            }
            tf.translation.y = tf.translation.y.clamp(0.45, 75.0);
        }
    }

    // Check nearest interactable landmark / Mara
    let mut best: Option<(f32, &str, &str)> = None;
    for item in &meta.interactables {
        let p = Vec3::from_array(item.pos);
        let d = tf.translation.distance(p);
        if d <= item.radius {
            if best.map_or(true, |(bd, _, _)| d < bd) {
                best = Some((d, item.id.as_str(), item.name.as_str()));
            }
        }
    }
    interact.nearby_id = best.map(|(_, id, _)| id.to_string());
    interact.nearby_name = best.map(|(_, _, name)| name.to_string());

    // Press E to interact with nearby landmark / Mara
    if keys.just_pressed(KeyCode::KeyE) {
        if let Some(id) = &interact.nearby_id {
            emit_interact(id);
        }
    }

    // Press C to save exact camera bookmark to kora for Blender Cycles rendering!
    if keys.just_pressed(KeyCode::KeyC) {
        let forward = tf.forward().as_vec3();
        let target = tf.translation + forward * 12.0;
        emit_bookmark(tf.translation, target);
    }

    // Push HUD telemetry at ~10 Hz to HTML overlay
    interact.hud_timer += dt;
    if interact.hud_timer >= 0.1 {
        interact.hud_timer = 0.0;
        let forward = tf.forward().as_vec3();
        let target = tf.translation + forward * 12.0;
        push_hud_state(
            player.mode,
            tf.translation,
            target,
            interact.nearby_id.as_deref(),
            interact.nearby_name.as_deref(),
        );
    }
}

enum BridgeCommand {
    Teleport { pos: [f32; 3], target: [f32; 3] },
    ResetDock,
    ToggleMode,
    RequestBookmark,
    UpdateSettings { sensitivity: Option<f32>, fov_deg: Option<f32> },
}

#[cfg(target_arch = "wasm32")]
fn take_locked_mouse_delta() -> Vec2 {
    let Some(win) = web_sys::window() else {
        return Vec2::ZERO;
    };
    let kx = wasm_bindgen::JsValue::from_str("__MINDTIDE_LOOK_DX__");
    let ky = wasm_bindgen::JsValue::from_str("__MINDTIDE_LOOK_DY__");
    let dx = js_sys::Reflect::get(&win, &kx)
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32;
    let dy = js_sys::Reflect::get(&win, &ky)
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32;
    let _ = js_sys::Reflect::set(&win, &kx, &wasm_bindgen::JsValue::from_f64(0.0));
    let _ = js_sys::Reflect::set(&win, &ky, &wasm_bindgen::JsValue::from_f64(0.0));
    Vec2::new(dx, dy)
}

#[cfg(not(target_arch = "wasm32"))]
fn take_locked_mouse_delta() -> Vec2 {
    Vec2::ZERO
}

#[cfg(target_arch = "wasm32")]
fn is_ui_modal_open() -> bool {
    let Some(win) = web_sys::window() else { return false };
    js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__MINDTIDE_MODAL_OPEN__"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn is_ui_modal_open() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
fn poll_bridge_command() -> Option<BridgeCommand> {
    let win = web_sys::window()?;
    let key = wasm_bindgen::JsValue::from_str("__MINDTIDE_CMD__");
    let val = js_sys::Reflect::get(&win, &key).ok()?;
    let cmd_str = val.as_string()?;
    let _ = js_sys::Reflect::set(&win, &key, &wasm_bindgen::JsValue::NULL);

    #[derive(serde::Deserialize)]
    #[serde(tag = "type")]
    enum RawCmd {
        #[serde(rename = "teleport")]
        Teleport { pos: [f32; 3], target: [f32; 3] },
        #[serde(rename = "reset_dock")]
        ResetDock,
        #[serde(rename = "toggle_mode")]
        ToggleMode,
        #[serde(rename = "bookmark")]
        Bookmark,
        #[serde(rename = "settings")]
        Settings { sensitivity: Option<f32>, fov_deg: Option<f32> },
    }

    match serde_json::from_str::<RawCmd>(&cmd_str).ok()? {
        RawCmd::Teleport { pos, target } => Some(BridgeCommand::Teleport { pos, target }),
        RawCmd::ResetDock => Some(BridgeCommand::ResetDock),
        RawCmd::ToggleMode => Some(BridgeCommand::ToggleMode),
        RawCmd::Bookmark => Some(BridgeCommand::RequestBookmark),
        RawCmd::Settings { sensitivity, fov_deg } => {
            Some(BridgeCommand::UpdateSettings { sensitivity, fov_deg })
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn poll_bridge_command() -> Option<BridgeCommand> {
    None
}

#[cfg(target_arch = "wasm32")]
fn push_hud_state(
    mode: CameraMode,
    pos: Vec3,
    target: Vec3,
    nearby_id: Option<&str>,
    nearby_name: Option<&str>,
) {
    let Some(win) = web_sys::window() else { return };
    let Ok(func_val) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__mindtideHud")) else {
        return;
    };
    let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(func_val) else {
        return;
    };
    let payload = serde_json::json!({
        "mode": if mode == CameraMode::Walk { "Walk" } else { "Free-Fly" },
        "pos": [pos.x, pos.y, pos.z],
        "target": [target.x, target.y, target.z],
        "nearby_id": nearby_id,
        "nearby_name": nearby_name,
    });
    let _ = func.call1(&win, &wasm_bindgen::JsValue::from_str(&payload.to_string()));
}

#[cfg(not(target_arch = "wasm32"))]
fn push_hud_state(_: CameraMode, _: Vec3, _: Vec3, _: Option<&str>, _: Option<&str>) {}

#[cfg(target_arch = "wasm32")]
fn emit_interact(id: &str) {
    let Some(win) = web_sys::window() else { return };
    if let Ok(func_val) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__mindtideInteract")) {
        if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(func_val) {
            let _ = func.call1(&win, &wasm_bindgen::JsValue::from_str(id));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn emit_interact(id: &str) {
    info!("Interacted with {id}");
}

#[cfg(target_arch = "wasm32")]
fn emit_bookmark(pos: Vec3, target: Vec3) {
    let Some(win) = web_sys::window() else { return };
    if let Ok(func_val) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__mindtideBookmark")) {
        if let Ok(func) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(func_val) {
            let payload = serde_json::json!({
                "pos": [pos.x, pos.y, pos.z],
                "target": [target.x, target.y, target.z],
            });
            let _ = func.call1(&win, &wasm_bindgen::JsValue::from_str(&payload.to_string()));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn emit_bookmark(pos: Vec3, target: Vec3) {
    info!("Camera bookmark: pos={pos:?} target={target:?}");
}
