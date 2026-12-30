//! Messages of the Numark Mixtrack Platinum FX. They were recorded from a real one: see
//! `docs/technical/mixtrack-platinum-fx.md`.

use looped_engine::{Band, DECKS, DeckId, Effect};

use super::{Arrow, DeckLights, Event, Knob, Screen};
use crate::pads::Mode;
use crate::points::SLOTS;

pub const PORT_NAME: &str = "mixtrack platinum fx";

/// Ends the light show of the console, has it make its cuts with all the pads and not only with
/// the first four.
pub const HELLO: [&[u8]; 2] = [
    &[0xF0, 0x7E, 0x00, 0x06, 0x01, 0xF7],
    &[0xF0, 0x00, 0x20, 0x7F, 0x03, 0xF7],
];
/// Asks for the position of every control.
pub const WHERE_ARE_YOU: &[u8] = &[0xF0, 0x00, 0x20, 0x7F, 0x03, 0x01, 0xF7];
/// Leaves the console to itself.
pub const GOODBYE: &[u8] = &[0xF0, 0x00, 0x20, 0x7F, 0x02, 0xF7];

const PLAY: u8 = 0x00;
const CUE: u8 = 0x01;
const SYNC: u8 = 0x02;
const SYNC_WITH_SHIFT: u8 = 0x03;
const TOUCH: u8 = 0x06;
/// Pitch bend + with Shift.
const KEY_LOCK: u8 = 0x2B;
const SCRATCH: u8 = 0x07;
/// Sent by the console when a side passes to another deck, and to the console to do the same.
pub const CHOOSE: u8 = 0x08;
const HEADPHONES: u8 = 0x1B;
const SHIFT: u8 = 0x20;
/// Pads and loops of deck A, and those of the others after them, are on channels of their own.
const PADS_CHANNEL: u8 = 4;
/// The first of the eight pads, and the same with Shift.
const PADS: u8 = 0x14;
const PADS_WITH_SHIFT: u8 = 0x1C;
const LOOP: u8 = 0x40;
const HOT_CUE: u8 = 0x00;
const HOT_CUE_WITH_SHIFT: u8 = 0x02;
const AUTO_LOOP: u8 = 0x0D;
const SAMPLER: u8 = 0x0B;
const FADER_CUTS: u8 = 0x07;
/// The number of the crossfader, also when it is the console that moves it.
const CROSSFADER: u8 = 0x08;
const METER: u8 = 0x1F;
/// Value of a button that is lit or dim.
const LIT: u8 = 0x7F;
const DIM: u8 = 0x01;
/// The button of Fader Cuts wants this one: with the other, lights that should be dim shine.
const FADER_CUTS_LIT: u8 = 0x09;
/// Numbers on the screens.
const SCREEN_BPM: u8 = 0x01;
const SCREEN_TEMPO: u8 = 0x02;
const SCREEN_DURATION: u8 = 0x03;
const SCREEN_TIME: u8 = 0x04;
/// The rest of the screens.
const REMAINING: u8 = 0x46;
const POSITION: u8 = 0x3F;
const PLATTER: u8 = 0x06;
const ARROW_UP: u8 = 0x09;
const ARROW_DOWN: u8 = 0x0A;
const KEY_LOCKED: u8 = 0x0D;
/// The effects are on two channels, one for each side: the buttons are three and three, and the
/// knobs speak on both.
const EFFECTS_CHANNEL: u8 = 8;
const LEVER: u8 = 0x03;
const EFFECT_MIX: u8 = 0x04;
const EFFECT_BEATS: u8 = 0x05;
/// Marks on the ring of the position and on that of the platter, whose first one has a number.
const MARKS: f64 = 52.0;
const PLATTER_START: u8 = 0x40;
/// A turn of a record at 33 1/3, in seconds.
const TURN: f64 = 1.8;
/// The meters are full at this value.
const METER_FULL: f32 = 90.0;

#[derive(Default)]
pub struct Decoder {
    /// The tempo comes in two messages, the coarse part first.
    tempo_coarse: [Option<u8>; DECKS],
}

