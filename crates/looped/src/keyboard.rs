//! What the keys do. See `docs/features/keyboard.md`.

use eframe::egui::{self, Key};
use looped_engine::DeckId;

use crate::pads::PAD_KEYS;

/// What a key does to a deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play,
    Cue,
    Slower,
    Faster,
    Sync,
    Loop,
    /// One of the first four, or with Shift of the others.
    Pad(usize),
}

/// For each action, the key of the left deck and that of the right one.
const DECK_KEYS: [(Action, [Key; 2]); 6 + PAD_KEYS] = [
    (Action::Play, [Key::A, Key::L]),
    (Action::Cue, [Key::S, Key::K]),
    (Action::Slower, [Key::Q, Key::O]),
    (Action::Faster, [Key::W, Key::P]),
    (Action::Sync, [Key::E, Key::I]),
    (Action::Loop, [Key::D, Key::J]),
    (Action::Pad(0), [Key::Num1, Key::Num7]),
    (Action::Pad(1), [Key::Num2, Key::Num8]),
    (Action::Pad(2), [Key::Num3, Key::Num9]),
    (Action::Pad(3), [Key::Num4, Key::Num0]),
];
/// To the left end of the crossfader and to the right one, for each hand.
const CUT_KEYS: [(Key, f32); 4] = [(Key::Z, -1.0), (Key::N, -1.0), (Key::X, 1.0), (Key::M, 1.0)];

/// The action of a key, with the side it is for.
pub fn action(key: Key) -> Option<(usize, Action)> {
    DECK_KEYS.iter().find_map(|(action, keys)| {
        let side = keys.iter().position(|other| *other == key)?;
        Some((side, *action))
    })
}

/// The key of an action, as it is written in the hints.
pub fn name(deck: DeckId, action: Action) -> &'static str {
    let keys = DECK_KEYS.iter().find(|(other, _)| *other == action);
    keys.map_or("", |(_, keys)| keys[deck.side()].name())
}

/// Where a key brings the crossfader.
pub fn cut(key: Key) -> Option<f32> {
    let found = CUT_KEYS.iter().find(|(other, _)| *other == key);
    found.map(|(_, end)| *end)
}

/// A key that went down or up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub key: Key,
    pub pressed: bool,
    pub repeat: bool,
    pub shift: bool,
    /// Together with Ctrl or Alt it is for something else.
    pub with_others: bool,
}

/// Those since the last redraw. Keys count by their place, whatever is printed on them.
pub fn strokes(ui: &egui::Ui) -> Vec<Stroke> {
    ui.input(|input| {
        let strokes = input.events.iter().filter_map(|event| match *event {
            egui::Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
            } => Some(Stroke {
                key: physical_key.unwrap_or(key),
                pressed,
                repeat,
                shift: modifiers.shift,
                with_others: modifiers.ctrl || modifiers.alt || modifiers.command,
            }),
            _ => None,
        });
        strokes.collect()
    })
}

/// A key that acts for as long as it is held, on the deck that was chosen when it went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub key: Key,
    pub deck: DeckId,
    pub action: Action,
}

/// What is held on the keyboard.
#[derive(Default)]
pub struct Keyboard {
    /// The last pressed is the last.
    pub held: Vec<Held>,
    cuts: Vec<(Key, f32)>,
    /// Where the crossfader was before the first cut.
    before: Option<f32>,
}

impl Keyboard {
    /// The way a deck is being pushed: that of the last key.
    pub fn bend(&self, deck: DeckId) -> i8 {
        let of_deck = self.held.iter().rev().filter(|held| held.deck == deck);
        let mut bends = of_deck.filter_map(|held| match held.action {
            Action::Slower => Some(-1),
            Action::Faster => Some(1),
            _ => None,
        });
        bends.next().unwrap_or(0)
    }

    /// Where the crossfader goes when one of its keys is pressed.
    pub fn press_cut(&mut self, key: Key, end: f32, crossfader: f32) -> f32 {
        self.before.get_or_insert(crossfader);
        self.cuts.retain(|(other, _)| *other != key);
        self.cuts.push((key, end));
        end
    }

    /// The same when it is released: to the end of another key that is still held, or back.
    pub fn release_cut(&mut self, key: Key) -> Option<f32> {
        let count = self.cuts.len();
        self.cuts.retain(|(other, _)| *other != key);
        if self.cuts.len() == count {
            return None;
        }
        match self.cuts.last() {
            Some((_, end)) => Some(*end),
            None => self.before.take(),
        }
    }

    /// The crossfader was moved: it stays there. Otherwise returns where to bring it back.
    pub fn end_cuts(&mut self) -> Option<f32> {
        self.cuts.clear();
        self.before.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_does_two_things() {
        let of_decks = DECK_KEYS.iter().flat_map(|(_, keys)| *keys);
        let mut keys: Vec<_> = of_decks.chain(CUT_KEYS.map(|(key, _)| key)).collect();
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }

    #[test]
    fn the_last_cut_counts() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.press_cut(Key::Z, -1.0, 0.3), -1.0);
        assert_eq!(keyboard.press_cut(Key::X, 1.0, -1.0), 1.0);
        assert_eq!(keyboard.release_cut(Key::X), Some(-1.0));
        assert_eq!(keyboard.release_cut(Key::Z), Some(0.3));
        assert_eq!(keyboard.release_cut(Key::Z), None);
        // Moved by hand meanwhile.
        keyboard.press_cut(Key::Z, -1.0, 0.3);
        keyboard.end_cuts();
        assert_eq!(keyboard.release_cut(Key::Z), None);
    }
}
