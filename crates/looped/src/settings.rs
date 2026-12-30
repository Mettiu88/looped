//! What is found again when looped is opened. What could give an unpleasant surprise is not
//! here: see `docs/features/settings.md`.

use anyhow::Result;
use looped_engine::{DECKS, Effect};
use serde::{Deserialize, Serialize};

use crate::audio::Device;
use crate::library::{Column, Columns};
use crate::pads::Mode;
use crate::preferences::Preferences;

/// Kept as text: what an older version did not know has its usual value, and what a newer one
/// has added is ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Chosen by hand. None to use the console when it is there.
    pub card: Option<Card>,
    pub decks: [DeckSettings; DECKS],
    /// The deck chosen on each side: whether it is the second one.
    pub second: [bool; 2],
    pub master: f32,
    pub cue_mix: f32,
    pub headphones: f32,
    pub effects: EffectSettings,
    pub sampler_volume: f32,
    pub shows_sampler: bool,
    /// The slots of the sampler were filled with the sounds of looped, the first time.
    pub has_sounds: bool,
    pub zoom: usize,
    pub quantise: bool,
    /// Tracks are brought to the same loudness.
    pub auto_gain: bool,
    pub shows_remaining: bool,
    /// The key of the source open in the library.
    pub source: String,
    pub order: Option<(Column, bool)>,
    pub columns: Columns,
    /// The panel of the track, beside the library.
    pub shows_panel: bool,
    pub preferences: Preferences,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            card: None,
            decks: Default::default(),
            second: [false; 2],
            // Leaves room before it gets loud.
            master: 0.5,
            cue_mix: 0.0,
            headphones: 0.5,
            effects: EffectSettings::default(),
            sampler_volume: 1.0,
            shows_sampler: false,
            has_sounds: false,
            zoom: 2,
            quantise: true,
            auto_gain: true,
            shows_remaining: false,
            source: String::new(),
            order: None,
            columns: Columns::default(),
            shows_panel: true,
            preferences: Preferences::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckSettings {
    pub track: Option<Place>,
    pub key_lock: bool,
    /// Of the tempo, as an index.
    pub range: usize,
    pub pad_mode: Mode,
}

/// A track and where it was, in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub path: String,
    pub position: f64,
    pub cue_point: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectSettings {
    pub chosen: [bool; Effect::ALL.len()],
    /// From 0, only the deck, to 1, only the effect.
    pub mix: f32,
    /// How long they last, as an index.
    pub beats: usize,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            chosen: Effect::ALL.map(|effect| effect == Effect::Echo),
            mix: 0.5,
            beats: 2,
        }
    }
}

/// A sound card, to find it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub name: String,
}

impl From<&Device> for Card {
    fn from(device: &Device) -> Self {
        Self {
            id: device.id.clone(),
            name: device.name.clone(),
        }
    }
}

impl Card {
    /// Where this card is among those connected. In another USB port the system gives it
    /// another identity, and the console another number in its name.
    pub fn find(&self, devices: &[Device]) -> Option<usize> {
        let place = |is_it: &dyn Fn(&Device) -> bool| devices.iter().position(is_it);
        place(&|device| device.id == self.id)
            .or_else(|| place(&|device| device.name == self.name))
            .or_else(|| {
                let is_console = Device::is_named_like_the_console(&self.name);
                place(&|device| is_console && device.is_console())
            })
    }
}

impl Settings {
    pub fn read(text: &str) -> Result<Self> {
        Ok(ron::from_str::<Self>(text)?.within_limits())
    }

    pub fn write(&self) -> Result<String> {
        Ok(ron::to_string(self)?)
    }

    /// Whatever is written in the file, nothing is louder than it can be.
    fn within_limits(mut self) -> Self {
        for level in [
            &mut self.master,
            &mut self.cue_mix,
            &mut self.headphones,
            &mut self.effects.mix,
            &mut self.sampler_volume,
        ] {
            *level = if level.is_finite() {
                level.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        self.preferences = self.preferences.within_limits();
        self.columns = self.columns.within_limits();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_read_as_they_were_written() {
        let mut settings = Settings {
            card: Some(Card {
                id: "wasapi:{1}".into(),
                name: "Altoparlanti \"2\"".into(),
            }),
            order: Some((Column::Bpm, true)),
            ..Default::default()
        };
        settings.decks[3] = DeckSettings {
            track: Some(Place {
                path: r"D:\music\città.mp3".into(),
                position: 123.456_789_012_3,
                cue_point: 0.1,
            }),
            key_lock: true,
            range: 2,
            pad_mode: Mode::BeatJump,
        };
        let text = settings.write().unwrap();
        assert_eq!(Settings::read(&text).unwrap(), settings);
    }

    #[test]
    fn those_of_other_versions_are_understood() {
        let settings = Settings::read("(quantise: false, invented: Some(3))").unwrap();
        let expected = Settings {
            quantise: false,
            ..Default::default()
        };
        assert_eq!(settings, expected);
        assert!(Settings::read("nonsense").is_err());
    }

    #[test]
    fn nothing_is_louder_than_it_can_be() {
        let settings = Settings::read("(master: 40.0, headphones: NaN, cue_mix: -1.0)").unwrap();
        let levels = (settings.master, settings.headphones, settings.cue_mix);
        assert_eq!(levels, (1.0, 0.0, 0.0));
    }

    #[test]
    fn a_card_is_found_in_another_port_too() {
        let device = |id: &str, name: &str| Device {
            id: id.into(),
            name: name.into(),
            is_default: false,
        };
        let devices = [
            device("1", "Headset"),
            device("2", "Headset"),
            device("3", "Speakers (3- MixTrack Platinum FX)"),
        ];
        let find = |id: &str, name: &str| {
            let (id, name) = (id.into(), name.into());
            Card { id, name }.find(&devices)
        };
        assert_eq!(find("2", "Headset"), Some(1));
        assert_eq!(find("9", "Headset"), Some(0));
        assert_eq!(find("9", "Speakers (2- MixTrack Platinum FX)"), Some(2));
        assert_eq!(find("9", "Monitor"), None);
    }
}
