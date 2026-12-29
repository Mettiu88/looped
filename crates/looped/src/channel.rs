//! The knobs of a deck in the mixer, and the button of its headphones.

use eframe::egui;
use looped_engine::{Band, Command, DeckId, filter_cutoff};

use crate::console;
use crate::icons::Icon;
use crate::knob::Knob;
use crate::pickup::{self, Pickup};
use crate::style::Button;

const GAIN_DB: f32 = 12.0;
const EQUALISER_DB: f32 = 6.0;

/// Every knob goes from -1 to 1, and is neutral in the centre.
#[derive(Default)]
pub struct Channel {
    gain: f32,
    /// Of the loudness of the track, in decibels. The knob adds to it.
    correction: f32,
    /// In the order of `Band::ALL`.
    equaliser: [f32; 3],
    filter: f32,
    cue: bool,
    /// The knobs of the console: gain, equaliser and filter.
    pickups: [Pickup; 5],
}

/// The place of a knob among the `pickups`.
fn index(knob: console::Knob) -> usize {
    match knob {
        console::Knob::Gain => 0,
        console::Knob::Equaliser(band) => 1 + band as usize,
        console::Knob::Filter => 4,
    }
}

impl Channel {
    /// Shows the knobs, small or not, and gives the commands for what was changed.
    pub fn show_knobs(&mut self, ui: &mut egui::Ui, deck: DeckId, small: bool) -> Vec<Command> {
        let mut commands = Vec::new();
        let pickups = std::mem::take(&mut self.pickups);
        let pickup = |knob| &pickups[index(knob)];
        let knob = |label| Knob {
            name: format!("{label} {deck:?}"),
            label,
            range: -1.0..=1.0,
            place: 0.0,
        };
        let turned = pickup(console::Knob::Gain).show(ui, |ui| {
            knob("Gain").show_sized(ui, &mut self.gain, |gain| decibels(gain * GAIN_DB), small)
        });
        if turned {
            commands.push(self.gain_command(deck));
        }
        for (band, label) in [(Band::High, "High"), (Band::Mid, "Mid"), (Band::Low, "Low")] {
            let value = &mut self.equaliser[band as usize];
            let pickup = pickup(console::Knob::Equaliser(band));
            if pickup.show(ui, |ui| {
                knob(label).show_sized(ui, value, equaliser_text, small)
            }) {
                commands.push(self.equaliser_command(deck, band));
            }
        }
        let turned = pickup(console::Knob::Filter).show(ui, |ui| {
            knob("Filter").show_sized(ui, &mut self.filter, filter_text, small)
        });
        self.pickups = pickups;
        if turned {
            commands.push(Command::SetFilter(deck, self.filter));
        }
        commands
    }

    /// Whether the deck is heard in the headphones.
    pub fn show_cue(
        &mut self,
        ui: &mut egui::Ui,
        deck: DeckId,
        has_headphones: bool,
        size: egui::Vec2,
    ) -> Option<Command> {
        let button = Button {
            name: format!("Cue {deck:?}"),
            hint: "to hear the deck in the headphones",
            icon: Some(Icon::Headphones),
            text: &format!("{deck:?}"),
            selected: self.cue,
            enabled: has_headphones,
            size,
            ..Default::default()
        };
        button.show(ui).clicked().then(|| self.toggle_cue(deck))
    }

    pub fn is_cued(&self) -> bool {
        self.cue
    }

    pub fn toggle_cue(&mut self, deck: DeckId) -> Command {
        self.cue = !self.cue;
        Command::SetCue(deck, self.cue)
    }

    fn value(&mut self, knob: console::Knob) -> &mut f32 {
        match knob {
            console::Knob::Gain => &mut self.gain,
            console::Knob::Equaliser(band) => &mut self.equaliser[band as usize],
            console::Knob::Filter => &mut self.filter,
        }
    }

