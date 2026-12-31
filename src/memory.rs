//! Memory that was used and is free again goes back to the system, a little at a time. Grass and
//! ground are made on many threads, and the system library's own `malloc` keeps for each of them
//! what it gave back: 7.4 GB after ten places on the island, where the game itself held under 5
//! (28 December 2026). Told to give it back (`malloc_trim`) it stopped everybody for 11 to 390 ms each time.
//! Only what the game asks for goes this way; the graphics driver keeps to the system's.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetBytesPerFrame;

use crate::state::AppState;
use crate::switches::{Switches, switched_on};

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[global_allocator]
static MEMORY: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// Read by jemalloc before `main`: a thread of its own gives back what nobody has wanted for three seconds.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[unsafe(export_name = "_rjem_malloc_conf")]
static HOW: &[u8; 70] = b"background_thread:true,narenas:4,dirty_decay_ms:3000,muzzy_decay_ms:0\0";

/// Pictures that come in a model's own file are unpacked, handed to the graphics card, and let go of here: kept, they were 770 MB
/// of the 9.5 GB at which the system ended the game on 30 December 2026. Pictures from files of their own are left alone, for
/// some are read again. The switch is `pictures_on_card`.
pub struct MemoryPlugin;

impl Plugin for MemoryPlugin {
    fn build(&self, app: &mut App) {
        // The last word before the card is given what is new.
        app.add_systems(Last, (on_the_card.run_if(switched_on("pictures_on_card")), in_portions));
    }
}

/// Bytes for the graphics card in one picture, as long as nobody sees the world: without a limit all that has come goes at
/// once, and the driver holds a second copy meanwhile, 1.7 GB for two seconds (30 December 2026).
const PORTION: usize = 192 << 20;

/// While one plays there is no limit: the engine takes away what is new before it lets it wait, and the ripples and the
/// lamp's shadows, new in every picture, would flicker. The switch is `card_in_portions`.
fn in_portions(portion: Option<ResMut<RenderAssetBytesPerFrame>>, state: Option<Res<State<AppState>>>, switches: Option<Res<Switches>>) {
    let Some(mut portion) = portion else { return };
    let unseen = state.is_some_and(|now| *now.get() != AppState::Playing);
    let most = (unseen && switches.is_some_and(|switches| switches.on("card_in_portions"))).then_some(PORTION);
    if portion.max_bytes != most {
        portion.max_bytes = most;
    }
}

/// Models whose pictures somebody here still reads after they have come, and who.
const READ_AGAIN: [&str; 1] = [
    "things/werewolf.glb", // `comb` in werewolf.rs makes smaller copies of them
];

fn let_go(file: &str) -> bool {
    file.ends_with(".glb") && !READ_AGAIN.contains(&file)
}

fn on_the_card(mut news: MessageReader<AssetEvent<Image>>, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    for id in news.read().filter_map(|n| if let AssetEvent::Added { id } = n { Some(*id) } else { None }) {
        if assets.get_path(id).is_some_and(|p| p.path().to_str().is_some_and(let_go))
            && let Some(image) = images.get_mut_untracked(id)
        {
            image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
    }
}

/// Whether what is free goes back by itself, as `HOW` asks.
#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    #[test]
    fn it_heeds_our_settings() {
        // SAFETY: the name ends in a zero byte, and the value is a bool to jemalloc too.
        let on: bool = unsafe { tikv_jemalloc_ctl::raw::read(b"opt.background_thread\0") }.unwrap();
        assert!(on);
    }
}

#[cfg(test)]
mod kept {
    use super::*;

    #[test]
    fn only_behind_the_loader_the_card_gets_portions() {
        let most = |on: &[&'static str], playing: bool| {
            let mut app = App::new();
            app.add_plugins(bevy::state::app::StatesPlugin).init_state::<AppState>().insert_resource(Switches::with(on));
            app.init_resource::<RenderAssetBytesPerFrame>().add_systems(Last, in_portions);
            if playing {
                app.insert_state(AppState::Playing);
            }
            app.update();
            app.world().resource::<RenderAssetBytesPerFrame>().max_bytes
        };
        assert_eq!(most(&["card_in_portions"], false), Some(PORTION));
        assert_eq!(most(&["card_in_portions"], true), None);
        assert_eq!(most(&[], false), None);
    }

    #[test]
    fn a_models_pictures_go_to_the_card_and_those_read_again_stay() {
        assert!(let_go("things/petrel.glb") && let_go("areas/island_cove/scene.glb"));
        assert!(!let_go("things/werewolf.glb") && !let_go("things/people/skin/mara-a.png"));
    }

    /// Whoever has the pictures in hand must be known here, for the dots of one that came with a model are gone. Those in the list
    /// besides the werewolf make their own, only ask how large one is, or read files of their own (`things/people/skin/*.png`,
    /// `page/*.png`).
    #[test]
    fn whoever_has_the_pictures_in_hand_is_known() {
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    // The whole file: tests stand in the middle of some, with the game going on behind them.
                    if text.contains("Assets<Image>") {
                        found.push(path.strip_prefix(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().to_string_lossy().into_owned());
                    }
                }
            }
        }
        let mut found = vec![];
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        found.sort();
        let known = [
            "area.rs",
            "memory.rs",
            "ui/desktop/bag.rs",
            "ui/desktop/figure.rs",
            "ui/desktop/finer.rs",
            "ui/desktop/menu.rs",
            "ui/desktop/menu/tiles.rs",
            "ui/desktop/mod.rs",
            "ui/desktop/notes.rs",
            "ui/desktop/sky.rs",
            "ui/desktop/studio.rs",
            "ui/desktop/whole.rs",
            "world/bed.rs",
            "world/bones.rs",
            "world/hand_lamp.rs",
            "world/mirror.rs",
            "world/offscreen.rs",
            "world/painted.rs",
            "world/rifle.rs",
            "world/ripples.rs",
            "world/see_through.rs",
            "world/small.rs",
            "world/tiles/brush.rs",
            "world/tiles/lifted.rs",
            "world/werewolf.rs",
        ];
        assert_eq!(found, known, "somebody new has the pictures: if they read the dots of one that comes with a model, READ_AGAIN needs that model");
    }
}
