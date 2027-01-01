//! What fills the card's memory, for measuring: MINDTIDE_CARD_LIST=<seconds> writes it to the log that often. The card's memory is taken in
//! whole blocks (256 MB), and a block goes back only when the last thing in it is gone: so what is taken, and what of it is used.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, renderer::RenderDevice};

pub struct CardListPlugin;

impl Plugin for CardListPlugin {
    fn build(&self, app: &mut App) {
        let Some(every) = std::env::var("MINDTIDE_CARD_LIST").ok().and_then(|s| s.parse::<f32>().ok()) else { return };
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(Every(every.max(1.0), None)).add_systems(Render, list);
        }
    }
}

#[derive(Resource)]
struct Every(f32, Option<std::time::Instant>);

/// Numbers in a name say which one it is, not what it is.
fn kind(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }) {
        if c != '#' || !out.ends_with('#') {
            out.push(c);
        }
    }
    out
}

fn list(mut every: ResMut<Every>, device: Res<RenderDevice>) {
    if every.1.is_some_and(|last| last.elapsed().as_secs_f32() < every.0) {
        return;
    }
    every.1 = Some(std::time::Instant::now());
    let Some(report) = device.wgpu_device().generate_allocator_report() else { return };
    let mb = |bytes: u64| bytes as f64 / 1048576.0;
    let full: Vec<String> = report
        .blocks
        .iter()
        .map(|block| {
            let within = &report.allocations[block.allocations.clone()];
            format!("{:.0}/{:.0} in {}", mb(within.iter().map(|a| a.size).sum()), mb(block.size), within.len())
        })
        .collect();
    info!("card: {:.0} MB used of {:.0} taken; blocks: {}", mb(report.total_allocated_bytes), mb(report.total_reserved_bytes), full.join(", "));
    let mut kinds: HashMap<(String, u64), (u32, u64)> = HashMap::default();
    for a in &report.allocations {
        // By size too, from a megabyte up: many pictures have no name.
        let sum = kinds.entry((kind(&a.name), if a.size >> 20 == 0 { 0 } else { a.size })).or_default();
        *sum = (sum.0 + 1, sum.1 + a.size);
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
    for ((name, size), (many, bytes)) in kinds.iter().take(40) {
        info!("card:   {:7.1} MB  {many:5} x {:6.1}  {name}", mb(*bytes), mb(*size));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_without_its_number() {
        assert_eq!(super::kind("general mesh slab 128 (vertex)"), "general mesh slab # (vertex)");
    }
}
