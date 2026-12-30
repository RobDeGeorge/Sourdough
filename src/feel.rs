//! Numbers one feels and cannot reckon: how hard a thing pushes, how fast it turns. They stand in `assets/feel.json`, which is read
//! again whenever it changes while the game runs, and each is a slider on the Dev page. Nothing is built anew to try another.
//!
//! To join: a line in the file, and `feel.get("ship.hurry", 61.0)` where the number is used, asked anew every time.
//! The second number counts when the file does not have the first.

use bevy::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

use crate::dev::{DevList, Tool};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Line {
    now: f32,
    least: f32,
    most: f32,
    step: f32,
    /// In plain words, for the Dev page.
    what: String,
}

#[derive(Resource, Default)]
pub struct Feel {
    file: BTreeMap<String, Line>,
    /// What was moved while playing, over the file, until the game ends or the file changes.
    moved: BTreeMap<String, f32>,
    read: Option<std::time::SystemTime>,
}

impl Feel {
    pub fn get(&self, name: &str, usual: f32) -> f32 {
        self.moved.get(name).copied().or(self.file.get(name).map(|l| l.now)).unwrap_or(usual)
    }

    /// For a number that has a file of its own: that one counts until it is moved on the page.
    pub fn over(&self, name: &str, own: f32) -> f32 {
        self.moved.get(name).copied().unwrap_or(own)
    }

    #[cfg(test)]
    pub fn of_the_file() -> Self {
        let mut feel = Self::default();
        feel.take(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/feel.json")).unwrap()).unwrap();
        feel
    }

    #[cfg(test)]
    pub fn came_as(&self, name: &str) -> Option<f32> {
        self.file.get(name).map(|l| l.now)
    }

    fn put(&mut self, name: &str, to: f32) {
        if let Some(line) = self.file.get(name) {
            let steps = ((to - line.least) / line.step).round();
            self.moved.insert(name.into(), (line.least + steps * line.step).clamp(line.least, line.most));
        }
    }

    /// A number in the file counts over what was moved before: whoever wrote it wants it tried.
    fn take(&mut self, text: &str) -> Result<(), String> {
        let file: BTreeMap<String, Line> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if let Some((name, _)) = file.iter().find(|(_, l)| !(l.least < l.most && l.step > 0.0 && (l.least..=l.most).contains(&l.now))) {
            return Err(format!("{name} does not lie between its least and its most"));
        }
        self.moved.retain(|name, _| file.get(name) == self.file.get(name) && file.contains_key(name));
        self.file = file;
        Ok(())
    }
}

pub struct FeelPlugin;

impl Plugin for FeelPlugin {
    fn build(&self, app: &mut App) {
        let mut feel = Feel::default();
        look(&mut feel);
        app.insert_resource(feel).dev_list("Feel", lines);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(PreUpdate, (|mut feel: ResMut<Feel>| look(feel.bypass_change_detection())).run_if(bevy::time::common_conditions::on_real_timer(std::time::Duration::from_millis(500))));
    }
}

#[cfg(target_arch = "wasm32")]
fn look(_: &mut Feel) {}

#[cfg(not(target_arch = "wasm32"))]
fn look(feel: &mut Feel) {
    let path = crate::switches::assets_folder().join("feel.json");
    let Ok(changed) = std::fs::metadata(&path).and_then(|m| m.modified()) else { return };
    if feel.read.replace(changed) == Some(changed) {
        return;
    }
    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| feel.take(&text)) {
        Ok(()) => info!("assets/feel.json is read, {} numbers", feel.file.len()),
        // Half written, or a slip: the numbers of before stay.
        Err(why) => warn!("assets/feel.json: {why}. The numbers stay as they were"),
    }
}

fn lines(world: &World) -> Vec<Tool> {
    let feel = world.resource::<Feel>();
    let mut lines = vec![Tool::button("As This Version Came", "All these numbers as they are in the file.", |w| w.resource_mut::<Feel>().moved.clear())];
    lines.extend(feel.file.iter().map(|(name, line)| {
        let [says, shows, moves, slides] = [(); 4].map(|_| name.clone());
        let (Line { least, most, step, now, .. }, usual) = (line.clone(), line.now);
        Tool::moved(
            name.replace(['.', '_'], " "),
            format!("{}\n\nIt came as {now}. ← and → move it, or hold the bar with the mouse.", line.what),
            move |w| format!("{}", (w.resource::<Feel>().get(&says, usual) * 1000.0).round() / 1000.0),
            move |w, by| {
                let mut feel = w.resource_mut::<Feel>();
                let to = feel.get(&moves, usual) + by as f32 * step;
                feel.put(&moves, to);
            },
        )
        .with_bar(move |w| (w.resource::<Feel>().get(&shows, usual) - least) / (most - least), move |w, part| w.resource_mut::<Feel>().put(&slides, least + part * (most - least)))
    }));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"{"a": {"now": 2, "least": 0, "most": 10, "step": 0.5, "what": "a"}, "b": {"now": 1, "least": 0, "most": 1, "step": 0.1, "what": "b"}}"#;

    #[test]
    fn moved_counts_over_the_file_until_the_file_changes() {
        let mut feel = Feel::default();
        assert_eq!(feel.get("a", 7.0), 7.0);
        feel.take(TEXT).unwrap();
        feel.put("a", 3.3);
        feel.put("b", 9.0);
        assert_eq!((feel.get("a", 7.0), feel.get("b", 7.0)), (3.5, 1.0));
        feel.put("b", 0.4);
        feel.take(&TEXT.replace("\"now\": 2", "\"now\": 4")).unwrap();
        assert_eq!(feel.get("a", 7.0), 4.0);
        assert!((feel.get("b", 7.0) - 0.4).abs() < 1e-5);
        // A slip in the file changes nothing.
        assert!(feel.take("{").is_err() && feel.take(&TEXT.replace("\"now\": 2", "\"now\": 40")).is_err());
        assert_eq!(feel.get("a", 7.0), 4.0);
    }

    #[test]
    fn the_file_can_be_read() {
        assert!(!Feel::of_the_file().file.is_empty());
    }
}
