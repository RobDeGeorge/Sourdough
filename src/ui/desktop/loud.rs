//! How loud it is: the slider, what was tuned while playing, and softer under the menu.

use bevy::prelude::*;

use super::Panel;
use super::keep::Kept;
use super::talk::Talk;
use crate::feel::Feel;
use crate::ui::sound::Loudness;

pub struct LoudPlugin;

impl Plugin for LoudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Loudness>().add_systems(Update, set.after(super::press_keys));
    }
}

fn set(kept: Res<Kept>, panel: Res<Panel>, talk: Res<Talk>, feel: Option<Res<Feel>>, mut loudness: ResMut<Loudness>) {
    // Whoever types a note or a command still hears the sea, as on the page.
    let hushed = !matches!(*panel, Panel::None | Panel::Note | Panel::Console | Panel::Claude);
    let mut tuned: std::collections::HashMap<String, f32> = talk.sounds.as_object().into_iter().flatten().filter_map(|(name, by)| Some((name.clone(), by.as_f64()? as f32))).collect();
    // By the sliders in the settings and on the Dev page, times what was tuned from outside.
    let by = |name: &str| feel.as_ref().map_or(1.0, |f| f.get(name, 1.0));
    *tuned.entry("sea".into()).or_insert(1.0) *= by("sound.sea") * kept.sea / 100.0;
    *tuned.entry("skimmer".into()).or_insert(1.0) *= by("sound.skimmer");
    *tuned.entry("echo".into()).or_insert(1.0) *= by("sound.echo in rooms");
    loudness.set_if_neq(Loudness { volume: kept.volume / 100.0, tuned, hushed, menu: kept.menu_sounds });
}
