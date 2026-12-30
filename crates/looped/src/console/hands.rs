//! The direct path from the hands to the engine, for what cannot wait for the window: wheels and
//! crossfader. See `docs/technical/architecture.md`.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

use looped_engine::{Command, DECKS, DeckId};

use super::platinum_fx::Decoder;
use super::{Event, Model, pro_fx};
use crate::audio::Sender;

/// How far a step of the wheel moves a track under a hand, in seconds. A turn has about 1,000
/// steps, and is a turn of a record at 33 1/3.
pub const STEP: f64 = 0.0018;

/// What the wheel is being used for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    /// A hand was put on the platter, or taken away.
    Hold(DeckId, bool),
    /// Steps under the hand.
    Scratch(DeckId, i32),
    /// Steps with Shift held.
    Travel(DeckId, i32),
    /// Steps of the edge, or of a wheel that was let go.
    Push(DeckId, i32),
}

/// Tells the uses of the wheels apart. The thread of the console and the window have one each
/// and, as they see the same events, they agree.
#[derive(Default)]
pub struct Wheels {
    /// For each side: a change of deck may come between the press and the release.
    shift: [bool; 2],
    held: [bool; DECKS],
}

impl Wheels {
    pub fn is_shift_held(&self) -> bool {
        self.shift.contains(&true)
    }

    /// Whether a hand is on the platter of a deck.
    pub fn is_held(&self, deck: DeckId) -> bool {
        self.held[deck as usize]
    }

    /// `scratch` tells whether a deck can be scratched.
    pub fn take(&mut self, event: &Event, scratch: impl Fn(DeckId) -> bool) -> Option<Use> {
        let shift = self.is_shift_held();
        match *event {
            Event::Shift(deck, pressed) => {
                self.shift[deck.side()] = pressed;
                None
            }
            // The other deck of that side has lost its wheel.
            Event::Choose(deck) => {
                let deck = deck.sibling();
                let held = std::mem::take(&mut self.held[deck as usize]);
                held.then_some(Use::Hold(deck, false))
            }
            Event::Touch(deck, touched) => {
                let held = touched && !shift && scratch(deck);
                // If the deck was changed in the window, that is where the hand was.
                self.held[deck.sibling() as usize] = false;
                let before = std::mem::replace(&mut self.held[deck as usize], held);
                (held != before).then_some(Use::Hold(deck, held))
            }
            Event::Jog(deck, steps) if self.held[deck as usize] => Some(Use::Scratch(deck, steps)),
            Event::Jog(deck, steps) if shift => Some(Use::Travel(deck, steps)),
            Event::Jog(deck, steps) => Some(Use::Push(deck, steps)),
            _ => None,
        }
    }
}

/// What the window and the thread of the console share.
#[derive(Default)]
pub struct Hands {
    /// To the engine that is playing now.
    engine: Mutex<Option<Sender>>,
    /// Decks whose Scratch button is off.
    no_scratch: [AtomicBool; DECKS],
    /// Whether each side is for its second deck, C or D. Only for consoles that do not say it.
    second: [AtomicBool; 2],
}

impl Hands {
    /// A new engine takes the place of the previous one.
    pub fn connect(&self, engine: Sender) {
        *self.engine.lock().unwrap_or_else(PoisonError::into_inner) = Some(engine);
    }

    pub fn can_scratch(&self, deck: DeckId) -> bool {
        !self.no_scratch[deck as usize].load(Relaxed)
    }

    pub fn set_scratch(&self, deck: DeckId, on: bool) {
        self.no_scratch[deck as usize].store(!on, Relaxed);
    }

    /// The deck of each side, for a console that does not know it.
    fn chosen(&self) -> [DeckId; 2] {
        [DeckId::A, DeckId::B].map(|deck| {
            let is_second = self.second[deck.side()].load(Relaxed);
            if is_second { deck.sibling() } else { deck }
        })
    }

    /// Passes a side to a deck.
    pub fn choose(&self, deck: DeckId) {
        let is_second = matches!(deck, DeckId::C | DeckId::D);
        self.second[deck.side()].store(is_second, Relaxed);
    }

