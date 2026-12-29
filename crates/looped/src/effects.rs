//! The effects section: which effects are chosen, how much of them is heard, and how many beats
//! they last. It is the same for every deck.

use eframe::egui;
use looped_engine::{Command, DeckId, Effect};

use crate::icons::Icon;
use crate::knob::Knob;
use crate::settings::EffectSettings;
use crate::style::{self, Button};

/// How long the effects can last, in beats, and how it is written.
const BEATS: [(f32, &str); 6] = [
    (0.25, "1/4 beat"),
    (0.5, "1/2 beat"),
    (1.0, "1 beat"),
    (2.0, "2 beats"),
    (4.0, "4 beats"),
    (8.0, "8 beats"),
];
/// Of the whole section.
pub const WIDTH: f32 = 252.0;
const SPACING: f32 = 5.0;
const BUTTON_HEIGHT: f32 = 30.0;
const LOW_BUTTON_HEIGHT: f32 = 28.0;
/// While a deck is in the effects, their lights change this often, in seconds.
const BLINK: f64 = 0.25;

#[derive(Default)]
pub struct Effects(EffectSettings);

/// What was touched in the window.
#[derive(Default)]
pub struct Touched {
    pub commands: Vec<Command>,
    /// The deck to send into the effects, or to take out of them.
    pub deck: Option<DeckId>,
}

pub fn name(effect: Effect) -> &'static str {
    match effect {
        Effect::HighPass => "High Pass",
        Effect::LowPass => "Low Pass",
        Effect::Flanger => "Flanger",
        Effect::Echo => "Echo",
        Effect::Reverb => "Reverb",
        Effect::Phaser => "Phaser",
    }
}

impl Effects {
    pub fn new(mut settings: EffectSettings) -> Self {
        settings.beats = settings.beats.min(BEATS.len() - 1);
        Self(settings)
    }

    pub fn settings(&self) -> &EffectSettings {
        &self.0
    }

    /// Chooses an effect and leaves the others or, with Shift, adds it or takes it away.
    pub fn choose(&mut self, effect: Effect, shift: bool) -> Vec<Command> {
        if shift {
            self.0.chosen[effect as usize] ^= true;
        } else {
            self.0.chosen = Effect::ALL.map(|other| other == effect);
        }
        self.commands()
    }

    pub fn set_mix(&mut self, mix: f32) -> Command {
        self.0.mix = mix;
        Command::SetEffectMix(mix)
    }

    /// Goes to longer effects, or to shorter ones if negative.
    pub fn change_beats(&mut self, steps: i32) -> Command {
        let last = BEATS.len() as i32 - 1;
        self.0.beats = (self.0.beats as i32 + steps).clamp(0, last) as usize;
        Command::SetEffectBeats(BEATS[self.0.beats].0)
    }

    /// Everything a new engine has to know.
    pub fn commands(&self) -> Vec<Command> {
        let chosen = Effect::ALL.into_iter().zip(self.0.chosen);
        let mut commands: Vec<_> = chosen
            .map(|(effect, on)| Command::SetEffect(effect, on))
            .collect();
        commands.push(Command::SetEffectMix(self.0.mix));
        commands.push(Command::SetEffectBeats(BEATS[self.0.beats].0));
        commands
    }

    /// The lights of the buttons. They blink if a deck is in the effects.
    pub fn lights(&self, in_use: bool, time: f64) -> [bool; Effect::ALL.len()] {
        let is_dark = in_use && (time / BLINK) as i64 % 2 == 1;
        self.0.chosen.map(|chosen| chosen && !is_dark)
    }