impl Decoder {
    /// None for messages that do not matter here, or not yet.
    pub fn decode(&mut self, message: &[u8]) -> Option<Event> {
        let &[status, number, value] = message else {
            return None;
        };
        if number > 0x7F || value > 0x7F {
            return None;
        }
        let deck = DeckId::ALL.get(usize::from(status & 0x0F)).copied();
        if status == 0x9F && value > 0 {
            return match number {
                0x06 => Some(Event::BrowseShiftPress),
                0x07 => Some(Event::BrowsePress),
                _ => {
                    let deck = usize::from(number).checked_sub(2)?;
                    DeckId::ALL.get(deck).copied().map(Event::Load)
                }
            };
        }
        let pads_deck = (status & 0x0F).checked_sub(PADS_CHANNEL);
        if let Some(deck) = pads_deck.and_then(|deck| DeckId::ALL.get(usize::from(deck))) {
            return match status & 0xF0 {
                0x90 => pads(*deck, number, value > 0),
                0x80 => pads(*deck, number, false),
                _ => None,
            };
        }
        match (status, number) {
            (0x98, 0..=2) | (0x99, 3..=5) => {
                return (value > 0).then(|| Event::Effect(Effect::ALL[usize::from(number)]));
            }
            (0xB8 | 0xB9, LEVER) => {
                return Some(Event::Lever(usize::from(status - 0xB8), value > 0));
            }
            (0xB8, EFFECT_MIX) => return Some(Event::EffectMix(along(value))),
            (0xB8, EFFECT_BEATS) => return steps(value).map(Event::EffectBeats),
            _ => {}
        }
        match status & 0xF0 {
            // Some buttons say they are released with a value of 0, others with 8n.
            0x90 => button(deck?, number, value > 0),
            0x80 => button(deck?, number, false),
            0xB0 => match (status, deck) {
                (0xBF, _) => match number {
                    0x00 => steps(value).map(Event::Browse),
                    CROSSFADER => Some(Event::Crossfader(centred(value))),
                    0x0C => Some(Event::Headphones(along(value))),
                    0x0D => Some(Event::CueMix(along(value))),
                    _ => None,
                },
                (0xBE, _) if number == 0x23 => Some(Event::Master(along(value))),
                (_, Some(deck)) => self.deck_control(deck, number, value),
                _ => None,
            },
            _ => None,
        }
    }

    fn deck_control(&mut self, deck: DeckId, number: u8, value: u8) -> Option<Event> {
        let knob = |knob| Some(Event::Knob(deck, knob, centred(value)));
        match number {
            0x06 => steps(value).map(|steps| Event::Jog(deck, steps)),
            0x09 => {
                self.tempo_coarse[deck as usize] = Some(value);
                None
            }
            0x29 => {
                let coarse = self.tempo_coarse[deck as usize]?;
                let position = i32::from(coarse) * 128 + i32::from(value) - 8_192;
                // There is one step less below the centre than above.
                let end = if position < 0 { 8_192.0 } else { 8_191.0 };
                Some(Event::Tempo(deck, f64::from(position) / end))
            }
            0x16 => knob(Knob::Gain),
            0x17 => knob(Knob::Equaliser(Band::High)),
            0x18 => knob(Knob::Equaliser(Band::Mid)),
            0x19 => knob(Knob::Equaliser(Band::Low)),
            0x1A => knob(Knob::Filter),
            0x1C => Some(Event::Volume(deck, along(value))),
            CROSSFADER => Some(Event::Cut(centred(value))),
            _ => None,
        }
    }
}

fn button(deck: DeckId, number: u8, pressed: bool) -> Option<Event> {
    match number {
        PLAY if pressed => Some(Event::Play(deck)),
        CUE => Some(Event::Cue(deck, pressed)),
        SYNC if pressed => Some(Event::Sync(deck)),
        SYNC_WITH_SHIFT if pressed => Some(Event::LeaveSync(deck)),
        KEY_LOCK if pressed => Some(Event::KeyLock(deck)),
        TOUCH => Some(Event::Touch(deck, pressed)),
        SCRATCH if pressed => Some(Event::ScratchMode(deck)),
        CHOOSE if pressed => Some(Event::Choose(deck)),
        SHIFT => Some(Event::Shift(deck, pressed)),
        HEADPHONES if pressed => Some(Event::HeadphoneCue(deck)),
        0x0B => Some(Event::Bend(deck, i8::from(pressed))),
        0x0C => Some(Event::Bend(deck, -i8::from(pressed))),
        _ => None,
    }
}

