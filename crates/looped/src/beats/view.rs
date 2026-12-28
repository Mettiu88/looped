//! The corrections of the beat grid of a deck, in the panel that Grid opens.

use eframe::egui::{self, vec2};
use looped_engine::DeckId;

use super::{Grid, TrackBeats};
use crate::style::{Button, TIGHT};

const NUDGE: f64 = 0.01;

/// What the corrections start from.
pub struct State {
    /// None while they are being looked for.
    pub beats: Option<TrackBeats>,
    /// In seconds.
    pub position: f64,
    pub playing: bool,
}

/// What the user asked for.
pub enum Change {
    Tap,
    /// A new grid, or None to go back to the one found by the computer.
    Correct(Option<Grid>),
}

pub fn show(ui: &mut egui::Ui, deck: DeckId, state: &State) -> Option<Change> {
    let mut change = None;
    let grid = state.beats.and_then(|beats| beats.grid());
    let mut button = |text: &str, name: &str, hint: &str, enabled: bool| {
        let button = Button {
            name: format!("{name} {deck:?}"),
            hint,
            text,
            enabled,
            size: vec2(28.0, 24.0),
            padding: TIGHT,
            ..Default::default()
        };
        button.show(ui).clicked()
    };
    let with_bpm = |change: &dyn Fn(f64) -> f64| grid.map(|grid| grid.with_bpm(change(grid.bpm)));
    let from_here = grid.map(|grid| Grid {
        first_beat: state.position,
        ..grid
    });
    for (text, name, hint, corrected) in [
        (
            "×2",
            "Double BPM",
            "if it was found at half speed",
            with_bpm(&|bpm| bpm * 2.0),
        ),
        (
            "÷2",
            "Halve BPM",
            "if it was found at double speed",
            with_bpm(&|bpm| bpm / 2.0),
        ),
        (
            "BPM −",
            "Decrease BPM",
            "by 0.01",
            with_bpm(&|bpm| bpm - NUDGE),
        ),
        (
            "BPM +",
            "Increase BPM",
            "by 0.01",
            with_bpm(&|bpm| bpm + NUDGE),
        ),
        (
            "Beat 1 here",
            "Beat 1 here",
            "a bar begins at this point",
            from_here,
        ),
    ] {
        if button(text, name, hint, corrected.is_some()) {
            change = Some(Change::Correct(corrected));
        }
    }
    // While paused every press would be at the same point.
    let can_tap = state.beats.is_some() && state.playing;
    if button("Tap", "Tap", "press it at every beat", can_tap) {
        change = Some(Change::Tap);
    }
    let is_corrected = state.beats.is_some_and(|beats| beats.corrected.is_some());
    let hint = "back to the one found by the computer";
    if button("Reset", "Reset grid", hint, is_corrected) {
        change = Some(Change::Correct(None));
    }
    change
}
