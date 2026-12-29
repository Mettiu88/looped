//! The pads of a deck, with their modes and the loop buttons.

use eframe::egui::{self, Color32, RichText, vec2};
use looped_engine::DeckId;
use serde::{Deserialize, Serialize};

use crate::console::Event;
use crate::deck::Deck;
use crate::keyboard::{Action, Keys};
use crate::points::{COLOURS, Colour, Kind, SLOTS};
use crate::sampler::Sampler;
use crate::style::{Button, TIGHT};

/// Beats of the automatic loops.
pub const LENGTHS: [f64; SLOTS] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
/// How many pads have a key. With Shift it is for as many others.
pub const PAD_KEYS: usize = SLOTS / 2;
/// Of a pad, in a second.
const BLINKS: f64 = 2.0;
/// Beats of the jumps.
pub const JUMPS: [f64; SLOTS] = [-1.0, -2.0, -4.0, -8.0, 1.0, 2.0, 4.0, 8.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    HotCue,
    AutoLoop,
    /// Loops that last as long as they are held. On the console, the previous mode and Shift.
    Roll,
    SavedLoops,
    BeatJump,
    /// Chosen on the console: the window has a panel for it.
    Sampler,
    /// Chosen on the console, which moves the crossfader by itself: here the pads do nothing.
    FaderCuts,
}

impl Mode {
    /// With what is written on their buttons, where there is little room, and their names.
    const ALL: [(Self, &str, &str); 5] = [
        (Self::HotCue, "Hot Cue", "Hot Cue"),
        (Self::AutoLoop, "Auto Loop", "Auto Loop"),
        (Self::Roll, "Roll", "Roll"),
        (Self::SavedLoops, "Saved", "Saved Loops"),
        (Self::BeatJump, "Jump", "Beat Jump"),
    ];

    /// The points the pads hold, if they do.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::HotCue => Some(Kind::HotCue),
            Self::SavedLoops => Some(Kind::Loop),
            _ => None,
        }
    }
}

/// The loop that is playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveLoop {
    /// In seconds, like the end.
    pub start: f64,
    pub end: f64,
    /// Its length, if it is automatic.
    pub beats: Option<f64>,
    /// The place where it is saved.
    pub saved: Option<usize>,
    pub roll: bool,
}

pub fn colour(colour: Colour) -> Color32 {
    let [red, green, blue] = colour;
    Color32::from_rgb(red, green, blue)
}