fn pads(deck: DeckId, number: u8, pressed: bool) -> Option<Event> {
    let mode = |mode| Some(Event::PadMode(deck, pressed.then_some(mode)));
    let pad = |first: u8, shift| {
        let slot = usize::from(number - first);
        Some(Event::Pad(deck, slot, pressed, shift))
    };
    match number {
        HOT_CUE => mode(Mode::HotCue),
        HOT_CUE_WITH_SHIFT => mode(Mode::BeatJump),
        AUTO_LOOP => mode(Mode::AutoLoop),
        SAMPLER => mode(Mode::Sampler),
        FADER_CUTS => mode(Mode::FaderCuts),
        PADS..PADS_WITH_SHIFT => pad(PADS, false),
        PADS_WITH_SHIFT..=0x23 => pad(PADS_WITH_SHIFT, true),
        LOOP if pressed => Some(Event::Loop(deck)),
        0x34 if pressed => Some(Event::HalveLoop(deck)),
        0x35 if pressed => Some(Event::DoubleLoop(deck)),
        0x36 if pressed => Some(Event::LoopIn(deck)),
        0x37 if pressed => Some(Event::LoopOut(deck)),
        _ => None,
    }
}

/// Steps of something that turns without an end.
fn steps(value: u8) -> Option<i32> {
    // Backwards it counts down from 128.
    let steps = i32::from(value);
    let steps = if steps < 64 { steps } else { steps - 128 };
    (steps != 0).then_some(steps)
}

/// From 0 to 1.
fn along(value: u8) -> f32 {
    f32::from(value) / 127.0
}

/// From -1 to 1, and 0 at the value of the centre.
fn centred(value: u8) -> f32 {
    let position = f32::from(value) - 64.0;
    position / if position < 0.0 { 64.0 } else { 63.0 }
}

/// Which deck each side is for.
pub fn choice_messages(chosen: [DeckId; 2]) -> Vec<Vec<u8>> {
    let message = |deck: DeckId| vec![0x90 | deck as u8, CHOOSE, LIT];
    chosen.map(message).into()
}

/// The buttons of the effects.
pub fn effect_messages(lit: [bool; Effect::ALL.len()]) -> Vec<Vec<u8>> {
    let message = |(number, lit): (u8, bool)| {
        let channel = EFFECTS_CHANNEL + number / 3;
        vec![0x90 | channel, number, if lit { LIT } else { DIM }]
    };
    (0..).zip(lit).map(message).collect()
}

/// Of the first decks, as many as there are.
pub fn light_messages(decks: &[DeckLights]) -> Vec<Vec<u8>> {
    let messages = |(channel, deck): (u8, &DeckLights)| {
        let light = |channel, number, on| [0x90 | channel, number, if on { LIT } else { DIM }];
        let button = |number, on| light(channel, number, on);
        let pads = |number, on| light(channel + PADS_CHANNEL, number, on);
        let level = (deck.level.clamp(0.0, 1.0) * METER_FULL).round() as u8;
        let is_hot_cue = matches!(deck.pad_mode, Mode::HotCue | Mode::BeatJump);
        let is_loop = matches!(
            deck.pad_mode,
            Mode::AutoLoop | Mode::Roll | Mode::SavedLoops
        );
        let cuts = match deck.pad_mode {
            Mode::FaderCuts => FADER_CUTS_LIT,
            _ => DIM,
        };
        let mut messages = vec![
            button(PLAY, deck.play),
            button(CUE, deck.cue),
            button(HEADPHONES, deck.headphones),
            button(SCRATCH, deck.scratch),
            [0xB0 | channel, METER, level],
            pads(HOT_CUE, is_hot_cue),
            pads(AUTO_LOOP, is_loop),
            [0x90 | (channel + PADS_CHANNEL), FADER_CUTS, cuts],
            pads(SAMPLER, deck.pad_mode == Mode::Sampler),
            pads(LOOP, deck.looping),
        ];
        for (slot, on) in (0..SLOTS as u8).zip(deck.pads) {
            // While Shift is held the console shows the second ones.
            messages.push(pads(PADS + slot, on));
            messages.push(pads(PADS_WITH_SHIFT + slot, on));
        }
        messages
    };
    let messages = (0..).zip(decks).flat_map(messages);
    messages.map(Into::into).collect()
}

