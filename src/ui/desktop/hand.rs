//! A hand that works the character page as somebody would, by the same keys and the same mouse, looks whether what should
//! happen does, and writes down how long every picture took meanwhile. Only in the walking program, for scripts/people_hand.py:
//! `MINDTIDE_HAND=first` makes two people and goes; `MINDTIDE_HAND=again` looks, after a new start, whether they are still there.

use std::time::Instant;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::touch::TouchPhase;
use bevy::window::WindowResolution;

use super::super::curtain::Waiting;
use super::*;

type Step = Box<dyn FnMut(&mut World, u32) -> bool + Send + Sync>;

#[derive(Resource)]
struct Hand {
    steps: Vec<Step>,
    at: usize,
    /// Pictures since this step began.
    turn: u32,
    window: Entity,
    last: Option<Instant>,
    doing: &'static str,
    times: Vec<(&'static str, Vec<f32>)>,
    wrong: u32,
}

/// What was seen before something was done, to compare.
#[derive(Resource, Default)]
struct Before(Option<Folk>, f32, f32);

pub struct HandPlugin;

impl Plugin for HandPlugin {
    fn build(&self, app: &mut App) {
        let Ok(which) = std::env::var("MINDTIDE_HAND") else { return };
        let mut resolution = WindowResolution::new(1280, 720);
        resolution.set_scale_factor(1.0);
        let window = app.world_mut().spawn((Window { resolution, focused: true, ..default() }, PrimaryWindow)).id();
        let steps = match which.as_str() {
            "again" => again(),
            "hair" => hair(),
            "beards" => beards(),
            // The same minute with the page shut and with it open: whose is what is slow after a start?
            "idle" => minute(false),
            "sit" => minute(true),
            _ => first(),
        };
        app.insert_resource(Hand { steps, at: 0, turn: 0, window, last: None, doing: "starting", times: vec![], wrong: 0 }).init_resource::<Before>().add_systems(First, go);
    }
}

fn go(world: &mut World) {
    world.resource_scope(|world, mut hand: Mut<Hand>| {
        let hand = &mut *hand;
        let now = Instant::now();
        if let Some(last) = hand.last.replace(now) {
            let took = (now - last).as_secs_f32() * 1000.0;
            match hand.times.last_mut() {
                Some((doing, all)) if *doing == hand.doing => all.push(took),
                _ => hand.times.push((hand.doing, vec![took])),
            }
        }
        let Some(step) = hand.steps.get_mut(hand.at) else {
            for (doing, all) in hand.times.iter_mut().filter(|t| t.0 != "starting") {
                all.sort_by(f32::total_cmp);
                let at = |q: f32| all[((all.len() - 1) as f32 * q) as usize];
                info!("TIME {doing}: {} pictures, middle {:.1} ms, 99 of 100 under {:.1}, longest {:.1}", all.len(), at(0.5), at(0.99), at(1.0));
            }
            info!("HAND done, {} wrong", hand.wrong);
            world.write_message(AppExit::Success);
            hand.steps.push(Box::new(|_, _| false));
            return;
        };
        hand.turn += 1;
        if step(world, hand.turn) {
            (hand.at, hand.turn) = (hand.at + 1, 0);
        }
        if let Some(said) = world.remove_resource::<Said>() {
            match said {
                Said::Doing(what) => hand.doing = what,
                Said::Seen(what, right) => {
                    hand.wrong += u32::from(!right);
                    info!("{} {what}", if right { "RIGHT" } else { "WRONG" });
                }
            }
        }
    });
}

#[derive(Resource)]
enum Said {
    Doing(&'static str),
    Seen(&'static str, bool),
}

fn window(world: &mut World) -> Entity {
    world.query_filtered::<Entity, With<PrimaryWindow>>().single(world).expect("the hand's own window")
}

fn doing(what: &'static str) -> Step {
    Box::new(move |world, _| {
        world.insert_resource(Said::Doing(what));
        true
    })
}

fn wait(pictures: u32) -> Step {
    Box::new(move |_, turn| turn >= pictures)
}

/// Looks whether it is so, at the latest after two hundred pictures.
fn see(what: &'static str, is: impl Fn(&World) -> bool + Send + Sync + 'static) -> Step {
    Box::new(move |world, turn| {
        let right = is(world);
        if right || turn > 200 {
            world.insert_resource(Said::Seen(what, right));
        }
        right || turn > 200
    })
}

fn remember() -> Step {
    Box::new(|world, _| {
        let figure = world.resource::<Figure>();
        *world.resource_mut::<Before>() = { let (a, b) = (figure.turn, figure.near); Before(Some(world.resource::<Draft>().folk.clone()), a, b) };
        true
    })
}

fn before(world: &World) -> &Folk {
    world.resource::<Before>().0.as_ref().expect("remembered")
}

fn folk(world: &World) -> &Folk {
    &world.resource::<Draft>().folk
}

/// One key, down and up again, with others held.
fn key(code: KeyCode, says: &'static str, with: &'static [KeyCode]) -> Step {
    Box::new(move |world, turn| {
        let window = window(world);
        let mut send = |code: KeyCode, down: bool, says: &str| {
            let logical = match code {
                KeyCode::Tab => Key::Tab,
                KeyCode::Enter => Key::Enter,
                KeyCode::Escape => Key::Escape,
                KeyCode::ArrowLeft => Key::ArrowLeft,
                KeyCode::ArrowRight => Key::ArrowRight,
                KeyCode::ArrowUp => Key::ArrowUp,
                KeyCode::ArrowDown => Key::ArrowDown,
                KeyCode::ControlLeft => Key::Control,
                _ => Key::Character(says.into()),
            };
            let text = (down && !says.is_empty() && with.is_empty()).then(|| says.into());
            world.write_message(KeyboardInput { key_code: code, logical_key: logical, state: if down { ButtonState::Pressed } else { ButtonState::Released }, text, repeat: false, window });
        };
        match turn {
            1 => with.iter().for_each(|k| send(*k, true, "")),
            2 => send(code, true, says),
            4 => {
                send(code, false, says);
                with.iter().for_each(|k| send(*k, false, ""));
            }
            _ => {}
        }
        turn >= 7
    })
}

fn put_mouse(world: &mut World, at: Vec2) {
    let window = window(world);
    world.get_mut::<Window>(window).expect("a window").set_physical_cursor_position(Some(at.as_dvec2()));
}

fn button(world: &mut World, down: bool) {
    let window = window(world);
    world.write_message(MouseButtonInput { button: MouseButton::Left, state: if down { ButtonState::Pressed } else { ButtonState::Released }, window });
}

/// The middle and the size of something on the page.
fn place<C: Component>(world: &mut World, is: impl Fn(&C) -> bool) -> Option<(Vec2, Vec2)> {
    world.query::<(&C, &ComputedNode, &UiGlobalTransform)>().iter(world).find(|(c, ..)| is(c)).map(|(_, node, at)| (at.translation, node.size()))
}

fn click(what: Press) -> Step {
    Box::new(move |world, turn| {
        match turn {
            1 => match place::<Press>(world, |p| *p == what) {
                Some((at, _)) => put_mouse(world, at),
                None => world.insert_resource(Said::Seen("a button that should be there is there", false)),
            },
            3 => button(world, true),
            6 => button(world, false),
            _ => {}
        }
        turn >= 9
    })
}

/// Takes a slider and draws it from end to end and back, for so many pictures.
fn drag(line: usize, pictures: u32) -> Step {
    Box::new(move |world, turn| {
        let Some((mid, size)) = place::<Bar>(world, |b| b.0 == line) else {
            world.insert_resource(Said::Seen("the slider is there", false));
            return true;
        };
        let way = (turn as f32 / 45.0).sin();
        put_mouse(world, mid + Vec2::X * size.x * 0.48 * way);
        if turn == 2 {
            button(world, true);
        }
        if turn == pictures {
            button(world, false);
        }
        turn > pictures + 2
    })
}

fn turn_them() -> Step {
    Box::new(|world, turn| {
        let Some((mid, _)) = place::<Hold>(world, |_| true) else { return true };
        put_mouse(world, mid + Vec2::X * (turn as f32 - 2.0).clamp(0.0, 60.0));
        if turn == 2 {
            button(world, true);
        }
        if turn == 65 {
            button(world, false);
        }
        if turn == 70 {
            let window = window(world);
            world.write_message(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: 2.0, window, phase: TouchPhase::Moved });
        }
        turn > 75
    })
}

fn stands() -> Step {
    Box::new(|world, turn| {
        let there = world.resource::<Draft>().open && world.resource::<Figure>().ready;
        if there || turn > 20_000 {
            world.insert_resource(Said::Seen("the page is open and somebody stands there", there));
        }
        there || turn > 20_000
    })
}

fn group(name: &str) -> Press {
    Press::Group((0..GROUPS).find(|i| group_name(*i) == name).expect("a group"))
}

fn first() -> Vec<Step> {
    let mut all = vec![
        // It opens by itself: nobody was made yet.
        Box::new(|world: &mut World, _| world.resource::<Draft>().open) as Step,
        doing("opening for the first time"),
        stands(),
        doing("typing"),
        wait(30),
        key(KeyCode::KeyA, "A", &[]),
        key(KeyCode::KeyN, "n", &[]),
        key(KeyCode::KeyN, "n", &[]),
        see("a name can be typed", |w| folk(w).now().is_some_and(|p| p.name == "Ann")),
        key(KeyCode::Enter, "", &[]),
        doing("keys"),
        key(KeyCode::Tab, "", &[]),
        see("Tab goes to the next group", |w| w.resource::<Draft>().group == 1),
        remember(),
        // Past the two rows of faces and how much of the second.
        key(KeyCode::ArrowDown, "", &[]),
        key(KeyCode::ArrowDown, "", &[]),
        key(KeyCode::ArrowDown, "", &[]),
        key(KeyCode::ArrowRight, "", &[]),
        see("an arrow moves a slider", |w| folk(w).now().is_some_and(|p| p.face.len() == 1)),
        key(KeyCode::KeyZ, "z", &[KeyCode::ControlLeft]),
        see("Ctrl+Z takes it back", |w| folk(w) == before(w)),
        key(KeyCode::KeyY, "y", &[KeyCode::ControlLeft]),
        see("Ctrl+Y brings it again", |w| folk(w) != before(w)),
    ];
    for (name, line, says, seen) in [("Nose, mouth", 0, "dragging a nose slider", "the mouse moves a face slider"), ("Skin", 1, "dragging a skin slider", "the mouse moves a skin slider"), ("Body", 0, "dragging a body slider", "the mouse moves a body slider")] {
        all.extend([click(group(name)), wait(60), remember(), doing(says), drag(line, 300), doing("keys"), see(seen, |w| folk(w) != before(w))]);
    }
    all.extend([
        remember(),
        doing("turning them"),
        turn_them(),
        see("the mouse turns them", |w| w.resource::<Figure>().turn != w.resource::<Before>().1),
        see("the wheel comes nearer", |w| w.resource::<Figure>().near > w.resource::<Before>().2),
        doing("Surprise me"),
        click(Press::Do(Do::Random)),
        see("Surprise me makes somebody else", |w| folk(w) != before(w)),
        wait(60),
        click(Press::Do(Do::Undo)),
        see("Undo brings back who was there", |w| folk(w) == before(w)),
        wait(60),
        doing("page open, nothing moves"),
        wait(300),
        doing("keys"),
        click(group("Person")),
        wait(10),
        click(Press::New),
        see("New makes a second person", |w| folk(w).all.len() == 2 && folk(w).who == 1),
        wait(60),
        remember(),
        doing("closing"),
        click(Press::Do(Do::Done)),
        see("Done closes the page", |w| matches!(w.resource::<Panel>(), Panel::None)),
        see("and keeps both", |w| w.resource::<Kept>().folk == *before(w)),
        // The small portrait for the card is taken now.
        wait(240),
        doing("in the world, page shut"),
        wait(300),
        Box::new(|world, _| {
            *world.resource_mut::<Panel>() = Panel::Person;
            true
        }),
        doing("opening again"),
        wait(4),
        stands(),
        doing("keys"),
        click(Press::Do(Do::Random)),
        key(KeyCode::Escape, "", &[]),
        see("Escape closes it", |w| matches!(w.resource::<Panel>(), Panel::None)),
        see("and leaves all as it was", |w| w.resource::<Kept>().folk == *before(w)),
        wait(400),
    ]);
    all
}

fn minute(open: bool) -> Vec<Step> {
    // Somebody has been made already, or the page opens by itself.
    let mut all = vec![Box::new(|world: &mut World, _| matches!(*world.resource::<Panel>(), Panel::None)) as Step];
    if open {
        all.push(Box::new(|world, _| {
            *world.resource_mut::<Panel>() = Panel::Person;
            true
        }));
    }
    for i in 0..18 {
        let (says, mut since) = (&*Box::leak(format!("{:02} to {:02} s", i * 5, i * 5 + 5).into_boxed_str()), None);
        all.push(doing(says));
        all.push(Box::new(move |world, _| {
            let over = since.get_or_insert_with(Instant::now).elapsed().as_secs_f32() >= 5.0;
            if over {
                let card = world.get_resource::<Waiting>().is_none_or(Waiting::over);
                let cpu = std::fs::read_to_string("/proc/self/stat").unwrap_or_default().rsplit(") ").next().map(|s| s.split(' ').skip(11).take(2).filter_map(|n| n.parse::<u64>().ok()).sum::<u64>());
                info!("STATE {says}: card has all {card}, somebody stands {}, processor ticks so far {}", world.resource::<Figure>().ready, cpu.unwrap_or(0));
            }
            over
        }));
    }
    all
}

/// What each cut costs, looked at closely: one after the other, three times round, so that a busy moment shows as such.
fn hair() -> Vec<Step> {
    let mut all = vec![Box::new(|world: &mut World, _| world.resource::<Draft>().open) as Step, stands(), click(group("Hair")), wait(120)];
    for says in [["bare 1", "curls 1", "swept 1", "loose 1", "pony 1"], ["bare 2", "curls 2", "swept 2", "loose 2", "pony 2"], ["bare 3", "curls 3", "swept 3", "loose 3", "pony 3"]] {
        for (says, cut) in says.into_iter().zip(["none", "curls", "swept", "loose", "pony"]) {
            let i = HAIR.iter().position(|c| c.id == cut || (cut == "none" && c.id.starts_with("sha"))).unwrap_or(0);
            all.extend([doing("changing"), click(Press::Pick(Pick::Cut, i)), wait(120), doing(says), wait(250)]);
        }
    }
    all
}

/// The same for the beards.
fn beards() -> Vec<Step> {
    let mut all = vec![Box::new(|world: &mut World, _| world.resource::<Draft>().open) as Step, stands(), click(group("Hair")), wait(120)];
    for says in [["none 1", "stubble 1", "short 1"], ["none 2", "stubble 2", "short 2"], ["none 3", "stubble 3", "short 3"]] {
        for (says, beard) in says.into_iter().zip(["none", "stubble", "short"]) {
            let i = BEARDS_NOW.iter().position(|b| b.id == beard).unwrap_or(0);
            all.extend([doing("changing"), click(Press::Pick(Pick::Beard, i)), wait(120), doing(says), wait(250)]);
        }
    }
    all
}

fn again() -> Vec<Step> {
    vec![
        wait(200),
        see("after a new start both are still there", |w| w.resource::<Kept>().folk.all.len() == 2),
        see("the first with her name", |w| w.resource::<Kept>().folk.all.first().is_some_and(|p| p.name == "Ann")),
        see("and the second is who one is", |w| w.resource::<Kept>().folk.who == 1),
    ]
}
