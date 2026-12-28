//! Recipes: the numbers behind what grows here, in `assets/recipes/<name>.json`,
//! read afresh each time an area is built. Change a number, reload the page, and it
//! is there; nothing is compiled. What each number does stands beside it in the code.
//!
//! No file can stop the game. One that is missing or no JSON leaves everything as
//! the code has it; a number that is unknown, of the wrong kind or not finite is left
//! out by itself, with a warning; one out of bounds is brought back to the bound.

use bevy::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::player::moves::MovesRecipe;
use crate::world::bracken::BrackenRecipe;
use crate::world::flowers::FlowersRecipe;
use crate::world::glow_worms::GlowWormsRecipe;
use crate::world::needles::NeedlesRecipe;
use crate::world::grass::GrassRecipe;
use crate::world::herbs::HerbRecipe;
use crate::world::hawthorn::HawthornRecipe;
use crate::world::heather::HeatherRecipe;
use crate::world::mullein::MulleinRecipe;
use crate::world::ship_lights::ShipLampRecipe;

/// What a file held, before anybody has made sense of it.
#[derive(Asset, TypePath, Deserialize)]
#[serde(transparent)]
pub struct RecipeFile(Value);

pub trait Recipe: Default + Serialize + DeserializeOwned {
    const NAME: &'static str;
    /// Every number with the least and the most it may be.
    fn bounds(&mut self) -> Vec<(&mut f32, f32, f32)>;
}

/// All of them, as this area was built with.
#[derive(Clone, Debug, Default)]
pub struct Recipes {
    pub bracken: BrackenRecipe,
    pub needles: NeedlesRecipe,
    pub mullein: MulleinRecipe,
    pub grass: GrassRecipe,
    pub herbs: HerbRecipe,
    pub hawthorn: HawthornRecipe,
    pub heather: HeatherRecipe,
    pub flowers: FlowersRecipe,
    pub ship_lamp: ShipLampRecipe,
    pub moves: MovesRecipe,
    pub glow_worms: GlowWormsRecipe,
}

/// On their way. An area waits for them, but not for one that will not come.
pub struct RecipeHandles {
    bracken: Handle<RecipeFile>,
    needles: Handle<RecipeFile>,
    mullein: Handle<RecipeFile>,
    grass: Handle<RecipeFile>,
    herbs: Handle<RecipeFile>,
    hawthorn: Handle<RecipeFile>,
    heather: Handle<RecipeFile>,
    flowers: Handle<RecipeFile>,
    ship_lamp: Handle<RecipeFile>,
    moves: Handle<RecipeFile>,
    glow_worms: Handle<RecipeFile>,
}

impl RecipeHandles {
    pub fn ask(assets: &AssetServer) -> Self {
        Self {
            bracken: ask::<BrackenRecipe>(assets),
            needles: ask::<NeedlesRecipe>(assets),
            mullein: ask::<MulleinRecipe>(assets),
            grass: ask::<GrassRecipe>(assets),
            herbs: ask::<HerbRecipe>(assets),
            hawthorn: ask::<HawthornRecipe>(assets),
            heather: ask::<HeatherRecipe>(assets),
            flowers: ask::<FlowersRecipe>(assets),
            ship_lamp: ask::<ShipLampRecipe>(assets),
            moves: ask::<MovesRecipe>(assets),
            glow_worms: ask::<GlowWormsRecipe>(assets),
        }
    }

    /// `None` while one is still on its way.
    pub fn here(&self, assets: &AssetServer, files: &Assets<RecipeFile>) -> Option<Recipes> {
        Some(Recipes {
            bracken: here(&self.bracken, assets, files)?,
            needles: here(&self.needles, assets, files)?,
            mullein: here(&self.mullein, assets, files)?,
            grass: here(&self.grass, assets, files)?,
            herbs: here(&self.herbs, assets, files)?,
            hawthorn: here(&self.hawthorn, assets, files)?,
            heather: here(&self.heather, assets, files)?,
            flowers: here(&self.flowers, assets, files)?,
            ship_lamp: here(&self.ship_lamp, assets, files)?,
            moves: here(&self.moves, assets, files)?,
            glow_worms: here(&self.glow_worms, assets, files)?,
        })
    }
}

