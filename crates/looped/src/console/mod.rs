//! The DJ console: turns its messages into events, and the state of the decks into lights.
//!
//! The MIDI ports sit behind [`Midi`]: [`system`] talks to the real ones, end-to-end tests
//! plug in a console that exists only in memory.

pub mod hands;
mod platinum_fx;
mod screens;
pub mod system;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use anyhow::Result;
use looped_engine::{Band, DECKS, DeckId, Effect};

use crate::pads::Mode;
use crate::points::SLOTS;

use hands::{Direct, Hands};
pub use platinum_fx::PORT_NAME;
use platinum_fx::{
    Decoder, GOODBYE, HELLO, WHERE_ARE_YOU, choice_messages, effect_messages, light_messages,
    mark_messages, number_messages,
};
pub use screens::{Arrow, Screen};

/// The numbers on the screens are updated 30 times per second, in seconds. A little less, because redraws do
/// not come at exact times.
const NUMBERS_EVERY: f64 = 0.032;

/// Called from another thread with every message that arrives.
pub type Receive = Box<dyn FnMut(&[u8]) + Send>;

/// The MIDI ports of the computer.
pub trait Midi {
    /// Opens both directions of the first port whose name contains `name`, if there is one.
    fn connect(&self, name: &str, receive: Receive) -> Result<Option<Box<dyn Port>>>;

    fn is_present(&self, name: &str) -> bool;
}

/// An open port. Dropping it closes it.
pub trait Port {
    fn send(&mut self, message: &[u8]) -> Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knob {
    Gain,
    Equaliser(Band),
    Filter,
}

/// Something was touched on the console.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Pressed.
    Play(DeckId),
    /// Pressed or released.
    Cue(DeckId, bool),
    Shift(DeckId, bool),
    /// Its side of the console passes to this deck.
    Choose(DeckId),
    /// The button that turns scratching on and off, pressed.
    ScratchMode(DeckId),
    /// A hand is on the platter, or not any more.
    Touch(DeckId, bool),
    /// The Cue button of the headphones, pressed.
    HeadphoneCue(DeckId),
    /// Pressed.
    Sync(DeckId),
    /// The same with Shift.
    LeaveSync(DeckId),
    /// The button that keeps the pitch, pressed.
    KeyLock(DeckId),
    /// The button of the loop, pressed.
    Loop(DeckId),
    HalveLoop(DeckId),
    DoubleLoop(DeckId),
    LoopIn(DeckId),
    LoopOut(DeckId),
    /// A pad, from 0: pressed or released, and whether with Shift.
    Pad(DeckId, usize, bool, bool),
    /// A button that chooses what the pads do. None when it is released.
    PadMode(DeckId, Option<Mode>),
    /// 1 to push, -1 to slow down, 0 when released.
    Bend(DeckId, i8),
    /// Steps of the jog wheel, positive clockwise.
    Jog(DeckId, i32),
    /// From -1, the top of the fader, to 1, the bottom.
    Tempo(DeckId, f64),
    /// From -1 to 1.
    Knob(DeckId, Knob, f32),
    /// The button of an effect, pressed.
    Effect(Effect),
    /// The lever of a side, 0 on the left: whether it is away from the centre.
    Lever(usize, bool),
    /// From 0 to 1.
    EffectMix(f32),
    /// Steps of the knob of the beats, positive clockwise.
    EffectBeats(i32),
    /// Steps of the browse knob, positive clockwise.
    Browse(i32),
    /// The browse knob, pressed.
    BrowsePress,
    /// The same with Shift.
    BrowseShiftPress,
    /// Load button, pressed.
    Load(DeckId),
    /// From 0 to 1, like the ones below.
    Volume(DeckId, f32),
    /// From -1 to 1.
    Crossfader(f32),
    /// The same, but moved by the console itself for as long as a pad is held. Then comes the
    /// real position.
    Cut(f32),
    Master(f32),
    CueMix(f32),
    Headphones(f32),
}

