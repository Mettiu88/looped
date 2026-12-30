//! Messages of the Numark Mixtrack Pro FX, as the mapping of Mixxx describes them: none was
//! recorded from a real one. See `docs/technical/mixtrack-pro-fx.md`.
//!
//! It speaks like the Platinum FX but for a few numbers, and only knows decks A and B. Its
//! messages are translated into those of the other one.

use looped_engine::{DECKS, DeckId, Effect};

use super::DeckLights;
use super::platinum_fx::{self, CHOOSE};

pub const PORT_NAME: &str = "mixtrack pro fx";

const LOADS_CHANNEL: u8 = 0x0F;
/// Load of deck A, and then of deck B.
const LOADS: u8 = 0x02;

/// What the Platinum FX would have sent, with `chosen` as the decks of its sides.
pub fn translate(message: &[u8], chosen: [DeckId; 2]) -> Option<[u8; 3]> {
    let &[status, number, value] = message else {
        return None;
    };
    let (kind, channel) = (status & 0xF0, status & 0x0F);
    Some(match (kind, channel) {
        // Shift with Scratch: here the console stays on its deck.
        (0x90, 0 | 1) if number == CHOOSE => {
            let deck = chosen[usize::from(channel)].sibling();
            [kind | deck as u8, number, value]
        }
        // Controls of the decks, then pads and loops.
        (_, 0 | 1 | 4 | 5) => {
            let deck = chosen[usize::from(channel % 4)];
            [kind | (channel - channel % 4) | deck as u8, number, value]
        }
        (0x90, LOADS_CHANNEL) if (LOADS..LOADS + 2).contains(&number) => {
            let deck = chosen[usize::from(number - LOADS)];
            [status, LOADS + deck as u8, value]
        }
        // Cue mix and headphone volume.
        (0xB0, 0x0E) if number == 0x27 => [0xBF, 0x0D, value],
        (0xB0, 0x0E) if number == 0x2F => [0xBF, 0x0C, value],
        (_, 2 | 3 | 6 | 7) => return None,
        _ => [status, number, value],
    })
}

/// Each side shows its chosen deck.
pub fn light_messages(
    decks: [DeckLights; DECKS],
    chosen: [DeckId; 2],
    effects: [bool; Effect::ALL.len()],
) -> Vec<Vec<u8>> {
    let mut messages = platinum_fx::effect_messages(effects);
    let shown = chosen.map(|deck| decks[deck as usize]);
    messages.extend(platinum_fx::light_messages(&shown));
    messages
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeckId::{A, B, C, D};

    #[test]
    fn a_side_speaks_for_its_chosen_deck() {
        for (message, on_a_and_b, on_c_and_d) in [
            ([0x90, 0x00, 0x7F], [0x90, 0x00, 0x7F], [0x92, 0x00, 0x7F]),
            ([0x81, 0x00, 0x00], [0x81, 0x00, 0x00], [0x83, 0x00, 0x00]),
            ([0xB1, 0x1C, 0x40], [0xB1, 0x1C, 0x40], [0xB3, 0x1C, 0x40]),
            ([0x94, 0x14, 0x7F], [0x94, 0x14, 0x7F], [0x96, 0x14, 0x7F]),
            ([0x85, 0x40, 0x00], [0x85, 0x40, 0x00], [0x87, 0x40, 0x00]),
            ([0x9F, 0x03, 0x7F], [0x9F, 0x03, 0x7F], [0x9F, 0x05, 0x7F]),
            // Shift with Scratch asks for the deck that is not there.
            ([0x90, 0x08, 0x7F], [0x92, 0x08, 0x7F], [0x90, 0x08, 0x7F]),
        ] {
            assert_eq!(translate(&message, [A, B]), Some(on_a_and_b));
            assert_eq!(translate(&message, [C, D]), Some(on_c_and_d));
        }
    }

    #[test]
    fn what_belongs_to_no_deck_stays_as_it_is() {
        for message in [
            [0xBF, 0x08, 0x40],
            [0xBE, 0x23, 0x40],
            [0xBF, 0x00, 0x01],
            [0x9F, 0x07, 0x7F],
            [0x98, 0x02, 0x7F],
            [0xB9, 0x03, 0x01],
        ] {
            assert_eq!(translate(&message, [C, D]), Some(message));
        }
        assert_eq!(translate(&[0xBE, 0x27, 5], [A, B]), Some([0xBF, 0x0D, 5]));
        assert_eq!(translate(&[0xBE, 0x2F, 5], [A, B]), Some([0xBF, 0x0C, 5]));
    }

    #[test]
    fn it_has_no_other_decks_and_no_long_messages() {
        for message in [
            &[][..],
            &[0x90, 0x00],
            &[0x92, 0x00, 0x7F],
            &[0x97, 0x14, 0x7F],
            &[0xF0, 0x7E, 0x00, 0x06, 0x02, 0xF7],
        ] {
            assert_eq!(translate(message, [A, B]), None, "{message:?}");
        }
    }
}