fn ask<T: Recipe>(assets: &AssetServer) -> Handle<RecipeFile> {
    assets.load(format!("recipes/{}.json", T::NAME))
}

fn here<T: Recipe>(file: &Handle<RecipeFile>, assets: &AssetServer, files: &Assets<RecipeFile>) -> Option<T> {
    if let Some(RecipeFile(asked)) = files.get(file) {
        let (recipe, faults) = read(asked);
        for fault in faults {
            warn!("recipe {}: {fault}", T::NAME);
        }
        return Some(recipe);
    }
    if assets.load_state(file).is_failed() {
        warn!("recipe {}: no file that can be read, so it is as the code has it", T::NAME);
        return Some(T::default());
    }
    None
}

/// The usual recipe with whatever in `asked` makes sense, and what did not.
pub fn read<T: Recipe>(asked: &Value) -> (T, Vec<String>) {
    let mut faults = Vec::new();
    let mut all = serde_json::to_value(T::default()).unwrap_or_default();
    let Value::Object(asked) = asked else {
        return (T::default(), vec!["not a list of names and numbers".into()]);
    };
    for (name, value) in asked {
        // For words to whoever reads the file.
        if name.starts_with('_') {
            continue;
        }
        let Some(place) = all.get_mut(name) else {
            faults.push(format!("nothing here is called {name:?}"));
            continue;
        };
        let usual = std::mem::replace(place, value.clone());
        if T::deserialize(&all).is_err() {
            faults.push(format!("{name} cannot be {value}"));
            all[name] = usual;
        }
    }
    let mut recipe = T::deserialize(&all).unwrap_or_default();
    let mut out = 0;
    for (v, least, most) in recipe.bounds() {
        let kept = if v.is_finite() { v.clamp(least, most) } else { least };
        out += (kept != *v) as usize;
        *v = kept;
    }
    if out > 0 {
        faults.push(format!("{out} numbers were out of bounds and are at the bound now"));
    }
    (recipe, faults)
}

#[cfg(test)]
pub fn from_file<T: Recipe>() -> T {
    let text = std::fs::read_to_string(format!("assets/recipes/{}.json", T::NAME)).unwrap();
    let (recipe, faults) = read(&serde_json::from_str(&text).unwrap());
    assert!(faults.is_empty(), "{}: {faults:?}", T::NAME);
    recipe
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bracken(text: &str) -> (BrackenRecipe, usize) {
        let (recipe, faults) = read(&serde_json::from_str(text).unwrap());
        (recipe, faults.len())
    }

    #[test]
    fn nonsense_is_left_out_and_the_rest_counts() {
        let usual = BrackenRecipe::default();
        assert_eq!(bracken("{}"), (usual.clone(), 0));
        assert_eq!(bracken("[1, 2]"), (usual.clone(), 1));
        let (r, faults) = bracken(r#"{"_about": "words", "plants": 1.5, "plnats": 3, "seen": "far", "green_dark": [1, 2], "reach": 1e30}"#);
        assert_eq!((r.plants, faults), (1.5, 4));
        assert_eq!((r.seen, r.green_dark), (usual.seen, usual.green_dark));
        assert!(r.reach <= 30.0);
    }

    #[test]
    fn usual_numbers_are_within_their_own_bounds() {
        fn within<T: Recipe>() -> bool {
            T::default().bounds().iter().all(|(v, least, most)| (*least..=*most).contains(&**v))
        }
        assert!(within::<BrackenRecipe>() && within::<MulleinRecipe>() && within::<GrassRecipe>() && within::<HerbRecipe>() && within::<HawthornRecipe>() && within::<HeatherRecipe>() && within::<FlowersRecipe>() && within::<ShipLampRecipe>() && within::<MovesRecipe>() && within::<GlowWormsRecipe>());
    }
}
