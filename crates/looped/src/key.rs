//! The musical key of a track. See `docs/technical/key-and-loudness.md`.

mod detection;
mod view;

pub use detection::find_key;
pub use view::choose;

/// A major or minor key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    /// Semitones above C, from 0 to 11.
    tonic: u8,
    minor: bool,
}

/// From C.
const MAJOR: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
const MINOR: [&str; 12] = [
    "Cm", "Dbm", "Dm", "Ebm", "Em", "Fm", "F#m", "Gm", "Abm", "Am", "Bbm", "Bm",
];

impl Key {
    /// From 1A and 1B to 12A and 12B.
    pub fn all() -> impl Iterator<Item = Self> {
        let keys = [true, false].map(|minor| (0..12).map(move |tonic| Self { tonic, minor }));
        let mut all: Vec<_> = keys.into_iter().flatten().collect();
        all.sort_by_key(Self::order);
        all.into_iter()
    }

    /// The place on the wheel where neighbours are a fifth apart, from 1 to 12. A minor key has
    /// that of the major one with the same notes.
    fn number(self) -> u8 {
        let major = if self.minor {
            self.tonic + 3
        } else {
            self.tonic
        };
        (major * 7 + 7) % 12 + 1
    }

    /// By number, and then A before B.
    pub fn order(&self) -> (u8, bool) {
        (self.number(), !self.minor)
    }

    /// As DJs write it: 8A.
    pub fn code(self) -> String {
        let letter = if self.minor { 'A' } else { 'B' };
        format!("{}{letter}", self.number())
    }

    /// As musicians write it: Am.
    pub fn name(self) -> &'static str {
        let names = if self.minor { MINOR } else { MAJOR };
        names[usize::from(self.tonic)]
    }

    /// Reads a code or a name, as different programs write them.
    pub fn read(text: &str) -> Option<Self> {
        let text: String = text.split_whitespace().collect();
        if let Some(key) = Self::all().find(|key| key.code().eq_ignore_ascii_case(&text)) {
            return Some(key);
        }
        let mut letters = text.chars();
        let natural = match letters.next()?.to_ascii_uppercase() {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return None,
        };
        let rest = letters.as_str();
        let (tonic, rest) = if let Some(rest) = rest.strip_prefix(['#', '♯']) {
            (natural + 1, rest)
        } else if let Some(rest) = rest.strip_prefix(['b', '♭']) {
            (natural + 11, rest)
        } else {
            (natural, rest)
        };
        let minor = match rest {
            "" | "M" => false,
            "m" => true,
            _ => match rest.to_lowercase().as_str() {
                "maj" | "major" => false,
                "min" | "minor" => true,
                _ => return None,
            },
        };
        Some(Self {
            tonic: tonic % 12,
            minor,
        })
    }

    /// Whether two tracks in these keys go well together: the same number, or the same letter
    /// and the number beside it.
    pub fn agrees_with(self, other: Self) -> bool {
        let distance = (12 + self.number() - other.number()) % 12;
        distance == 0 || (self.minor == other.minor && matches!(distance, 1 | 11))
    }

    /// The closest key to what is heard at another speed, without key lock.
    pub fn at_speed(self, speed: f64) -> Self {
        let semitones = (12.0 * speed.log2()).round() as i32;
        let tonic = i32::from(self.tonic) + semitones;
        Self {
            tonic: tonic.rem_euclid(12) as u8,
            ..self
        }
    }
}

/// What is known of the key of a track, once it has been analysed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackKey {
    /// By the computer. None if there is no clear key.
    pub found: Option<Key>,
    /// By the user, if they had to.
    pub corrected: Option<Key>,
}

impl TrackKey {
    pub fn key(&self) -> Option<Key> {
        self.corrected.or(self.found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Key {
        Key::read(text).expect(text)
    }

    #[test]
    fn codes_and_names_go_together() {
        for (code, name) in [
            ("1A", "Abm"),
            ("4A", "Fm"),
            ("8A", "Am"),
            ("11A", "F#m"),
            ("12A", "Dbm"),
            ("1B", "B"),
            ("3B", "Db"),
            ("8B", "C"),
            ("12B", "E"),
        ] {
            assert_eq!(key(code).name(), name);
            assert_eq!(key(name).code(), code);
        }
        let codes: Vec<_> = Key::all().map(Key::code).collect();
        assert_eq!(codes.len(), 24);
        assert_eq!(codes[..3], ["1A", "1B", "2A"]);
        assert_eq!(codes[23], "12B");
    }

    #[test]
    fn keys_are_read_as_others_write_them() {
        for (text, code) in [
            ("Gbm", "11A"),
            ("F#m", "11A"),
            ("G m", "6A"),
            ("a min", "8A"),
            ("Cb", "1B"),
            ("B#", "8B"),
            ("C major", "8B"),
            (" 9a ", "9A"),
            ("D♭", "3B"),
        ] {
            assert_eq!(key(text).code(), code, "{text}");
        }
        for junk in ["", "13A", "0B", "www.example.com", "Dance", "H", "è", "A##"] {
            assert_eq!(Key::read(junk), None, "{junk}");
        }
    }

    #[test]
    fn neighbours_agree() {
        let agree = |code: &str| {
            let all = Key::all().filter(|other| key(code).agrees_with(*other));
            all.map(Key::code).collect::<Vec<_>>()
        };
        assert_eq!(agree("8A"), ["7A", "8A", "8B", "9A"]);
        assert_eq!(agree("1B"), ["1A", "1B", "2B", "12B"]);
        assert_eq!(agree("12A"), ["1A", "11A", "12A", "12B"]);
    }

    #[test]
    fn six_percent_is_a_semitone() {
        let at = |speed| key("Am").at_speed(speed).name();
        assert_eq!(at(1.0), "Am");
        assert_eq!(at(1.02), "Am");
        assert_eq!(at(1.06), "Bbm");
        assert_eq!(at(0.94), "Abm");
        assert_eq!(at(0.5), "Am");
        assert_eq!(key("C").at_speed(0.94).name(), "B");
    }
}