    /// `decks` are the chosen ones, with whether they are in the effects.
    /// In a low window it has no captions.
    pub fn show(&mut self, ui: &mut egui::Ui, decks: [(DeckId, bool); 2], is_low: bool) -> Touched {
        let mut touched = Touched::default();
        ui.spacing_mut().item_spacing = egui::vec2(SPACING, SPACING);
        let height = if is_low {
            LOW_BUTTON_HEIGHT
        } else {
            BUTTON_HEIGHT
        };
        let size = |count: f32| egui::vec2((WIDTH - SPACING * (count - 1.0)) / count, height);
        if !is_low {
            style::caption(ui, WIDTH, "Effects");
        }
        // In the same places as on the console.
        for effects in Effect::ALL.chunks(3) {
            ui.horizontal(|ui| {
                for effect in effects.iter().copied() {
                    let button = Button {
                        name: name(effect).into(),
                        hint: "with Shift, together with the others",
                        text: name(effect),
                        selected: self.0.chosen[effect as usize],
                        size: size(3.0),
                        ..Default::default()
                    };
                    if button.show(ui).clicked() {
                        let shift = ui.input(|input| input.modifiers.shift);
                        touched.commands.extend(self.choose(effect, shift));
                    }
                }
            });
        }
        if !is_low {
            ui.add_space(5.0);
        }
        ui.horizontal(|ui| {
            if !is_low {
                ui.add_space(14.0);
            }
            let knob = Knob {
                name: "Wet/Dry".into(),
                label: "Wet/Dry",
                range: 0.0..=1.0,
                place: 0.5,
            };
            let mut mix = self.0.mix;
            let percent = |value: f32| format!("{:.0}%", value * 100.0);
            if knob.show_sized(ui, &mut mix, percent, is_low) {
                touched.commands.push(self.set_mix(mix));
            }
            ui.add_space(10.0);
            for (text, steps, name) in [("−", -1, "Shorter effects"), ("+", 1, "Longer effects")]
            {
                if steps > 0 {
                    let beats = egui::RichText::new(BEATS[self.0.beats].1).font(style::bold(14.0));
                    ui.add_sized([72.0, 26.0], egui::Label::new(beats));
                }
                let button = Button {
                    name: name.into(),
                    hint: "how many beats they last",
                    text,
                    ..Default::default()
                };
                if button.show(ui).clicked() {
                    touched.commands.push(self.change_beats(steps));
                }
            }
        });
        if !is_low {
            ui.add_space(5.0);
            style::caption(ui, WIDTH, "Send to effects");
        }
        ui.horizontal(|ui| {
            for (deck, on) in decks {
                let button = Button {
                    name: format!("Effects {deck:?}"),
                    hint: "sends the deck into the effects",
                    icon: Some(Icon::Stars),
                    text: &format!("{deck:?}"),
                    selected: on,
                    size: size(2.0),
                    ..Default::default()
                };
                let clicked = ui.scope(|ui| {
                    style::colour_as(ui, deck);
                    button.show(ui).clicked()
                });
                if clicked.inner {
                    touched.deck = Some(deck);
                }
            }
        });
        touched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_effect_at_a_time_unless_shift_is_held() {
        let mut effects = Effects::default();
        let chosen = |effects: &Effects| {
            let mut all = Effect::ALL.to_vec();
            all.retain(|effect| effects.0.chosen[*effect as usize]);
            all
        };
        assert_eq!(chosen(&effects), [Effect::Echo]);
        effects.choose(Effect::Reverb, false);
        effects.choose(Effect::Flanger, true);
        assert_eq!(chosen(&effects), [Effect::Flanger, Effect::Reverb]);
        effects.choose(Effect::Flanger, true);
        effects.choose(Effect::Reverb, true);
        assert_eq!(chosen(&effects), []);
        effects.choose(Effect::Phaser, false);
        effects.choose(Effect::Phaser, false);
        assert_eq!(chosen(&effects), [Effect::Phaser]);
    }

    #[test]
    fn beats_stop_at_the_ends() {
        let mut effects = Effects::default();
        for (steps, expected) in [(20, "8 beats"), (-1, "4 beats"), (-20, "1/4 beat")] {
            effects.change_beats(steps);
            assert_eq!(BEATS[effects.0.beats].1, expected);
        }
    }
}
