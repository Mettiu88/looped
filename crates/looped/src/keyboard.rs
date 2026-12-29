//! What the keys do. See `docs/features/keyboard.md`.

use std::collections::BTreeMap;

use eframe::egui::{self, Key};
use looped_engine::DeckId;
use serde::{Deserialize, Serialize};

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

/// What a key is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    /// To the deck of a side.
    Deck(usize, Action),
    /// Brings the crossfader to an end.
    Cut(f32),
}

/// Every action has two keys: for the two decks, or for the two hands.
pub const ACTIONS: usize = 8 + PAD_KEYS;
/// The places where a key can be: an action after the other.
pub const PLACES: usize = 2 * ACTIONS;

/// How an action is written in the settings and in the window, and its usual keys.
const USUAL: [(&str, &str, [Key; 2]); ACTIONS] = [
    ("play", "Play and pause", [Key::A, Key::L]),
    ("cue", "Cue point", [Key::S, Key::K]),
    ("slower", "Slow down", [Key::Q, Key::O]),
    ("faster", "Push", [Key::W, Key::P]),
    ("sync", "SYNC", [Key::E, Key::I]),
    ("loop", "Loop", [Key::D, Key::J]),
    ("pad 1", "Pad 1, with Shift 5", [Key::Num1, Key::Num7]),
    ("pad 2", "Pad 2, with Shift 6", [Key::Num2, Key::Num8]),
    ("pad 3", "Pad 3, with Shift 7", [Key::Num3, Key::Num9]),
    ("pad 4", "Pad 4, with Shift 8", [Key::Num4, Key::Num0]),
    ("cut left", "Crossfader to the left", [Key::Z, Key::N]),
    ("cut right", "Crossfader to the right", [Key::X, Key::M]),
];

fn does(place: usize) -> Does {
    let action = match place / 2 {
        0 => Action::Play,
        1 => Action::Cue,
        2 => Action::Slower,
        3 => Action::Faster,
        4 => Action::Sync,
        5 => Action::Loop,
        10 => return Does::Cut(-1.0),
        11 => return Does::Cut(1.0),
        pad => Action::Pad(pad - 6),
    };
    Does::Deck(place % 2, action)
}

/// The action of a place, without its side.
pub fn action_name(place: usize) -> &'static str {
    USUAL[place / 2].1
}

/// The same with its side, or with its hand.
pub fn place_name(place: usize) -> String {
    let which = match (does(place), place % 2) {
        (Does::Deck(..), 0) => "left deck",
        (Does::Deck(..), _) => "right deck",
        (Does::Cut(_), 0) => "first key",
        (Does::Cut(_), _) => "second key",
    };
    format!("{}, {which}", action_name(place))
}

/// A key, by its place on the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub key: Key,
    /// What is written on it.
    pub printed: String,
}

impl Chosen {
    fn usual(place: usize) -> Self {
        let key = USUAL[place / 2].2[place % 2];
        Self {
            key,
            printed: key.name().into(),
        }
    }
}

/// Whether a key has no meaning of its own.
pub fn can_be_chosen(key: Key) -> bool {
    let is_among = |first: Key, last: Key| (first..=last).contains(&key);
    is_among(Key::A, Key::Z)
        || is_among(Key::Num0, Key::Num9)
        || is_among(Key::F1, Key::F12)
        || matches!(
            key,
            Key::Space
                | Key::Comma
                | Key::Minus
                | Key::Period
                | Key::Plus
                | Key::Equals
                | Key::Semicolon
                | Key::Quote
                | Key::Slash
                | Key::Backslash
                | Key::OpenBracket
                | Key::CloseBracket
                | Key::Backtick
        )
}

/// How they are saved: only those that are not the usual ones. The name of the key and, after a
/// space, what is printed on it, or nothing if there is no key.
type Saved = BTreeMap<String, String>;

/// The key of every place. No key is there twice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub struct Keys([Option<Chosen>; PLACES]);

impl Default for Keys {
    fn default() -> Self {
        Self(std::array::from_fn(|place| Some(Chosen::usual(place))))
    }
}

fn saved_name(place: usize) -> String {
    let side = ["left", "right"][place % 2];
    format!("{}, {side}", USUAL[place / 2].0)
}

