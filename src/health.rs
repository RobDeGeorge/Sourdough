//! Health: how well a body is, and what does it harm. Belongs to the kit: it knows nothing of the island, nor of who plays.
//!
//! To join: put `Health` on a body, and write `Harm` when something hurts it. Whoever minds that somebody is at the end reads
//! `Down` and decides what it means: here one wakes up again (`player/harm.rs`), another game may be lost by it.
//! The numbers are in `assets/feel.json`, under `health.`.

use bevy::prelude::*;

use crate::feel::Feel;

/// All one can have.
const WELL: f32 = 100.0;

/// What did it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fall,
    Shot,
    Fire,
    Blast,
    /// In something that ran into something.
    Crash,
    /// Asked for on the Dev page.
    Trial,
}

#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Health {
    now: f32,
    /// Seconds since the last harm.
    quiet: f32,
    /// Nothing harms it just now.
    pub spared: bool,
    /// At a page or a menu: nothing hurts but what was asked for there, the Dev page's trial.
    pub away: bool,
}

impl Default for Health {
    fn default() -> Self {
        Self { now: WELL, quiet: 0.0, spared: false, away: false }
    }
}

impl Health {
    /// 1 is well, 0 the end.
    pub fn left(&self) -> f32 {
        self.now / WELL
    }

    /// Whether this was the last it could bear.
    fn suffer(&mut self, much: f32) -> bool {
        if self.spared || self.now <= 0.0 || !(much > 0.0) {
            return false;
        }
        (self.now, self.quiet) = ((self.now - much).max(0.0), 0.0);
        self.now == 0.0
    }

    /// Whoever is at the end stays there until somebody makes them well.
    /// By itself it gets no better than `alone`; whoever has more keeps that.
    fn rest(&mut self, secs: f32, peace: f32, whole: f32, alone: f32) {
        self.quiet += secs;
        if self.now > 0.0 && self.now < alone && self.quiet >= peace {
            self.now = (self.now + WELL / whole.max(0.1) * secs).min(alone.min(WELL));
        }
    }

    /// Whoever is at the end is past it.
    fn mends(&mut self, much: f32) {
        if self.now > 0.0 && much > 0.0 {
            self.now = (self.now + much).min(WELL);
        }
    }
}

/// Something hurts a body, by so many of its hundred.
#[derive(Message, Debug, Clone, Copy)]
pub struct Harm {
    pub on: Entity,
    pub much: f32,
    pub kind: Kind,
    /// Where it came from, if that is anywhere.
    pub from: Option<Vec3>,
}

/// On a thing: so many of a hundred it heals, all of it. Who may use it and how is its own affair, and it writes `Heal`.
#[derive(Component, Debug, Clone, Copy)]
pub struct Heals(pub f32);

/// Something does a body good, by so many of its hundred.
#[derive(Message, Debug, Clone, Copy)]
pub struct Heal {
    pub on: Entity,
    pub much: f32,
}

/// Somebody has nothing left.
#[derive(Message, Debug, Clone, Copy)]
pub struct Down(pub Entity);

pub struct HealthPlugin;

impl Plugin for HealthPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Harm>().add_message::<Heal>().add_message::<Down>().add_systems(Update, live);
    }
}

pub fn live(time: Res<Time>, feel: Res<Feel>, mut harms: MessageReader<Harm>, mut heals: MessageReader<Heal>, mut all: Query<&mut Health>, mut down: MessageWriter<Down>) {
    let (peace, whole, alone) = (feel.get("health.peace", 5.0), feel.get("health.heals", 8.0), feel.get("health.alone", 33.0));
    for mut one in &mut all {
        // Whoever is well stays unchanged, so that nobody has to look.
        if one.now < WELL {
            one.rest(time.delta_secs(), peace, whole, alone);
        }
    }
    for heal in heals.read() {
        if let Ok(mut one) = all.get_mut(heal.on) {
            one.mends(heal.much);
        }
    }
    let hurts = feel.get("health.hurts", 1.0);
    for harm in harms.read() {
        if let Ok(mut one) = all.get_mut(harm.on)
            && (!one.away || harm.kind == Kind::Trial)
        {
            let had = one.now;
            if one.suffer(harm.much * hurts) {
                down.write(Down(harm.on));
            }
            if one.now < had {
                info!("harm by {:?}: {had:.0} to {:.0}", harm.kind, one.now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_heals_after_some_peace_and_not_from_the_end() {
        let mut one = Health::default();
        assert!(!one.suffer(90.0));
        (0..49).for_each(|_| one.rest(0.1, 5.0, 8.0, 33.0));
        assert_eq!(one.left(), 0.1);
        (0..100).for_each(|_| one.rest(0.1, 5.0, 8.0, 33.0));
        assert_eq!(one.left(), 0.33, "by itself only a third");
        one.mends(50.0);
        (0..100).for_each(|_| one.rest(0.1, 5.0, 8.0, 33.0));
        assert_eq!(one.left(), 0.83, "what was drunk stays");
        one.mends(50.0);
        assert_eq!(one.left(), 1.0);
        assert!(one.suffer(500.0) && !one.suffer(500.0), "the end comes once");
        (0..900).for_each(|_| one.rest(0.1, 5.0, 8.0, 33.0));
        one.mends(50.0);
        assert_eq!(one.left(), 0.0);
    }

    #[test]
    fn at_a_page_only_the_trial_hurts() {
        let mut app = App::new();
        app.add_message::<Harm>().add_message::<Heal>().add_message::<Down>().init_resource::<Time>().insert_resource(Feel::default()).add_systems(Update, live);
        let on = app.world_mut().spawn(Health { away: true, ..default() }).id();
        let mut left = |away: bool, kind: Kind| {
            app.world_mut().get_mut::<Health>(on).unwrap().away = away;
            app.world_mut().write_message(Harm { on, much: 20.0, kind, from: None });
            app.update();
            (app.world().get::<Health>(on).unwrap().left() * 100.0).round()
        };
        assert_eq!((left(true, Kind::Fall), left(true, Kind::Trial), left(false, Kind::Fall)), (100.0, 80.0, 60.0));
    }

    #[test]
    fn whoever_is_spared_loses_nothing() {
        let mut one = Health { spared: true, ..default() };
        assert!(!one.suffer(500.0) && !one.suffer(f32::NAN));
        assert_eq!(one.left(), 1.0);
    }
}
