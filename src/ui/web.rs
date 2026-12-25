//! The browser end. The page calls the two exported functions; the game calls
//! `window.mindtideOnEvent(json)`.

use bevy::prelude::*;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

use crate::messages::{ToGame, ToUi};
use crate::player::PlayerIntent;
use crate::state::PanelOpen;

thread_local! {
    // A queue, so two requests in the same frame both arrive.
    static INBOX: RefCell<Vec<ToGame>> = const { RefCell::new(Vec::new()) };
    static LOOK: RefCell<Vec2> = const { RefCell::new(Vec2::ZERO) };
}

/// A `ToGame` message as JSON. Returns false if it was not understood.
#[wasm_bindgen]
pub fn mindtide_send(json: &str) -> bool {
    match serde_json::from_str(json) {
        Ok(message) => {
            INBOX.with_borrow_mut(|inbox| inbox.push(message));
            true
        }
        Err(err) => {
            error!("ignored a request from the page: {err}: {json}");
            false
        }
    }
}

/// Mouse movement in pixels while the pointer is locked.
#[wasm_bindgen]
pub fn mindtide_look(dx: f32, dy: f32) {
    LOOK.with_borrow_mut(|look| *look += Vec2::new(dx, dy));
}

pub struct WebUiPlugin;

impl Plugin for WebUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, receive).add_systems(Last, send);
    }
}

fn receive(
    mut requests: MessageWriter<ToGame>,
    mut intent: ResMut<PlayerIntent>,
    panel: Res<PanelOpen>,
) {
    for message in INBOX.take() {
        requests.write(message);
    }
    let look = LOOK.take();
    if !panel.0 {
        intent.turn(look);
    }
}

fn send(mut events: MessageReader<ToUi>, mut listener: Local<Option<js_sys::Function>>) {
    if events.is_empty() {
        return;
    }
    if listener.is_none() {
        *listener = web_sys::window()
            .and_then(|w| js_sys::Reflect::get(&w, &"mindtideOnEvent".into()).ok())
            .and_then(|f| f.dyn_into().ok());
    }
    let Some(listener) = &*listener else { return };
    for event in events.read() {
        if let Ok(json) = serde_json::to_string(event) {
            let _ = listener.call1(&JsValue::NULL, &json.into());
        }
    }
}
