//! The stars to rate a track, and how many times it was played, in words.

use eframe::egui::{self, Rect, Sense, WidgetInfo, accesskit::Role, vec2};

use super::details::Details;
use crate::desktop::local_date;
use crate::icons::{self, Icon};
use crate::style::{EDGE, INK};

/// Of a star that can be clicked.
pub const SIZE: f32 = 20.0;
const STARS: u8 = 5;
/// Of all of them.
pub const WIDTH: f32 = SIZE * STARS as f32;

/// Returns the star that was clicked, from 1.
pub fn show_stars(ui: &mut egui::Ui, rating: Option<u8>) -> Option<u8> {
    let (row, _) = ui.allocate_exact_size(vec2(WIDTH, SIZE), Sense::hover());
    let stars = (1..=STARS).map(|star| {
        let corner = row.min + vec2(f32::from(star - 1) * SIZE, 0.0);
        let place = Rect::from_min_size(corner, egui::Vec2::splat(SIZE));
        let id = ui.scope_id().with(("star", star));
        let response = ui.interact(place, id, Sense::click());
        response.widget_info(|| {
            let name = format!("Rate {}", counted(star.into(), "star"));
            WidgetInfo::selected(Role::Button, true, rating == Some(star), name)
        });
        let response = if rating == Some(star) {
            response.on_hover_text("Click again to take the rating away")
        } else {
            response
        };
        (star, response)
    });
    let stars: Vec<_> = stars.collect();
    // What a click would give, while the mouse is there.
    let hovered = stars.iter().find(|(_, response)| response.hovered());
    let full = hovered.map(|(star, _)| *star).or(rating).unwrap_or(0);
    for (star, response) in &stars {
        let colour = if *star <= full { INK } else { EDGE };
        let centre = response.rect.center();
        icons::paint(ui.painter(), Icon::Star, centre, SIZE - 2.0, colour);
    }
    let clicked = stars.iter().find(|(_, response)| response.clicked());
    clicked.map(|(star, _)| *star)
}

/// Which plays are whose, and when the last one was.
pub fn plays(details: &Details) -> String {
    let [own, serato] = details.plays;
    let last = details.last_played.map(local_date);
    let last = last.map(|date| format!("\nLast played in looped on {date}"));
    let last = last.unwrap_or_default();
    format!("{own} in looped, {serato} in Serato{last}")
}

/// As "1 star" and "2 stars".
pub fn counted(count: u32, name: &str) -> String {
    match count {
        1 => format!("1 {name}"),
        _ => format!("{count} {name}s"),
    }
}
