//! Whoever else is in the world: other games, joined to this one over the network (`crate::company`). Here what one does
//! oneself is told to them, and what they tell is drawn: a plain figure where each stands, turned the way they look.
//!
//! For now that is all of it. Everybody still has a world of their own: a barrel one of them rolls lies still for the others,
//! and so do doors, the boat and the ship. Only the host's hour and night count for all. Switch `company`; the console's
//! `host`, `join`, `leave` and `who`.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::day::Now;
use super::painted::{Painted, dressed};
use crate::area::{CurrentArea, InArea};
use crate::company::{Link, News, PORT, Said, line::Line, relay::Relay, wire};
use crate::messages::{Meet, ToGame, ToUi};
use crate::player::motion::Motion;
use crate::player::{MoveMode, Player, PlayerCamera};
use crate::state::AppState;
use crate::switches::Switches;

/// Where one is, is told so many times a second.
const TELLS: f32 = 15.0;
/// The host's hour, and a sign of life from everybody, every so many seconds.
const NOW_AND_THEN: f32 = 2.0;
/// Whoever has not said where they are for this long is not drawn.
const STALE: f32 = 5.0;
/// A figure is where it was told to be after about a tenth of a second: smooth between two tellings, and not far behind.
const FOLLOWS: f32 = 14.0;
/// Further than this between two tellings was no walk: there at once.
const LEAP: f32 = 12.0;
/// An hour that differs by more than this from the host's is set by it: three minutes of the world's time.
const APART: f32 = 0.05;

const TALL: f32 = 1.74;
const WIDE: f32 = 0.21;
const HEAD: f32 = 0.115;

/// Somebody else, as last heard of.
struct Other {
    name: String,
    area: String,
    feet: Vec3,
    turn: f32,
    nod: f32,
    mode: String,
    low: bool,
    /// Seconds since they said where they are; nobody has yet, if this is none.
    since: Option<f32>,
}

impl Other {
    fn called(name: String) -> Self {
        Self { name, area: String::new(), feet: Vec3::ZERO, turn: 0.0, nod: 0.0, mode: String::new(), low: false, since: None }
    }

    fn here(&self, area: &str) -> bool {
        self.area == area && self.since.is_some_and(|s| s < STALE)
    }
}

#[derive(Resource, Default)]
struct Company {
    link: Option<Link>,
    /// Whether the other end has answered yet.
    stands: bool,
    others: HashMap<u32, Other>,
    told: f32,
    now_and_then: f32,
}

impl Company {
    fn alone(&mut self) {
        *self = Self::default();
    }
}

/// The figure of the guest of that number.
#[derive(Component)]
struct Figure(u32);

/// Its head, which nods.
#[derive(Component)]
struct Head;

pub struct GuestsPlugin;

impl Plugin for GuestsPlugin {
    fn build(&self, app: &mut App) {
        let linked = |company: Res<Company>| company.link.is_some();
        app.init_resource::<Company>().add_systems(Update, (asked, (hear, tell, draw).chain().run_if(linked)).chain());
        app.add_systems(Update, clear.run_if(|company: Res<Company>, figures: Query<(), With<Figure>>| company.link.is_none() && !figures.is_empty()));
    }
}