    /// A knob of the console was turned to a position.
    pub fn turn(&mut self, deck: DeckId, knob: console::Knob, position: f32) -> Option<Command> {
        let value = f64::from(*self.value(knob));
        if !self.pickups[index(knob)].moved(position.into(), value, pickup::CLOSE) {
            return None;
        }
        *self.value(knob) = position;
        Some(match knob {
            console::Knob::Gain => self.gain_command(deck),
            console::Knob::Equaliser(band) => self.equaliser_command(deck, band),
            console::Knob::Filter => Command::SetFilter(deck, position),
        })
    }

    /// The knobs of the console pass here from another deck.
    pub fn take_knobs(&mut self, previous: &mut Self) {
        let bands = Band::ALL.map(console::Knob::Equaliser);
        for knob in bands
            .into_iter()
            .chain([console::Knob::Gain, console::Knob::Filter])
        {
            let value = f64::from(*self.value(knob));
            let previous = &mut previous.pickups[index(knob)];
            self.pickups[index(knob)].take_from(previous, value, pickup::CLOSE);
        }
    }

    /// The console is gone.
    pub fn forget_knobs(&mut self) {
        self.pickups.iter_mut().for_each(Pickup::forget);
    }

    /// Commands that bring a new engine to this state.
    pub fn commands(&self, deck: DeckId) -> Vec<Command> {
        let mut commands = vec![
            self.gain_command(deck),
            Command::SetFilter(deck, self.filter),
            Command::SetCue(deck, self.cue),
        ];
        commands.extend(Band::ALL.map(|band| self.equaliser_command(deck, band)));
        commands
    }

    /// Brings the track of the deck to the loudness of the others, or not with 0.
    pub fn correct(&mut self, deck: DeckId, correction: f32) -> Command {
        self.correction = correction;
        self.gain_command(deck)
    }

    fn gain_command(&self, deck: DeckId) -> Command {
        Command::SetGain(deck, from_decibels(self.gain * GAIN_DB + self.correction))
    }

    fn equaliser_command(&self, deck: DeckId, band: Band) -> Command {
        let gain = equaliser_gain(self.equaliser[band as usize]);
        Command::SetEqualiser(deck, band, gain)
    }
}

/// To the left down to nothing, to the right up by a few decibels.
fn equaliser_gain(position: f32) -> f32 {
    if position < 0.0 {
        1.0 + position
    } else {
        from_decibels(position * EQUALISER_DB)
    }
}

fn from_decibels(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn decibels(db: f32) -> String {
    // Without "-0.0".
    if db.abs() < 0.05 {
        "0.0 dB".into()
    } else {
        format!("{db:+.1} dB")
    }
}

fn equaliser_text(position: f32) -> String {
    let gain = equaliser_gain(position);
    if gain == 0.0 {
        "off".into()
    } else {
        decibels(20.0 * gain.log10())
    }
}

/// What can still be heard.
fn filter_text(position: f32) -> String {
    let Some(hz) = filter_cutoff(position) else {
        return "off".into();
    };
    let side = if position < 0.0 { '<' } else { '>' };
    if hz < 1_000.0 {
        format!("{side} {hz:.0} Hz")
    } else {
        format!("{side} {:.1} kHz", hz / 1_000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_written_as_they_are_heard() {
        assert_eq!(decibels(0.0), "0.0 dB");
        assert_eq!(decibels(-0.01), "0.0 dB");
        assert_eq!(decibels(12.0), "+12.0 dB");
        assert_eq!(equaliser_text(-1.0), "off");
        assert_eq!(equaliser_text(-0.5), "-6.0 dB");
        assert_eq!(equaliser_text(1.0), "+6.0 dB");
        assert_eq!(filter_text(0.0), "off");
        assert_eq!(filter_text(-1.0), "< 60 Hz");
        assert_eq!(filter_text(1.0), "> 10.0 kHz");
    }

    #[test]
    fn the_equaliser_has_no_step_in_the_centre() {
        assert_eq!(equaliser_gain(0.0), 1.0);
        assert!((equaliser_gain(-0.001) - equaliser_gain(0.001)).abs() < 0.002);
    }
}
