//! The panel on the right of the list, with the selected track in large.

use super::details::length;
use super::rating::{self, counted, plays, show_stars};
use super::view::{Around, Request, write};
use super::{Library, track_key, written_bpm};
use crate::covers::Size;
use crate::icons::Icon;
use crate::style::{self, Button, DIM, INK};
use crate::waveform_view;
use eframe::egui::{self, Rect, Sense, Stroke, WidgetInfo, vec2};

pub const WIDTH: f32 = 260.0;
const GAP: f32 = 6.0;
const LINE: f32 = 18.0;
const BUTTONS: f32 = 26.0;
/// Width of the button with the headphones.
const PRELISTEN: f32 = 40.0;
const STARS: f32 = rating::SIZE;
/// Of the wave: where there is little room, and otherwise.
const WAVES: [f32; 2] = [24.0, 40.0];
/// Of the cover. From the last one on the texts are below it, and not beside.
const COVERS: [f32; 3] = [40.0, 110.0, 150.0];

/// Where each thing is, in the room there is.
struct Places {
    cover: Rect,
    /// Title, artist and the rest, one per line.
    texts: Rect,
    /// None if there is no room, as for the facts: what matters more comes first.
    wave: Option<Rect>,
    facts: Option<Rect>,
    /// The stars, and how many times it was played.
    habits: Option<Rect>,
    buttons: Rect,
}

impl Places {
    fn new(room: Rect) -> Self {
        // With more room than everything needs, the rest stays empty at the bottom.
        let most = room.width() + 5.0 * LINE + WAVES[1] + STARS + BUTTONS + 5.0 * GAP;
        let room = room.with_max_y(room.bottom().min(room.top() + most));
        let row = |bottom: f32, height: f32| {
            Rect::from_x_y_ranges(room.x_range(), bottom - height..=bottom)
        };
        let spare = room.height() - (COVERS[0] + GAP + BUTTONS);
        let [low, high] = WAVES.map(|height| height + GAP);
        let has_facts = spare >= low + LINE + GAP;
        let has_habits = spare >= low + LINE + STARS + 2.0 * GAP;
        let wave = match spare {
            _ if spare < low => None,
            _ if spare < high + LINE + STARS + 2.0 * GAP => Some(WAVES[0]),
            _ => Some(WAVES[1]),
        };
        // From the bottom up; the cover takes what is left.
        let buttons = row(room.bottom(), BUTTONS);
        let habits = has_habits.then(|| row(buttons.top() - GAP, STARS));
        let last = habits.unwrap_or(buttons);
        let facts = has_facts.then(|| row(last.top() - GAP, LINE));
        let last = facts.unwrap_or(last);
        let wave = wave.map(|height| row(last.top() - GAP, height));
        let last = wave.unwrap_or(last);
        let left = room.with_max_y(last.top() - GAP);
        let lines = 4.0 * LINE;
        let below = (left.height() - lines - GAP).min(room.width());
        let (cover, texts) = if below >= COVERS[2] {
            let cover = Rect::from_min_size(left.min, vec2(below, below));
            let cover = cover.translate(vec2((room.width() - below) / 2.0, 0.0));
            (cover, left.with_min_y(cover.bottom() + GAP))
        } else {
            let side = left.height().clamp(0.0, COVERS[1]);
            let cover = Rect::from_min_size(left.min, vec2(side, side));
            (cover, left.with_min_x(cover.right() + 2.0 * GAP))
        };
        Self {
            cover,
            texts,
            wave,
            facts,
            habits,
            buttons,
        }
    }
}