/// Black or white, whichever can be read on a colour.
pub fn text_on(colour: Colour) -> Color32 {
    let [red, green, blue] = colour.map(u32::from);
    if red * 3 + green * 6 + blue > 1_400 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// What the user did on the pads.
#[derive(Default)]
pub struct Touched {
    pub events: Vec<Event>,
    /// A name or a colour was changed, or a point deleted.
    pub points_changed: bool,
}

impl Deck {
    /// Whether a pad is lit: it contains something, its loop is playing, or it is jumping. A
    /// sound that is playing blinks.
    pub fn is_pad_lit(&self, slot: usize, sampler: &Sampler, time: f64) -> bool {
        match self.pad_mode {
            Mode::HotCue | Mode::SavedLoops => {
                let kind = self.pad_mode.kind();
                kind.is_some_and(|kind| self.points.get(kind, slot).is_some())
            }
            Mode::AutoLoop | Mode::Roll => {
                let beats = self.looping.and_then(|active| active.beats);
                beats == Some(LENGTHS[slot])
            }
            Mode::BeatJump => self.pressed_pads[slot] && self.grid().is_some(),
            Mode::FaderCuts => false,
            Mode::Sampler => {
                let (is_full, is_playing) = sampler.state(slot);
                is_full && !(is_playing && (time * BLINKS).fract() >= 0.5)
            }
        }
    }

    fn is_pad_enabled(&self, slot: usize, sampler: &Sampler) -> bool {
        match self.pad_mode {
            Mode::HotCue => self.track.is_some(),
            Mode::AutoLoop | Mode::Roll | Mode::BeatJump => self.grid().is_some(),
            Mode::SavedLoops => {
                self.points.get(Kind::Loop, slot).is_some()
                    || self.looping.is_some_and(|active| !active.roll)
            }
            Mode::Sampler => sampler.state(slot).0,
            Mode::FaderCuts => false,
        }
    }

    fn pad_text(&self, slot: usize, sampler: &Sampler) -> String {
        match self.pad_mode {
            Mode::HotCue | Mode::SavedLoops => {
                let kind = self.pad_mode.kind();
                let point = kind.and_then(|kind| self.points.get(kind, slot));
                let name = point.map_or("", |point| &point.name);
                format!("{} {name}", slot + 1).trim_end().into()
            }
            Mode::AutoLoop | Mode::Roll => match LENGTHS[slot] {
                0.25 => "1/4".into(),
                0.5 => "1/2".into(),
                beats => format!("{beats}"),
            },
            Mode::BeatJump => format!("{:+}", JUMPS[slot]),
            Mode::FaderCuts => "Cut".into(),
            Mode::Sampler => {
                let name = sampler.sample(slot).map_or("", |sample| &sample.name);
                format!("{} {name}", slot + 1).trim_end().into()
            }
        }
    }

    /// The eight pads, one beside the other in the whole width.
    /// `keys` are those that press them too, if they are on.
    pub fn show_pads(
        &mut self,
        ui: &mut egui::Ui,
        deck: DeckId,
        sampler: &Sampler,
        keys: Option<&Keys>,
    ) -> Touched {
        let mut touched = Touched::default();
        ui.spacing_mut().item_spacing.x = 4.0;
        let space = ui.spacing().item_spacing.x * (SLOTS - 1) as f32;
        let size = vec2(
            (ui.available_width() - space) / SLOTS as f32,
            ui.available_height(),
        );
        for slot in 0..SLOTS {
            let response = self.show_pad(ui, deck, slot, size, sampler, &mut touched);
            let key = keys.map_or("", |keys| keys.name(deck, Action::Pad(slot % PAD_KEYS)));
            if !key.is_empty() {
                let shift = if slot < PAD_KEYS { "" } else { "Shift+" };
                response.on_hover_text(format!("Pad {} [{shift}{key}]", slot + 1));
            }
        }
        touched
    }

    /// The modes of the pads, and the buttons of the loop.
    pub fn show_modes(&mut self, ui: &mut egui::Ui, deck: DeckId, loop_key: &str) -> Vec<Event> {
        let mut events = Vec::new();
        let button = |name: &str, hint, text, enabled, selected| Button {
            name: format!("{name} {deck:?}"),
            hint,
            text,
            enabled,
            selected,
            size: vec2(0.0, 24.0),
            padding: TIGHT,
            ..Default::default()
        };
        for (mode, text, name) in Mode::ALL {
            let selected = self.pad_mode == mode;
            let button = button(name, "what the pads do", text, true, selected);
            if button.show(ui).clicked() {
                self.pad_mode = mode;
            }
        }
        ui.add_space(6.0);
        let has_track = self.track.is_some();
        let is_looping = self.looping.is_some();
        let has_in = self.loop_in.is_some();
        let can_loop = is_looping || self.grid().is_some();
        for (text, name, hint, enabled, selected, event) in [
            (
                "In",
                "Loop in",
                "where a loop begins",
                has_track,
                has_in,
                Event::LoopIn(deck),
            ),
            (
                "Out",
                "Loop out",
                "where it ends, and starts to repeat",
                has_in,
                false,
                Event::LoopOut(deck),
            ),
            (
                "Loop",
                "Loop",
                "repeats 4 beats, or stops repeating",
                can_loop,
                is_looping,
                Event::Loop(deck),
            ),
            (
                "1/2",
                "Halve loop",
                "half as long",
                is_looping,
                false,
                Event::HalveLoop(deck),
            ),
            (
                "×2",
                "Double loop",
                "twice as long",
                is_looping,
                false,
                Event::DoubleLoop(deck),
            ),
        ] {
            let mut button = button(name, hint, text, enabled, selected);
            if name == "Loop" {
                button.key = loop_key.into();
            }
            if button.show(ui).clicked() {
                events.push(event);
            }
        }
        events
    }

    /// Brings back what is saved in the file, if there is something.
    pub fn show_serato(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let from_serato = self.track.as_ref().map(|track| &track.serato);
        if from_serato.is_some_and(|points| !points.is_empty()) {
            let button = Button {
                name: format!("Read from Serato again {deck:?}"),
                hint: "brings back the cues and loops saved in the file",
                text: "Serato",
                size: vec2(0.0, 20.0),
                padding: TIGHT,
                ..Default::default()
            };
            if button.show(ui).clicked() {
                self.asking_for_serato = true;
            }
        }
    }

    fn show_pad(
        &mut self,
        ui: &mut egui::Ui,
        deck: DeckId,
        slot: usize,
        size: egui::Vec2,
        sampler: &Sampler,
        touched: &mut Touched,
    ) -> egui::Response {
        let kind = self.pad_mode.kind();
        let point = kind.and_then(|kind| self.points.get(kind, slot));
        let mut text = RichText::new(self.pad_text(slot, sampler));
        let mut button = egui::Button::new("");
        if let Some(point) = point {
            text = text.color(text_on(point.colour));
            button = button.fill(colour(point.colour));
        }
        let is_on = match self.pad_mode {
            Mode::Sampler => sampler.state(slot).1,
            _ => kind.is_none() && self.is_pad_lit(slot, sampler, 0.0),
        };
        button = button.selected(is_on);
        let is_holdable = matches!(self.pad_mode, Mode::HotCue | Mode::Roll | Mode::Sampler);
        if is_holdable {
            // A click alone would end by itself after 0.8 seconds.
            button = button.sense(egui::Sense::click_and_drag());
        }
        let has_point = point.is_some();
        let enabled = self.is_pad_enabled(slot, sampler);
        let response = ui.add_enabled_ui(enabled, |ui| ui.add_sized(size, button));
        let response = response.inner;
        let font = egui::TextStyle::Button.resolve(ui.style());
        let colour = match point {
            Some(point) => text_on(point.colour),
            None if enabled => ui.visuals().strong_text_color(),
            None => ui.visuals().weak_text_color(),
        };
        // Long names are cut at the edge.
        let painter = ui.painter_at(response.rect.shrink(2.0));
        let galley = painter.layout_no_wrap(text.text().into(), font, colour);
        let room = response.rect.width() - galley.size().x;
        let left = response.rect.left() + (room / 2.0).max(4.0);
        let top = response.rect.center().y - galley.size().y / 2.0;
        painter.galley(egui::pos2(left, top), galley, colour);

        let name = format!("Pad {} {deck:?}", slot + 1);
        let response = response.accessible_name(name);
        // The mode may have changed while it was held.
        let is_left = ui.input(|input| input.pointer.primary_down());
        let held = is_holdable && is_left && response.is_pointer_button_down_on();
        if held != (self.window_pad == Some(slot)) {
            self.window_pad = held.then_some(slot);
            let shift = self.pad_mode == Mode::Roll;
            touched.events.push(Event::Pad(deck, slot, held, shift));
        } else if response.clicked() {
            // One that can be held gets here if it was pressed and released between two redraws.
            let shift = self.pad_mode == Mode::Roll;
            for pressed in [true, false] {
                touched.events.push(Event::Pad(deck, slot, pressed, shift));
            }
        }
        if let Some(kind) = kind.filter(|_| has_point) {
            response.context_menu(|ui| {
                touched.points_changed |= self.edit_point(ui, kind, slot);
            });
        }
        response
    }

    /// Name, colour and a button to delete. Returns whether something has changed.
    fn edit_point(&mut self, ui: &mut egui::Ui, kind: Kind, slot: usize) -> bool {
        let place = self.points.slot(kind, slot);
        let Some(point) = place else {
            ui.close();
            return false;
        };
        let name = egui::TextEdit::singleline(&mut point.name)
            .hint_text("Name")
            .desired_width(180.0);
        let mut changed = ui.add(name).accessible_name("Name").changed();
        ui.horizontal(|ui| {
            for (name, choice) in COLOURS {
                let button = egui::Button::new("  ")
                    .fill(colour(choice))
                    .selected(point.colour == choice);
                let button = ui.add(button).on_hover_text(name);
                if button.accessible_name(name).clicked() {
                    point.colour = choice;
                    changed = true;
                }
            }
        });
        if ui.button("Delete").clicked() {
            *place = None;
            changed = true;
            ui.close();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_can_be_read_on_every_colour() {
        assert_eq!(text_on([0xCC, 0xCC, 0]), Color32::BLACK);
        assert_eq!(text_on([0xCC, 0, 0]), Color32::WHITE);
        assert_eq!(text_on([0, 0, 0xCC]), Color32::WHITE);
        assert_eq!(text_on([255; 3]), Color32::BLACK);
    }
}