/// What the console shows of a deck.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeckLights {
    pub play: bool,
    pub cue: bool,
    pub headphones: bool,
    pub looping: bool,
    pub scratch: bool,
    pub pad_mode: Mode,
    pub pads: [bool; SLOTS],
    /// Of the level meter, from 0 to 1.
    pub level: f32,
}

/// The connected console.
pub struct Console {
    port: Box<dyn Port>,
    messages: Receiver<Vec<u8>>,
    decoder: Decoder,
    /// What the lights and the screens are showing.
    lights: Vec<Vec<u8>>,
    marks: Vec<Vec<u8>>,
    numbers: Vec<Vec<u8>>,
    /// Seconds since the numbers were last updated.
    numbers_age: f64,
}

impl Console {
    /// None if there is no console. It is told which deck each side is for, and asked for the
    /// position of every control: the answer arrives as events. `wake` is called from another thread when there are some.
    pub fn connect(
        midi: &dyn Midi,
        hands: Arc<Hands>,
        chosen: [DeckId; 2],
        wake: impl Fn() + Send + 'static,
    ) -> Result<Option<Self>> {
        let (sender, messages) = channel();
        let mut direct = Direct::new(hands);
        let receive = Box::new(move |message: &[u8]| {
            direct.receive(message);
            // Nobody listens any more if the console is being closed.
            let _ = sender.send(message.to_vec());
            wake();
        });
        let Some(mut port) = midi.connect(PORT_NAME, receive)? else {
            return Ok(None);
        };
        for message in HELLO {
            port.send(message)?;
        }
        for message in choice_messages(chosen) {
            port.send(&message)?;
        }
        port.send(WHERE_ARE_YOU)?;
        Ok(Some(Self {
            port,
            messages,
            decoder: Decoder::default(),
            lights: Vec::new(),
            marks: Vec::new(),
            numbers: Vec::new(),
            numbers_age: NUMBERS_EVERY,
        }))
    }

    /// The next thing that was touched, if any.
    pub fn event(&mut self) -> Option<Event> {
        while let Ok(message) = self.messages.try_recv() {
            if let Some(event) = self.decoder.decode(&message) {
                return Some(event);
            }
        }
        None
    }

    /// Sends only what has changed. An error means that the console is no longer there.
    pub fn show(
        &mut self,
        decks: [DeckLights; DECKS],
        chosen: [DeckId; 2],
        effects: [bool; Effect::ALL.len()],
    ) -> Result<()> {
        let mut messages = choice_messages(chosen);
        messages.extend(effect_messages(effects));
        messages.extend(light_messages(decks));
        send_changes(&mut *self.port, &mut self.lights, messages)
    }

    /// The same for the screens, but the numbers not at every call: their messages are longer. `elapsed` is the time since the
    /// previous one, in seconds.
    pub fn show_screens(
        &mut self,
        decks: [Screen; DECKS],
        remaining: bool,
        elapsed: f64,
    ) -> Result<()> {
        let marks = mark_messages(decks, remaining);
        send_changes(&mut *self.port, &mut self.marks, marks)?;
        self.numbers_age += elapsed;
        if self.numbers_age < NUMBERS_EVERY {
            return Ok(());
        }
        self.numbers_age = 0.0;
        send_changes(&mut *self.port, &mut self.numbers, number_messages(decks))
    }
}

/// Sends the messages that are not the same as those already sent in their place.
fn send_changes(port: &mut dyn Port, sent: &mut Vec<Vec<u8>>, wanted: Vec<Vec<u8>>) -> Result<()> {
    for (index, message) in wanted.iter().enumerate() {
        if sent.get(index) != Some(message) {
            port.send(message)?;
        }
    }
    *sent = wanted;
    Ok(())
}

impl Drop for Console {
    fn drop(&mut self) {
        // If it has been unplugged there is nobody to say goodbye to.
        let _ = self.show(
            Default::default(),
            [DeckId::A, DeckId::B],
            Default::default(),
        );
        let _ = self.show_screens(Default::default(), false, NUMBERS_EVERY);
        let _ = self.port.send(GOODBYE);
    }
}