/// The numbers on the screens.
pub fn number_messages(decks: [Screen; DECKS]) -> Vec<Vec<u8>> {
    let messages = |(screen, deck): (u8, Screen)| {
        let number = |what, digits: &[u8]| {
            let start = [0xF0, 0x00, 0x20, 0x7F, screen, what];
            [&start, digits, &[0xF7]].concat()
        };
        let milliseconds = |seconds: f64| signed(digits((seconds * 1_000.0).round() as i32));
        let bpm: [u8; 6] = digits((deck.bpm * 100.0).round() as i32);
        let tempo: [u8; 6] = signed(digits((deck.tempo * 10_000.0).round() as i32));
        let duration: [u8; 8] = milliseconds(deck.duration);
        let time: [u8; 8] = milliseconds(deck.position);
        [
            number(SCREEN_BPM, &bpm),
            number(SCREEN_TEMPO, &tempo),
            number(SCREEN_DURATION, &duration),
            number(SCREEN_TIME, &time),
        ]
    };
    (1..).zip(decks).flat_map(messages).collect()
}

/// The rest of the screens. `remaining` chooses what the console makes of position and duration.
pub fn mark_messages(decks: [Screen; DECKS], remaining: bool) -> Vec<Vec<u8>> {
    let messages = |(channel, deck): (u8, Screen)| {
        let along = if deck.duration > 0.0 {
            deck.position / deck.duration
        } else {
            0.0
        };
        let turned = (deck.position / TURN).rem_euclid(1.0);
        let platter = PLATTER_START + (turned * MARKS) as u8;
        let arrow = |arrow| u8::from(deck.arrow == Some(arrow));
        [
            [0x90 | channel, REMAINING, if remaining { LIT } else { 0 }],
            [0xB0 | channel, POSITION, (along * MARKS).round() as u8],
            [0xB0 | channel, PLATTER, platter],
            // Down is faster, like the fader.
            [0x80 | channel, ARROW_UP, arrow(Arrow::Slower)],
            [0x80 | channel, ARROW_DOWN, arrow(Arrow::Faster)],
            [
                0x80 | channel,
                KEY_LOCKED,
                if deck.key_lock { LIT } else { 0 },
            ],
        ]
    };
    let messages = (0..).zip(decks).flat_map(messages);
    messages.map(Into::into).collect()
}

/// The last hexadecimal digits of a number, one for each byte.
fn digits<const N: usize>(number: i32) -> [u8; N] {
    std::array::from_fn(|index| (number >> (4 * (N - 1 - index))) as u8 & 0x0F)
}