/// What this computer is called: so the others know who it is without anybody typing anything.
fn own_name() -> String {
    let named = std::env::var("MINDTIDE_NAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok());
    wire::clean(&named.unwrap_or_default())
}

fn asked(mut asks: MessageReader<ToGame>, mut company: ResMut<Company>, switches: Res<Switches>, player: Query<&Motion, With<Player>>, area: Option<Res<CurrentArea>>, mut ui: MessageWriter<ToUi>) {
    for ask in asks.read() {
        let ToGame::Company { ask } = ask else { continue };
        let said: Result<String, String> = if !switches.on("company") {
            Err("Company is switched off.".into())
        } else {
            match ask {
                Meet::Host { .. } | Meet::Join { .. } if company.link.is_some() => Err("You are in company already: leave first.".into()),
                Meet::Host { port } => Relay::open(port.unwrap_or(PORT), &own_name()).map(|relay| {
                    let port = relay.port();
                    (company.link, company.stands) = (Some(Link::Host(relay)), true);
                    format!("Others can join {}:{port} now.", own_name())
                }),
                Meet::Join { at } => {
                    company.link = Some(Link::Guest(Line::join(at, &own_name())));
                    Ok(format!("Looking for {at}."))
                }
                Meet::Leave if company.link.is_none() => Err("You are alone as it is.".into()),
                Meet::Leave => {
                    company.alone();
                    Ok("You are alone again.".into())
                }
                Meet::Who => Ok(who(&company, player.single().ok().map(|m| m.pos), area.as_deref().map(|a| a.id.as_str()))),
            }
        };
        let ok = said.is_ok();
        ui.write(ToUi::Answer { text: said.unwrap_or_else(|why| why), ok });
    }
}

/// The others by name, with how far off each is, or where else.
fn who(company: &Company, me: Option<Vec3>, area: Option<&str>) -> String {
    let Some(link) = &company.link else { return "You are alone. host lets others in, join goes to somebody.".into() };
    if !company.stands {
        return "Still looking for the host.".into();
    }
    let mut lines: Vec<String> = company
        .others
        .values()
        .map(|other| match (me, area) {
            _ if other.since.is_none_or(|s| s >= STALE) => format!("{} is on the way", other.name),
            (Some(me), Some(area)) if other.area == area => format!("{}, {:.0} m off", other.name, (other.feet - me).length()),
            _ => format!("{}, in {}", other.name, other.area),
        })
        .collect();
    lines.sort();
    match (lines.is_empty(), link.hosts()) {
        (true, true) => "Nobody has joined yet.".into(),
        (true, false) => "Nobody but you.".into(),
        _ => lines.join("\n"),
    }
}

/// The smallest turn that leads from one angle to another.
fn turn_to(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// How far two hours are apart, the short way round midnight.
fn hours_apart(a: f32, b: f32) -> f32 {
    let gap = (a - b).rem_euclid(24.0);
    gap.min(24.0 - gap)
}

fn hear(mut company: ResMut<Company>, time: Res<Time>, now: Option<Res<Now>>, mut game: MessageWriter<ToGame>, mut ui: MessageWriter<ToUi>) {
    let dt = time.delta_secs();
    for other in company.others.values_mut() {
        other.since = other.since.map(|s| s + dt);
    }
    let Some(link) = &company.link else { return };
    let (hosts, news) = (link.hosts(), link.hear());
    for news in news {
        match news {
            News::Lost(why) => {
                company.alone();
                ui.write(ToUi::Answer { text: why, ok: false });
                return;
            }
            News::Said(Said::Welcome { name, .. }) => {
                company.stands = true;
                company.others.insert(0, Other::called(name.clone()));
                ui.write(ToUi::Answer { text: format!("You are with {name}."), ok: true });
            }
            News::Said(Said::Named { id, name }) => {
                ui.write(ToUi::Answer { text: format!("{name} is here."), ok: true });
                company.others.insert(id, Other::called(name));
            }
            News::Said(Said::At { id, area, feet, turn, nod, mode, low }) => {
                if let Some(other) = company.others.get_mut(&id) {
                    (other.area, other.feet, other.turn, other.nod, other.mode, other.low, other.since) = (area, Vec3::from(feet), turn, nod.clamp(-1.5, 1.5), mode, low, Some(0.0));
                }
            }
            News::Said(Said::Gone { id }) => {
                if let Some(other) = company.others.remove(&id) {
                    ui.write(ToUi::Answer { text: format!("{} has gone.", other.name), ok: true });
                }
            }
            // The host's hour is everybody's. Both said at once, it is there without sweeping round: `day.rs`.
            News::Said(Said::Clock { hour, day }) => {
                if !hosts && now.as_ref().is_some_and(|now| now.day != day || hours_apart(now.hour, hour) > APART) {
                    game.write(ToGame::Clock { hour: Some(hour), minutes: None, day: Some(day) });
                }
            }
            News::Said(Said::Hello { .. } | Said::No { .. } | Said::Alive) => {}
        }
    }
}

fn tell(
    mut company: ResMut<Company>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    player: Query<(&Motion, &MoveMode), With<Player>>,
    eye: Query<&GlobalTransform, With<PlayerCamera>>,
    area: Option<Res<CurrentArea>>,
    now: Option<Res<Now>>,
) {
    let dt = time.delta_secs();
    company.told += dt;
    company.now_and_then += dt;
    let (tells, now_and_then) = (company.told >= 1.0 / TELLS, company.now_and_then >= NOW_AND_THEN);
    let Some(link) = company.link.as_ref().filter(|_| company.stands) else { return };
    if now_and_then {
        link.say(&Said::Alive);
        if let (true, Some(now)) = (link.hosts(), &now) {
            link.say(&Said::Clock { hour: now.hour.clamp(0.0, 24.0), day: now.day });
        }
    }
    if let (true, AppState::Playing, Ok((motion, mode)), Ok(eye), Some(area)) = (tells, state.get(), player.single(), eye.single(), &area) {
        let looks = eye.forward();
        link.say(&Said::At {
            id: 0,
            area: area.id.clone(),
            feet: (motion.pos - Vec3::Y * motion.half()).to_array(),
            turn: looks.x.atan2(looks.z),
            nod: looks.y.clamp(-1.0, 1.0).asin(),
            mode: mode.label().into(),
            low: motion.low,
        });
    }
    if tells {
        company.told = 0.0;
    }
    if now_and_then {
        company.now_and_then = 0.0;
    }
}

/// A colour of one's own for each number, none of them loud.
fn cloth(id: u32) -> Color {
    Color::hsl((id as f32 * 137.5 + 28.0).rem_euclid(360.0), 0.32, 0.42)
}

fn draw(
    mut commands: Commands,
    company: Res<Company>,
    time: Res<Time>,
    area: Option<Res<CurrentArea>>,
    mut figures: Query<(Entity, &Figure, &mut Transform, &Children), Without<Head>>,
    mut heads: Query<&mut Transform, With<Head>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut painted: ResMut<Assets<Painted>>,
) {
    let Some(area) = area else { return };
    let share = 1.0 - (-FOLLOWS * time.delta_secs()).exp();
    let mut drawn = Vec::new();
    for (entity, figure, mut at, parts) in &mut figures {
        let Some(other) = company.others.get(&figure.0).filter(|o| o.here(&area.id)) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.push(figure.0);
        let gap = other.feet - at.translation;
        at.translation = if gap.length() > LEAP { other.feet } else { at.translation + gap * share };
        let (turn, _, _) = at.rotation.to_euler(EulerRot::YXZ);
        at.rotation = Quat::from_rotation_y(turn + turn_to(turn, other.turn) * share);
        // Whoever crouches is as much lower as oneself would be.
        let low = if other.low { 0.68 } else { 1.0 };
        at.scale.y += (low - at.scale.y) * share;
        for part in parts.iter() {
            if let Ok(mut head) = heads.get_mut(part) {
                let (_, nod, _) = head.rotation.to_euler(EulerRot::YXZ);
                // Looking up turns the face up: that is backwards round x, for a face that looks along +z.
                head.rotation = Quat::from_rotation_x(nod + (-other.nod - nod) * share);
            }
        }
    }
    for (id, other) in company.others.iter().filter(|(id, o)| o.here(&area.id) && !drawn.contains(*id)) {
        let paint = |colour: Color, rough: f32| dressed("PaintCloth", StandardMaterial { base_color: colour, perceptual_roughness: rough, reflectance: 0.25, ..default() }, &area);
        let (coat, skin, dark) = (painted.add(paint(cloth(*id), 0.85)), painted.add(paint(Color::srgb(0.62, 0.47, 0.38), 0.6)), painted.add(paint(Color::srgb(0.05, 0.05, 0.06), 0.4)));
        let trunk = TALL - 2.0 * HEAD - 0.04;
        let whole = commands
            .spawn((Name::new(format!("Guest_{}", other.name)), Figure(*id), Transform::from_translation(other.feet).with_rotation(Quat::from_rotation_y(other.turn)), Visibility::default(), InArea))
            .id();
        commands.spawn((Name::new("Guest_Body"), Mesh3d(meshes.add(Capsule3d::new(WIDE, trunk - 2.0 * WIDE))), MeshMaterial3d(coat), Transform::from_xyz(0.0, trunk * 0.5, 0.0), ChildOf(whole)));
        let head = commands.spawn((Name::new("Guest_Head"), Head, Mesh3d(meshes.add(Sphere::new(HEAD))), MeshMaterial3d(skin), Transform::from_xyz(0.0, TALL - HEAD, 0.0), ChildOf(whole))).id();
        // Dark glasses: so that one sees from any side which way somebody looks.
        commands.spawn((Name::new("Guest_Glasses"), Mesh3d(meshes.add(Cuboid::new(HEAD * 1.7, HEAD * 0.42, HEAD * 0.6))), MeshMaterial3d(dark), Transform::from_xyz(0.0, HEAD * 0.18, HEAD * 0.78), ChildOf(head)));
    }
}

/// Alone again: nobody is left standing.
fn clear(mut commands: Commands, figures: Query<Entity, With<Figure>>) {
    figures.iter().for_each(|figure| commands.entity(figure).despawn());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_goes_the_short_way() {
        use std::f32::consts::PI;
        assert!((turn_to(3.0, -3.0) - (2.0 * PI - 6.0)).abs() < 1e-5);
        assert!((turn_to(-3.0, 3.0) + (2.0 * PI - 6.0)).abs() < 1e-5);
        assert!((turn_to(0.2, 0.5) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn midnight_is_no_gap() {
        assert!((hours_apart(23.99, 0.01) - 0.02).abs() < 1e-4);
        assert!((hours_apart(6.0, 18.0) - 12.0).abs() < 1e-4);
    }

    #[test]
    fn who_says_how_far_and_where() {
        let mut company = Company::default();
        assert!(who(&company, None, None).starts_with("You are alone"));
        company.link = Some(Link::Host(Relay::open(0, "kora").unwrap()));
        company.stands = true;
        assert_eq!(who(&company, None, None), "Nobody has joined yet.");
        let near = Other { area: "cove".into(), feet: Vec3::new(3.0, 0.0, 4.0), since: Some(0.1), ..Other::called("zion".into()) };
        let away = Other { area: "island".into(), since: Some(0.1), ..Other::called("rhea".into()) };
        company.others.extend([(1, near), (2, away), (3, Other::called("new".into()))]);
        assert_eq!(who(&company, Some(Vec3::ZERO), Some("cove")), "new is on the way\nrhea, in island\nzion, 5 m off");
    }
}
