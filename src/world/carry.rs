//! What one carries stays with one: over leaving the game and over another area. The page of the bag says once what that was
//! (`ToGame::Carry`), and is told whenever it is something else (`ToUi::Carries`). How a thing is taken and held: `in_hand.rs`.

use bevy::prelude::*;

use super::in_hand::{Carried, Place};
use crate::messages::{ToGame, ToUi};
use crate::state::AppState;

pub struct CarryPlugin;

impl Plugin for CarryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Carries>().add_systems(Update, carry.run_if(in_state(AppState::Playing)));
    }
}

#[derive(Resource, Default)]
struct Carries {
    /// Carried by right, but not there yet: its file is still read, or its peg does not stand.
    owed: Vec<String>,
    /// Those that were on one a moment ago.
    had: Vec<String>,
    /// Before anybody has said what was carried, nothing is told: an empty bag would be saved over the full one.
    asked: bool,
    told: Option<(Vec<String>, Option<String>)>,
}

fn carry(mut asks: MessageReader<ToGame>, mut carries: ResMut<Carries>, mut things: Query<&mut Carried>, mut ui: MessageWriter<ToUi>) {
    let carries = &mut *carries;
    for ask in asks.read() {
        if let ToGame::Carry { what } = ask {
            carries.asked = true;
            carries.owed.extend(what.iter().cloned());
        }
    }
    // What went with its area comes again with the next.
    let gone = carries.had.iter().filter(|n| !things.iter().any(|t| t.name == n.as_str())).cloned();
    carries.owed.extend(gone);
    carries.owed.sort();
    carries.owed.dedup();
    for mut thing in &mut things {
        let Some(at) = carries.owed.iter().position(|n| n == thing.name) else { continue };
        if thing.place != Place::Rack {
            carries.owed.remove(at);
        } else if thing.rack.is_some() {
            carries.owed.remove(at);
            thing.place = Place::Belt;
        }
    }
    let mut had: Vec<(usize, String)> = things.iter().filter(|t| t.place != Place::Rack).map(|t| (t.one, t.name.into())).collect();
    had.sort();
    carries.had = had.into_iter().map(|t| t.1).collect();
    if !carries.asked {
        return;
    }
    let hand = things.iter().find(|t| t.place == Place::Hand).map(|t| t.name.to_owned());
    let now = (carries.had.iter().chain(&carries.owed).cloned().collect(), hand);
    if carries.told.as_ref() != Some(&now) {
        ui.write(ToUi::Carries { what: now.0.clone(), hand: now.1.clone() });
        carries.told = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> App {
        let mut app = App::new();
        app.add_message::<ToGame>().add_message::<ToUi>().init_resource::<Carries>().add_systems(Update, carry);
        app
    }

    fn told(app: &mut App) -> Option<(Vec<String>, Option<String>)> {
        app.update();
        app.world_mut().resource_mut::<Messages<ToUi>>().drain().filter_map(|m| if let ToUi::Carries { what, hand } = m { Some((what, hand)) } else { None }).last()
    }

    fn place(app: &App, thing: Entity) -> Place {
        app.world().get::<Carried>(thing).unwrap().place
    }

    #[test]
    fn what_was_carried_is_carried_again_as_soon_as_it_is_there() {
        let mut app = game();
        assert!(told(&mut app).is_none(), "nothing is told before the bag was");
        app.world_mut().write_message(ToGame::Carry { what: vec!["Axe".into()] });
        assert_eq!(told(&mut app).unwrap().0, ["Axe"]);
        let axe = app.world_mut().spawn(Carried::new("Axe", 1, None)).id();
        let sword = app.world_mut().spawn(Carried::new("Sword", 0, Some(default()))).id();
        assert!(told(&mut app).is_none());
        assert_eq!((place(&app, axe), place(&app, sword)), (Place::Rack, Place::Rack));
        app.world_mut().get_mut::<Carried>(axe).unwrap().rack = Some(default());
        assert!(told(&mut app).is_none(), "nothing has changed for the bag");
        assert_eq!((place(&app, axe), place(&app, sword)), (Place::Belt, Place::Rack));
        // Laid down it stays down.
        app.world_mut().get_mut::<Carried>(axe).unwrap().place = Place::Rack;
        assert!(told(&mut app).unwrap().0.is_empty());
        assert!(told(&mut app).is_none());
        assert_eq!(place(&app, axe), Place::Rack);
    }

    #[test]
    fn it_goes_along_into_another_area() {
        let mut app = game();
        app.world_mut().write_message(ToGame::Carry { what: vec![] });
        let sword = app.world_mut().spawn(Carried::new("Sword", 0, Some(default()))).id();
        told(&mut app);
        app.world_mut().get_mut::<Carried>(sword).unwrap().place = Place::Hand;
        assert_eq!(told(&mut app).unwrap(), (vec!["Sword".into()], Some("Sword".into())));
        app.world_mut().despawn(sword);
        assert_eq!(told(&mut app).unwrap(), (vec!["Sword".into()], None));
        let again = app.world_mut().spawn(Carried::new("Sword", 0, Some(default()))).id();
        told(&mut app);
        assert_eq!(place(&app, again), Place::Belt);
    }
}
