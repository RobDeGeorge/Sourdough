//! The drawing at the head of the menu: the headland with the lighthouse, and over it
//! the sun or the moons where they stand at this hour. The lines of `#sky` in
//! `web/index.html`, drawn into small pictures once.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::LetterSpacing;

use super::look::{gold, muted, bold, font};
use crate::messages::ToUi;

/// The drawing's own measure, and how wide the menu shows it.
const SIZE: Vec2 = Vec2::new(600.0, 108.0);
pub const WIDE: f32 = 758.0;
const SCALE: f32 = WIDE / SIZE.x;
pub const HIGH: f32 = SIZE.y * SCALE;
/// Dots to one of its units: enough for a screen with small dots too.
const FINE: f32 = 2.0 * SCALE;
/// Half the side of the little pictures of sun and moon.
const REACH: f32 = 25.0;

struct Canvas {
    wide: usize,
    high: usize,
    ink: Vec<u8>,
}

impl Canvas {
    fn new(size: Vec2) -> Self {
        let (wide, high) = ((size.x * FINE).ceil() as usize, (size.y * FINE).ceil() as usize);
        Self { wide, high, ink: vec![0; wide * high] }
    }

    /// A line through these points, 1.2 wide.
    fn line(&mut self, points: &[Vec2], ink: f32) {
        let half = 0.6 * FINE;
        for pair in points.windows(2) {
            let (a, b) = (pair[0] * FINE, pair[1] * FINE);
            let (low, top) = (a.min(b) - half - 1.0, a.max(b) + half + 1.0);
            for y in low.y.max(0.0) as usize..(top.y.max(0.0) as usize + 1).min(self.high) {
                for x in low.x.max(0.0) as usize..(top.x.max(0.0) as usize + 1).min(self.wide) {
                    let at = Vec2::new(x as f32, y as f32) + 0.5;
                    let along = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let much = (half + 0.5 - at.distance(a + (b - a) * along)).clamp(0.0, 1.0) * ink;
                    let dot = &mut self.ink[y * self.wide + x];
                    *dot = (*dot).max((much * 255.0) as u8);
                }
            }
        }
    }

    fn arc(&mut self, middle: Vec2, r: f32, from: f32, to: f32, ink: f32) {
        let points: Vec<Vec2> = (0..=48).map(|i| middle + r * Vec2::from_angle((from + (to - from) * i as f32 / 48.0).to_radians())).collect();
        self.line(&points, ink);
    }

