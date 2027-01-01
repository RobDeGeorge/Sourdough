//! The list behind the Dev page: whatever one wants to try out while playing. Every part of the game adds its own lines,
//! `app.dev_list("Weather", |world| vec![...])`, and nobody else has to know of them. How they are shown: `ui/desktop/dev.rs`.

use bevy::prelude::*;
use std::sync::Arc;

type Says = Arc<dyn Fn(&World) -> String + Send + Sync>;
type Part = Arc<dyn Fn(&World) -> f32 + Send + Sync>;
type Slides = Arc<dyn Fn(&mut World, f32) + Send + Sync>;
type Does = Arc<dyn Fn(&mut World, i32) + Send + Sync>;

/// One line of the page.
#[derive(Clone)]
pub struct Tool {
    pub name: String,
    /// In plain words, beside the list.
    pub what: String,
    /// What else there is to say beside the list, as it is just then.
    pub more: Option<Says>,
    /// How it stands now; nothing for what is only done.
    pub says: Option<Says>,
    /// 0 for Enter or a click, 1 and -1 for right and left (the right button of the mouse is right).
    pub does: Does,
    /// How far along its bar it is, 0 to 1, and what the mouse on the bar does.
    pub bar: Option<(Part, Slides)>,
}

impl Tool {
    /// Something that is done.
    pub fn button(name: impl Into<String>, what: impl Into<String>, does: impl Fn(&mut World) + Send + Sync + 'static) -> Self {
        Self { name: name.into(), what: what.into(), more: None, says: None, does: Arc::new(move |world, _| does(world)), bar: None }
    }

    /// Something that stands somehow, and can be moved.
    pub fn moved(name: impl Into<String>, what: impl Into<String>, says: impl Fn(&World) -> String + Send + Sync + 'static, does: impl Fn(&mut World, i32) + Send + Sync + 'static) -> Self {
        Self { name: name.into(), what: what.into(), more: None, says: Some(Arc::new(says)), does: Arc::new(does), bar: None }
    }

    /// With something to say beside the list that changes.
    pub fn with_more(self, more: impl Fn(&World) -> String + Send + Sync + 'static) -> Self {
        Self { more: Some(Arc::new(more)), ..self }
    }

    /// With a bar one can take hold of.
    pub fn with_bar(self, part: impl Fn(&World) -> f32 + Send + Sync + 'static, slides: impl Fn(&mut World, f32) + Send + Sync + 'static) -> Self {
        Self { bar: Some((Arc::new(part), Arc::new(slides))), ..self }
    }
}

/// The parts in the order they were added, each with what makes its lines when it is opened.
#[derive(Resource, Default)]
pub struct DevTools(pub Vec<(&'static str, fn(&World) -> Vec<Tool>)>);

pub trait DevList {
    /// The lines are made when the part is opened, so they may depend on what there is just then.
    fn dev_list(&mut self, part: &'static str, lines: fn(&World) -> Vec<Tool>) -> &mut Self;
}

impl DevList for App {
    fn dev_list(&mut self, part: &'static str, lines: fn(&World) -> Vec<Tool>) -> &mut Self {
        self.world_mut().get_resource_or_init::<DevTools>().0.push((part, lines));
        self
    }
}
