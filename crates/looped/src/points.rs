//! Hot cues and saved loops of a track.

/// How many of each kind a track can have.
pub const SLOTS: usize = 8;

/// What can be chosen, with its name. The first ones are given in order to new points.
pub const COLOURS: [(&str, Colour); 8] = [
    ("Red", [0xCC, 0x00, 0x00]),
    ("Orange", [0xCC, 0x88, 0x00]),
    ("Blue", [0x30, 0x50, 0xE0]),
    ("Yellow", [0xCC, 0xCC, 0x00]),
    ("Green", [0x00, 0xCC, 0x00]),
    ("Pink", [0xCC, 0x00, 0xCC]),
    ("Cyan", [0x00, 0xCC, 0xCC]),
    ("Purple", [0x88, 0x40, 0xCC]),
];

/// Red, green and blue.
pub type Colour = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    HotCue,
    Loop,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::HotCue, Self::Loop];
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// In seconds.
    pub start: f64,
    /// Only for loops, in seconds.
    pub end: Option<f64>,
    pub name: String,
    pub colour: Colour,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Points([[Option<Point>; SLOTS]; 2]);

impl Points {
    pub fn get(&self, kind: Kind, slot: usize) -> Option<&Point> {
        self.0[kind as usize][slot].as_ref()
    }

    /// The place of a point, to fill, change or empty it.
    pub fn slot(&mut self, kind: Kind, slot: usize) -> &mut Option<Point> {
        &mut self.0[kind as usize][slot]
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().flatten().all(Option::is_none)
    }

    /// The points that exist, with their places.
    pub fn all(&self, kind: Kind) -> impl Iterator<Item = (usize, &Point)> {
        let slots = self.0[kind as usize].iter().enumerate();
        slots.filter_map(|(slot, point)| Some((slot, point.as_ref()?)))
    }
}