impl Library {
    pub(super) fn show_panel(&mut self, ui: &mut egui::Ui, around: &Around) -> Option<Request> {
        let room = ui.max_rect().shrink2(vec2(8.0, 5.0));
        let Some(entry) = self.selected().cloned() else {
            let text = "Choose a track to see it here";
            write(ui, room.with_max_y(room.top() + LINE), text, DIM);
            style::say(ui, room, "nothing chosen", text);
            return None;
        };
        let (title, places) = (&entry.title, Places::new(room));

        let large = self.covers.get(&entry.key, &entry.path, Size::Large);
        // Which is there before.
        let small = || self.covers.get(&entry.key, &entry.path, Size::Small);
        let cover = large.or_else(small);
        style::cover(ui.painter(), places.cover, cover, DIM);
        if cover.is_some() {
            let text = format!("Large cover of {title}");
            style::say(ui, places.cover, "large cover", &text);
        }

        let mut request = None;
        let details = self.details.of(&entry);
        let lines = [
            (&**title, INK),
            (&entry.artist, INK),
            (&entry.album, DIM),
            (details.comment, DIM),
        ];
        let mut y = places.texts.top();
        let mut written = Vec::new();
        for (text, colour) in lines.into_iter().filter(|(text, _)| !text.is_empty()) {
            let line = places.texts.with_min_y(y).with_max_y(y + LINE);
            if line.bottom() > places.texts.bottom() + 1.0 {
                break;
            }
            write(ui, line, text, colour);
            written.push(text);
            y += LINE;
        }
        let texts = format!("Selected track: {}", written.join(", "));
        style::say(ui, places.texts, "texts", &texts);

        if let Some(place) = places.wave {
            ui.painter().rect_filled(place, 3.0, style::PANEL);
            if let Some(wave) = self.waves.get(&entry.key) {
                waveform_view::small(ui.painter(), place, wave);
                let text = format!("Large wave of {title}");
                style::say(ui, place, "large wave", &text);
            }
            let heard = around.hears(&entry).map(|heard| heard.place);
            if around.can_prelisten && entry.exists {
                let bar = ui.interact(place, ui.scope_id().with("prelisten"), Sense::click());
                bar.widget_info(|| {
                    let name = "Prelisten position";
                    WidgetInfo::slider(true, heard.unwrap_or(0.0), name)
                });
                if bar.clicked()
                    && let Some(point) = bar.interact_pointer_pos()
                {
                    let along = (point.x - place.left()) / place.width();
                    request = Some(Request::PrelistenFrom(f64::from(along.clamp(0.0, 1.0))));
                }
                bar.on_hover_text("Click to hear it from there, in the headphones");
            }
            if let Some(heard) = heard {
                let x = place.left() + place.width() * heard as f32;
                let stroke = Stroke::new(2.0, INK);
                ui.painter().vline(x, place.y_range(), stroke);
            }
        }

        if let Some(place) = places.facts {
            let bpm = written_bpm(&self.analysed, &entry);
            let facts = [
                (!bpm.is_empty()).then(|| format!("{bpm} BPM")),
                track_key(&self.analysed, &entry).map(|key| key.code()),
                details.seconds.map(length),
                details.year.map(|year| year.to_string()),
            ];
            let facts: Vec<_> = facts.into_iter().flatten().collect();
            if !facts.is_empty() {
                let facts = facts.join("  ·  ");
                write(ui, place, &facts, DIM);
                style::say(ui, place, "facts", &facts);
            }
        }

        let mut rated = None;
        if let Some(place) = places.habits {
            let mut stars = ui.new_child(egui::UiBuilder::new().max_rect(place));
            rated = show_stars(&mut stars, details.rating);
            let count = details.all_plays();
            if count > 0 {
                let place = place.with_min_x(place.left() + rating::WIDTH + 2.0 * GAP);
                let text = counted(count, "play");
                write(ui, place, &text, DIM);
                let said = style::say(ui, place, "plays", &text);
                said.on_hover_text(plays(&details));
            }
        }

        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let place = egui::UiBuilder::new()
            .max_rect(places.buttons)
            .layout(layout);
        let mut ui = ui.new_child(place);
        ui.spacing_mut().item_spacing.x = GAP;
        let prelisten = Button {
            name: "Prelisten".into(),
            size: vec2(PRELISTEN, BUTTONS),
            ..around.prelisten_button(&entry)
        };
        if prelisten.show(&mut ui).clicked() {
            request = Some(Request::Prelisten);
        }
        let room = places.buttons.width() - PRELISTEN - 2.0 * GAP;
        let size = vec2(room / 2.0, BUTTONS);
        for deck in around.chosen {
            let load = Button {
                name: format!("Load on deck {deck:?}"),
                hint: "puts there the track of this panel",
                text: &format!("{deck:?}"),
                icon: Some(Icon::Load),
                enabled: entry.exists,
                size,
                ..Default::default()
            };
            if load.show(&mut ui).clicked() {
                request = Some(Request::Load(deck));
            }
        }
        if let Some(stars) = rated {
            self.rate(&entry.key, stars);
        }
        request
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn everything_is_in_its_place_at_every_height() {
        for height in (72..900).map(|height| height as f32) {
            let room = Rect::from_min_size(pos2(10.0, 20.0), vec2(244.0, height));
            let places = Places::new(room);
            let Places { cover, texts, .. } = places;
            let mut all = vec![cover, texts, places.buttons];
            all.extend(
                places
                    .wave
                    .into_iter()
                    .chain(places.facts)
                    .chain(places.habits),
            );
            for (index, one) in all.iter().enumerate() {
                assert!(room.expand(0.01).contains_rect(*one), "{height}: {one}");
                assert!(one.is_positive(), "{height}: {one}");
                for other in &all[index + 1..] {
                    assert!(!one.shrink(0.01).intersects(*other), "{height}");
                }
            }
            // The title and the artist can always be read.
            assert!(cover.width() >= COVERS[0] - 0.01 && texts.height() >= 2.0 * LINE);
        }
    }
}
