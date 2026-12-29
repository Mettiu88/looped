//! What `App` does with the keyboard. See `docs/features/keyboard.md`.

use eframe::egui::{self, Key};
use looped_engine::DeckId;

use super::App;
use crate::console::Event;
use crate::keyboard::{self, Action, Does, Held, Stroke};
use crate::pads::{Mode, PAD_KEYS};

impl App {
    /// To be called before anything is drawn: who is writing is who was a moment ago.
    pub(super) fn follow_keyboard(&mut self, ui: &egui::Ui) {
        let is_searching = self.library.is_searching(ui);
        let is_writing = ui.ctx().text_edit_focused();
        // With Tab a control was chosen, and the arrows are for it.
        let is_on_a_control = !is_writing && ui.ctx().egui_wants_keyboard_input();
        for stroke in keyboard::strokes(ui) {
            if !stroke.pressed {
                self.key_released(stroke.key);
            } else if self.shows_preferences {
                // Everything behind them waits.
            } else if stroke.with_others {
                if stroke.key == Key::F && ui.input(|input| input.modifiers.command) {
                    self.library.start_searching(ui);
                }
            } else if matches!(stroke.key, Key::ArrowUp | Key::ArrowDown) {
                if is_searching || !(is_writing || is_on_a_control) {
                    self.library.stop_searching(ui);
                    let step = if stroke.key == Key::ArrowUp { -1 } else { 1 };
                    self.library.step(step);
                }
            } else if !is_writing && self.preferences.shortcuts && !stroke.repeat {
                self.key_pressed(stroke);
            }
        }
    }

    fn key_pressed(&mut self, stroke: Stroke) {
        let key = stroke.key;
        if stroke.shift && matches!(key, Key::ArrowLeft | Key::ArrowRight) {
            let deck = self.chosen[usize::from(key == Key::ArrowRight)];
            self.handle(Event::Load(deck));
        }
        let (side, action) = match self.preferences.keys.does(key) {
            Some(Does::Deck(side, action)) => (side, action),
            Some(Does::Cut(end)) => {
                let position = self.keyboard.press_cut(key, end, self.crossfader);
                self.move_crossfader(position);
                return;
            }
            None => return,
        };
        let deck = self.chosen[side];
        let action = match action {
            Action::Pad(slot) if stroke.shift => Action::Pad(slot + PAD_KEYS),
            action => action,
        };
        match action {
            Action::Play => self.handle(Event::Play(deck)),
            Action::Sync if self.can_sync(deck) => self.handle(Event::Sync(deck)),
            Action::Sync => {}
            Action::Loop => self.handle(Event::Loop(deck)),
            Action::Cue | Action::Slower | Action::Faster | Action::Pad(_) => {
                if self.keyboard.held.iter().all(|held| held.key != key) {
                    self.keyboard.held.push(Held { key, deck, action });
                    self.hold(deck, action, true);
                }
            }
        }
    }

    fn key_released(&mut self, key: Key) {
        if let Some(position) = self.keyboard.release_cut(key) {
            self.move_crossfader(position);
        }
        let held = self.keyboard.held.iter().position(|held| held.key == key);
        if let Some(index) = held {
            let held = self.keyboard.held.remove(index);
            self.hold(held.deck, held.action, false);
        }
    }

    /// Does what acts while a key is held, or ends it.
    fn hold(&mut self, deck: DeckId, action: Action, pressed: bool) {
        match action {
            Action::Cue => self.handle(Event::Cue(deck, pressed)),
            Action::Slower | Action::Faster => {
                self.handle(Event::Bend(deck, self.keyboard.bend(deck)));
            }
            Action::Pad(slot) => {
                let is_roll = self.decks[deck as usize].pad_mode == Mode::Roll;
                self.handle(Event::Pad(deck, slot, pressed, is_roll));
            }
            Action::Play | Action::Sync | Action::Loop => {}
        }
    }

    /// Another window is in front, and nobody will say when the keys go up.
    pub(super) fn release_keyboard(&mut self) {
        if let Some(position) = self.keyboard.end_cuts() {
            self.move_crossfader(position);
        }
        while let Some(held) = self.keyboard.held.pop() {
            self.hold(held.deck, held.action, false);
        }
    }

    /// The key of an action for the hints, if the keys are on.
    pub(super) fn key_name(&self, deck: DeckId, action: Action) -> String {
        match self.preferences.shortcuts {
            true => self.preferences.keys.name(deck, action).into(),
            false => String::new(),
        }
    }
}