    /// White; the colour comes from whoever shows it.
    fn picture(self) -> Image {
        let size = Extent3d { width: self.wide as u32, height: self.high as u32, depth_or_array_layers: 1 };
        let dots = self.ink.into_iter().flat_map(|a| [255, 255, 255, a]).collect();
        Image::new(size, TextureDimension::D2, dots, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
    }
}

const FAINT: f32 = 0.4;

fn v(points: &[(f32, f32)]) -> Vec<Vec2> {
    points.iter().map(|&p| p.into()).collect()
}

fn headland() -> Canvas {
    let mut to = Canvas::new(SIZE);
    // The way over the sky, in dots.
    let (a, b, c) = (Vec2::new(40.0, 84.0), Vec2::new(300.0, -48.0), Vec2::new(560.0, 84.0));
    let (mut gone, mut last) = (0.0, a);
    for i in 1..=600 {
        let t = i as f32 / 600.0;
        let at = a.lerp(b, t).lerp(b.lerp(c, t), t);
        if gone % 8.0 < 1.0 {
            to.line(&[last, at], FAINT);
        }
        gone += last.distance(at);
        last = at;
    }
    to.line(&v(&[(0.0, 84.0), (452.0, 84.0), (460.0, 76.0), (500.0, 76.0), (512.0, 84.0), (600.0, 84.0)]), 1.0);
    to.line(&v(&[(468.0, 76.0), (472.0, 52.0), (480.0, 52.0), (484.0, 76.0)]), 1.0);
    to.line(&v(&[(470.0, 52.0), (482.0, 52.0)]), 1.0);
    to.line(&v(&[(472.0, 52.0), (472.0, 40.0), (480.0, 40.0), (480.0, 52.0)]), 1.0);
    to.line(&v(&[(471.0, 40.0), (476.0, 33.0), (481.0, 40.0)]), 1.0);
    for (y, from, until) in [(91.0, 20.0, 120.0), (91.0, 160.0, 300.0), (91.0, 330.0, 420.0), (97.0, 60.0, 210.0), (97.0, 260.0, 380.0), (103.0, 10.0, 90.0), (103.0, 140.0, 330.0)] {
        to.line(&v(&[(from, y), (until, y)]), FAINT);
    }
    to
}

fn beam() -> Canvas {
    let mut to = Canvas::new(SIZE);
    to.line(&v(&[(473.0, 43.0), (330.0, 22.0)]), FAINT);
    to.line(&v(&[(473.0, 47.0), (330.0, 62.0)]), FAINT);
    to
}

fn sun() -> Canvas {
    let (mut to, middle) = (Canvas::new(Vec2::splat(2.0 * REACH)), Vec2::splat(REACH));
    to.arc(middle, 9.0, 0.0, 360.0, 1.0);
    for ray in 0..8 {
        let way = Vec2::from_angle((ray as f32 * 45.0).to_radians());
        to.line(&[middle + way * 13.0, middle + way * 18.0], 1.0);
    }
    to
}

/// Luma half in shadow, and little Vesper beside her.
fn moons() -> Canvas {
    let (mut to, middle) = (Canvas::new(Vec2::splat(2.0 * REACH)), Vec2::splat(REACH));
    to.arc(middle, 9.0, 0.0, 360.0, 1.0);
    to.arc(middle + Vec2::new(19.0, -9.0), 4.0, 0.0, 360.0, 1.0);
    to.arc(middle + Vec2::new(5.96, 0.0), 9.0, 109.2, 250.8, 1.0);
    to
}

fn is_day(hour: f32) -> bool {
    (6.0..18.5).contains(&hour)
}

/// Where the sun or the moons stand in the drawing.
fn stand(hour: f32) -> Vec2 {
    let along = if is_day(hour) { (hour - 6.0) / 12.5 } else { (hour - 18.5).rem_euclid(24.0) / 11.5 };
    Vec2::new(40.0 + along * 520.0, 84.0 - (along * std::f32::consts::PI).sin() * 66.0)
}

#[derive(Component)]
pub struct Light {
    day: bool,
}
#[derive(Component)]
pub struct Beam;
#[derive(Component)]
pub struct AreaName;

pub fn spawn(commands: &mut Commands, into: Entity, pictures: &mut Assets<Image>) {
    let whole = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    let mut show = |canvas: Canvas| ImageNode { color: gold(), image: pictures.add(canvas.picture()), ..default() };
    commands.spawn((ChildOf(into), whole.clone(), show(headland())));
    commands.spawn((ChildOf(into), Beam, whole, show(beam())));
    let side = px(2.0 * REACH * SCALE);
    let small = Node { position_type: PositionType::Absolute, width: side, height: side, ..default() };
    commands.spawn((ChildOf(into), Light { day: true }, small.clone(), show(sun())));
    commands.spawn((ChildOf(into), Light { day: false }, small, show(moons())));
    let at = |top: f32| Node { position_type: PositionType::Absolute, left: px(24.0 * SCALE), top: px(top), ..default() };
    commands.spawn((ChildOf(into), at(18.0), Text::new("MINDTIDE"), bold(19.0), TextColor(gold()), LetterSpacing::Px(5.7)));
    commands.spawn((ChildOf(into), at(46.0), AreaName, Text::new(""), font(15.0), TextColor(muted())));
}

/// Told by the menu whenever the hour it shows is another.
pub fn turn(hour: f32, lights: &mut Query<(&Light, &mut Node, &mut Visibility), Without<Beam>>, beam: &mut Visibility) {
    let day = is_day(hour);
    let at = (stand(hour) - REACH) * SCALE;
    for (light, mut node, mut seen) in lights {
        (node.left, node.top) = (px(at.x), px(at.y));
        seen.set_if_neq(if light.day == day { Visibility::Inherited } else { Visibility::Hidden });
    }
    *beam = if day { Visibility::Hidden } else { Visibility::Inherited };
}

pub fn name(mut events: MessageReader<ToUi>, mut text: Single<&mut Text, With<AreaName>>) {
    for event in events.read() {
        if let ToUi::Ready { name, .. } = event {
            text.0 = name.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_rises_on_one_side_and_the_moons_take_over() {
        assert_eq!(stand(6.0), Vec2::new(40.0, 84.0));
        assert!((stand(12.25) - Vec2::new(300.0, 18.0)).length() < 0.01);
        assert!(!is_day(18.5) && stand(18.5).x == 40.0);
        assert!(stand(5.9).x > 550.0);
    }

    #[test]
    fn there_is_something_in_every_drawing_and_nothing_cut_off() {
        for canvas in [headland(), beam(), sun(), moons()] {
            assert!(canvas.ink.iter().any(|&a| a > 90));
        }
        for canvas in [sun(), moons()] {
            let edge = (0..canvas.wide).flat_map(|i| [i, i * canvas.wide, (canvas.high - 1) * canvas.wide + i, i * canvas.wide + canvas.wide - 1]);
            assert!(edge.into_iter().all(|i| canvas.ink[i] == 0));
        }
    }
}
