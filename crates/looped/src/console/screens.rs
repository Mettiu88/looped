//! What the screens on the decks of the console show.

/// Which way to move the tempo to reach the BPM of the other deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Faster,
    Slower,
}

/// The screen of a deck. Without a track, everything but the key lock is zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Screen {
    /// The one being heard, also if it is a rough one, or 0 if it is not known.
    pub bpm: f64,
    /// Change of the tempo: 0.08 is 8% faster.
    pub tempo: f64,
    /// Whether the pitch stays the same at every tempo.
    pub key_lock: bool,
    /// In seconds, like the duration.
    pub position: f64,
    pub duration: f64,
    pub arrow: Option<Arrow>,
}