/// The first digit becomes the sign.
fn signed<const N: usize>(mut digits: [u8; N]) -> [u8; N] {
    digits[0] = if digits[0] == 0x0F { 7 } else { 8 };
    digits
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeckId::{A, B, C, D};

    fn decode(messages: &[[u8; 3]]) -> Vec<Event> {
        let mut decoder = Decoder::default();
        messages
            .iter()
            .filter_map(|message| decoder.decode(message))
            .collect()
    }

    #[test]
    fn controls_reach_both_ends_and_the_centre() {
        let gain = |value| decode(&[[0xB0, 0x16, value]]);
        assert_eq!(gain(0), [Event::Knob(A, Knob::Gain, -1.0)]);
        assert_eq!(gain(64), [Event::Knob(A, Knob::Gain, 0.0)]);
        assert_eq!(gain(127), [Event::Knob(A, Knob::Gain, 1.0)]);
        assert_eq!(decode(&[[0xB1, 0x1C, 127]]), [Event::Volume(B, 1.0)]);
        assert_eq!(decode(&[[0xBF, 0x08, 0]]), [Event::Crossfader(-1.0)]);
    }

    #[test]
    fn the_tempo_needs_both_of_its_messages() {
        let tempo = |coarse, fine| decode(&[[0xB1, 0x09, coarse], [0xB1, 0x29, fine]]);
        assert_eq!(tempo(0, 0), [Event::Tempo(B, -1.0)]);
        assert_eq!(tempo(64, 0), [Event::Tempo(B, 0.0)]);
        assert_eq!(tempo(127, 127), [Event::Tempo(B, 1.0)]);
        // The fine part alone, or that of the other deck.
        assert_eq!(decode(&[[0xB1, 0x29, 5]]), []);
        assert_eq!(decode(&[[0xB0, 0x09, 5], [0xB1, 0x29, 5]]), []);
    }

    #[test]
    fn the_jog_wheel_turns_both_ways() {
        let turns = decode(&[[0xB0, 6, 3], [0xB0, 6, 125], [0xB0, 6, 0]]);
        assert_eq!(turns, [Event::Jog(A, 3), Event::Jog(A, -3)]);
    }

    #[test]
    fn buttons_are_pressed_and_released() {
        let events = decode(&[
            [0x91, 0x00, 0x7F],
            [0x81, 0x00, 0x00],
            [0x91, 0x02, 0x7F],
            [0x81, 0x02, 0x00],
            [0x90, 0x03, 0x7F],
            [0x80, 0x03, 0x00],
            [0x90, 0x01, 0x7F],
            [0x90, 0x01, 0x00],
            [0x90, 0x0C, 0x7F],
            [0x80, 0x0C, 0x00],
            [0x91, 0x2B, 0x7F],
            [0x81, 0x2B, 0x00],
        ]);
        let expected = [
            Event::Play(B),
            Event::Sync(B),
            Event::LeaveSync(A),
            Event::Cue(A, true),
            Event::Cue(A, false),
            Event::Bend(A, -1),
            Event::Bend(A, 0),
            Event::KeyLock(B),
        ];
        assert_eq!(events, expected);
    }

    #[test]
    fn the_library_is_browsed() {
        let events = decode(&[
            [0xBF, 0x00, 2],
            [0xBF, 0x00, 127],
            [0x9F, 0x07, 0x7F],
            [0x8F, 0x07, 0x00],
            [0x9F, 0x06, 0x7F],
            [0x8F, 0x06, 0x00],
            [0x9F, 0x03, 0x7F],
            [0x9F, 0x03, 0x00],
        ]);
        let expected = [
            Event::Browse(2),
            Event::Browse(-1),
            Event::BrowsePress,
            Event::BrowseShiftPress,
            Event::Load(B),
        ];
        assert_eq!(events, expected);
    }

    #[test]
    fn pads_and_loops_have_their_own_channels() {
        let events = decode(&[
            [0x94, 0x14, 0x7F],
            [0x84, 0x14, 0x00],
            [0x95, 0x23, 0x7F],
            [0x95, 0x23, 0x00],
            [0x95, 0x0D, 0x7F],
            [0x95, 0x0D, 0x00],
            [0x94, 0x02, 0x7F],
            [0x94, 0x0B, 0x7F],
            [0x95, 0x07, 0x7F],
            [0x94, 0x40, 0x7F],
            [0x84, 0x40, 0x00],
            [0x95, 0x34, 0x7F],
            [0x95, 0x35, 0x7F],
            [0x95, 0x36, 0x7F],
            [0x95, 0x37, 0x7F],
        ]);
        let expected = [
            Event::Pad(A, 0, true, false),
            Event::Pad(A, 0, false, false),
            Event::Pad(B, 7, true, true),
            Event::Pad(B, 7, false, true),
            Event::PadMode(B, Some(Mode::AutoLoop)),
            Event::PadMode(B, None),
            Event::PadMode(A, Some(Mode::BeatJump)),
            Event::PadMode(A, Some(Mode::Sampler)),
            Event::PadMode(B, Some(Mode::FaderCuts)),
            Event::Loop(A),
            Event::HalveLoop(B),
            Event::DoubleLoop(B),
            Event::LoopIn(B),
            Event::LoopOut(B),
        ];
        assert_eq!(events, expected);
    }

    #[test]
    fn cuts_are_not_the_crossfader() {
        let events = decode(&[[0xB1, 0x08, 0x7F], [0xBF, 0x08, 0x40]]);
        assert_eq!(events, [Event::Cut(1.0), Event::Crossfader(0.0)]);
    }

    #[test]
    fn effects_have_two_channels() {
        let events = decode(&[
            [0x98, 0x02, 0x7F],
            [0x88, 0x02, 0x00],
            [0x99, 0x03, 0x7F],
            [0xB8, 0x03, 2],
            [0xB9, 0x03, 1],
            [0xB9, 0x03, 0],
            // The knobs speak on both, and count once.
            [0xB8, 0x04, 127],
            [0xB9, 0x04, 127],
            [0xB8, 0x05, 0x7F],
            [0xB9, 0x05, 0x7F],
            // The Tap button.
            [0x98, 0x09, 0x7F],
        ]);
        let expected = [
            Event::Effect(Effect::Flanger),
            Event::Effect(Effect::Echo),
            Event::Lever(0, true),
            Event::Lever(1, true),
            Event::Lever(1, false),
            Event::EffectMix(1.0),
            Event::EffectBeats(-1),
        ];
        assert_eq!(events, expected);
        let lights = effect_messages([true, false, false, false, false, true]);
        assert_eq!(lights[0], [0x98, 0, 0x7F]);
        assert_eq!(lights[4..], [[0x99, 4, 0x01], [0x99, 5, 0x7F]]);
    }

    #[test]
    fn a_side_can_pass_to_another_deck() {
        let messages = [
            [0x92, 0x08, 0x7F],
            [0x92, 0x00, 0x7F],
            [0x97, 0x15, 0x7F],
            [0x9F, 0x05, 0x7F],
        ];
        let expected = [
            Event::Choose(C),
            Event::Play(C),
            Event::Pad(D, 1, true, false),
            Event::Load(D),
        ];
        assert_eq!(decode(&messages), expected);
        assert_eq!(choice_messages([C, B]), [[0x92, 8, 0x7F], [0x91, 8, 0x7F]]);
    }

    #[test]
    fn numbers_are_written_for_the_screens() {
        let screen = Screen {
            bpm: 123.45,
            tempo: -0.08,
            key_lock: true,
            position: 61.5,
            duration: 300.0,
            arrow: Some(Arrow::Faster),
        };
        let numbers = number_messages([
            Screen::default(),
            screen,
            Screen::default(),
            Screen::default(),
        ]);
        let expected: [&[u8]; 4] = [
            // 12345, -800, 300000 and 61500 in hexadecimal.
            &[0xF0, 0, 0x20, 0x7F, 2, 1, 0, 0, 3, 0, 3, 9, 0xF7],
            &[0xF0, 0, 0x20, 0x7F, 2, 2, 7, 15, 15, 12, 14, 0, 0xF7],
            &[0xF0, 0, 0x20, 0x7F, 2, 3, 8, 0, 0, 4, 9, 3, 14, 0, 0xF7],
            &[0xF0, 0, 0x20, 0x7F, 2, 4, 8, 0, 0, 0, 15, 0, 3, 12, 0xF7],
        ];
        assert_eq!(numbers.len(), 16);
        assert_eq!(numbers[4..8], expected);
        let marks = mark_messages(
            [
                Screen::default(),
                screen,
                Screen::default(),
                Screen::default(),
            ],
            true,
        );
        let expected = [
            [0x91, 0x46, 0x7F],
            [0xB1, 0x3F, 11],
            // 34 turns and a sixth.
            [0xB1, 0x06, 0x40 + 8],
            [0x81, 0x09, 0],
            [0x81, 0x0A, 1],
            [0x81, 0x0D, 0x7F],
        ];
        assert_eq!(marks[6..12], expected);
    }

    #[test]
    fn other_messages_are_ignored() {
        let mut decoder = Decoder::default();
        for message in [
            &[][..],
            &[0x90],
            &[0x90, 0x00],
            &[0x9A, 0x00, 0x7F],
            &[0x82, 0x08, 0x00],
            &[0x9F, 0x08, 0x7F],
            &[0x90, 0x55, 0x7F],
            &[0xB0, 0x16, 0xFF],
            &[0xF0, 0x7E, 0x00, 0x06, 0x02, 0xF7],
            &[0x94, 0x24, 0x7F],
            &[0x9B, 0x14, 0x7F],
        ] {
            assert_eq!(decoder.decode(message), None, "{message:?}");
        }
    }
}