impl From<Saved> for Keys {
    fn from(saved: Saved) -> Self {
        let mut keys = Self(std::array::from_fn(|_| None));
        let mut missing = Vec::new();
        for place in 0..PLACES {
            let Some(written) = saved.get(&saved_name(place)) else {
                missing.push(place);
                continue;
            };
            if written.is_empty() {
                continue;
            }
            let (name, printed) = written.split_once(' ').unwrap_or((written, written));
            let key = Key::from_name(name).filter(|key| can_be_chosen(*key));
            match key.filter(|key| keys.place(*key).is_none()) {
                Some(key) => {
                    // Whatever is written in the file, it has to fit.
                    let printed = printed.chars().take(5).collect();
                    keys.0[place] = Some(Chosen { key, printed });
                }
                None => missing.push(place),
            }
        }
        // The usual ones, where they are free.
        for place in missing {
            let usual = Chosen::usual(place);
            if keys.place(usual.key).is_none() {
                keys.0[place] = Some(usual);
            }
        }
        keys
    }
}

impl From<Keys> for Saved {
    fn from(keys: Keys) -> Self {
        let all = keys.0.into_iter().enumerate();
        let changed = all.filter(|(place, chosen)| *chosen != Some(Chosen::usual(*place)));
        changed
            .map(|(place, chosen)| {
                let written =
                    chosen.map(|chosen| format!("{} {}", chosen.key.name(), chosen.printed));
                (saved_name(place), written.unwrap_or_default())
            })
            .collect()
    }
}

impl Keys {
    /// Where a key is.
    pub fn place(&self, key: Key) -> Option<usize> {
        let is_it = |chosen: &Option<Chosen>| chosen.as_ref().is_some_and(|it| it.key == key);
        self.0.iter().position(is_it)
    }

    pub fn does(&self, key: Key) -> Option<Does> {
        self.place(key).map(does)
    }

    /// What is printed on the key of a place, or nothing.
    pub fn printed(&self, place: usize) -> &str {
        self.0[place].as_ref().map_or("", |chosen| &chosen.printed)
    }

    /// The same for an action.
    pub fn name(&self, deck: DeckId, action: Action) -> &str {
        let wanted = Does::Deck(deck.side(), action);
        let place = (0..PLACES).find(|place| does(*place) == wanted);
        place.map_or("", |place| self.printed(place))
    }

    /// The keys that bring the crossfader to an end.
    pub fn cuts(&self, end: f32) -> String {
        let places = (0..PLACES).filter(|place| does(*place) == Does::Cut(end));
        let printed = places.map(|place| self.printed(place));
        let printed: Vec<_> = printed.filter(|printed| !printed.is_empty()).collect();
        printed.join(" or ")
    }

    pub fn clear(&mut self, place: usize) {
        self.0[place] = None;
    }

    /// Gives a key to a place. If it was in another one, that one takes the key of this.
    pub fn set(&mut self, place: usize, chosen: Chosen) {
        let previous = self.0[place].take();
        if let Some(other) = self.place(chosen.key) {
            self.0[other] = previous;
        }
        self.0[place] = Some(chosen);
    }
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

    fn read(saved: &[(&str, &str)]) -> Keys {
        let saved = saved
            .iter()
            .map(|(place, key)| (String::from(*place), String::from(*key)));
        saved.collect::<Saved>().into()
    }

    #[test]
    fn no_key_does_two_things() {
        let keys = Keys::default();
        for place in 0..PLACES {
            let key = Chosen::usual(place).key;
            assert_eq!(keys.place(key), Some(place));
            assert!(can_be_chosen(key));
        }
    }

    #[test]
    fn keys_are_read_as_they_were_written() {
        let mut keys = Keys::default();
        assert!(Saved::from(keys.clone()).is_empty());
        let chosen = |key, printed: &str| Chosen {
            key,
            printed: printed.into(),
        };
        keys.set(0, chosen(Key::S, "S"));
        keys.set(5, chosen(Key::Semicolon, "Ò"));
        keys.clear(9);
        assert_eq!(keys.does(Key::A), Some(Does::Deck(0, Action::Cue)));
        let saved = Saved::from(keys.clone());
        assert_eq!(saved.len(), 4);
        assert_eq!(Keys::from(saved), keys);
    }

    #[test]
    fn wrong_keys_are_the_usual_ones_if_free() {
        let wrong = [("play, left", "Escape"), ("cue, left", "?"), ("none", "A")];
        assert_eq!(read(&wrong), Keys::default());
        // The same key twice: the first has it.
        let keys = read(&[("play, left", "G G"), ("cue, left", "G G")]);
        assert_eq!(keys.printed(0), "G");
        assert_eq!(keys.printed(2), "S");
        // The usual one was given to something else.
        let keys = read(&[("play, left", "S S")]);
        assert_eq!((keys.printed(0), keys.printed(2)), ("S", ""));
        assert_eq!(keys.does(Key::A), None);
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