    fn send(&self, command: Command) {
        let engine = self.engine.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(engine) = &*engine {
            let mut commands = engine.lock().unwrap_or_else(PoisonError::into_inner);
            // Full means that nobody is listening.
            let _ = commands.push(command);
        }
    }
}

/// Lives on the thread of the console.
pub struct Direct {
    model: Model,
    hands: Arc<Hands>,
    decoder: Decoder,
    wheels: Wheels,
}

impl Direct {
    pub fn new(model: Model, hands: Arc<Hands>) -> Self {
        Self {
            model,
            hands,
            decoder: Decoder::default(),
            wheels: Wheels::default(),
        }
    }

    /// Returns what was touched, for the window.
    pub fn receive(&mut self, message: &[u8]) -> Option<Event> {
        let event = match self.model {
            Model::PlatinumFx => self.decoder.decode(message)?,
            Model::ProFx => {
                let message = pro_fx::translate(message, self.hands.chosen())?;
                self.decoder.decode(&message)?
            }
        };
        if let Event::Choose(deck) = event {
            // At once: the next message is already for this deck.
            self.hands.choose(deck);
        }
        if let Event::Crossfader(position) | Event::Cut(position) = event {
            self.hands.send(Command::SetCrossfader(position));
        }
        match self
            .wheels
            .take(&event, |deck| self.hands.can_scratch(deck))
        {
            Some(Use::Hold(deck, held)) => self.hands.send(Command::Hold(deck, held)),
            // The engine ignores the steps of a wheel that nobody has let go.
            Some(Use::Scratch(deck, steps) | Use::Push(deck, steps)) => {
                let seconds = f64::from(steps) * STEP;
                self.hands.send(Command::Turn(deck, seconds));
            }
            Some(Use::Travel(..)) | None => {}
        }
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeckId::{A, B, C};

    #[test]
    fn the_wheel_has_three_uses() {
        let mut wheels = Wheels::default();
        let mut take = |event| wheels.take(&event, |deck| deck == A);
        assert_eq!(take(Event::Jog(A, 1)), Some(Use::Push(A, 1)));
        assert_eq!(take(Event::Touch(A, true)), Some(Use::Hold(A, true)));
        assert_eq!(take(Event::Touch(A, true)), None);
        assert_eq!(take(Event::Jog(A, 2)), Some(Use::Scratch(A, 2)));
        // Too late to change what the hand is doing.
        assert_eq!(take(Event::Shift(A, true)), None);
        assert_eq!(take(Event::Jog(A, 3)), Some(Use::Scratch(A, 3)));
        assert_eq!(take(Event::Touch(A, false)), Some(Use::Hold(A, false)));
        // Shift counts on both sides, touching or not.
        assert_eq!(take(Event::Touch(A, true)), None);
        assert_eq!(take(Event::Jog(A, 4)), Some(Use::Travel(A, 4)));
        assert_eq!(take(Event::Jog(B, 5)), Some(Use::Travel(B, 5)));
        take(Event::Shift(A, false));
        // Scratching is off on B.
        assert_eq!(take(Event::Touch(B, true)), None);
        assert_eq!(take(Event::Jog(B, 6)), Some(Use::Push(B, 6)));
    }

    #[test]
    fn a_change_of_deck_takes_the_wheel_away() {
        let mut wheels = Wheels::default();
        let mut take = |event| wheels.take(&event, |_| true);
        take(Event::Touch(A, true));
        assert_eq!(take(Event::Choose(C)), Some(Use::Hold(A, false)));
        assert_eq!(take(Event::Jog(A, 1)), Some(Use::Push(A, 1)));
        // Shift is let go on the other deck, which was chosen with it.
        take(Event::Shift(C, true));
        assert_eq!(take(Event::Choose(A)), None);
        take(Event::Shift(A, false));
        assert_eq!(take(Event::Jog(C, 1)), Some(Use::Push(C, 1)));
        // Changed in the window: the hand is on A, and leaves C.
        take(Event::Touch(A, true));
        take(Event::Touch(C, false));
        assert_eq!(take(Event::Jog(A, 1)), Some(Use::Push(A, 1)));
    }
}
