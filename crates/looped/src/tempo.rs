//! Speed of a deck: tempo fader, fine adjustments, push and slow down.

use eframe::egui::{self, vec2};
use looped_engine::DeckId;

use crate::fader::{Colours, Fader, MARGIN, THICKNESS};
use crate::icons::Icon;
use crate::pickup::Pickup;
use crate::style::{self, Button};
use crate::wheel::Wheel;

/// How far the fader goes on each side, in hundredths of a percent.
const RANGES: [i32; 3] = [800, 1_600, 5_000];
/// Change of a button and of a notch of the wheel, in hundredths of a percent.
const BUTTON_STEP: i32 = 10;
const WHEEL_STEP: i32 = 1;
/// Change of speed while pushing or slowing down.
const BEND: f64 = 0.04;
/// Time in which the jog wheel moves the track, and the most it can change the speed.
const JOG_SECONDS: f64 = 0.1;
const JOG_MAX: f64 = 0.4;
/// How close to the tempo the fader of the console must be to take over, as a part of the range.
const TAKEOVER: f64 = 0.01;
/// Of the column with the fader.
pub const WIDTH: f32 = 60.0;

/// Kept in hundredths of a percent, and always a whole number of them, so that what is shown
/// is exactly what is heard. Only SYNC needs to be more precise than that.
pub struct Tempo {
    value: f64,
    range: i32,
    /// 1 while pushing, -1 while slowing down: from the window and from the console.
    bend: i8,
    console_bend: i8,
    /// The fader of the console, from -1 to 1.
    pickup: Pickup,
    /// After SYNC, until the fader of the console takes over: the value and the range of
    /// before.
    before_sync: Option<(f64, i32)>,
    /// How far the jog wheel still has to move the track, in seconds.
    jog: f64,
    wheel: Wheel,
}

impl Default for Tempo {
    fn default() -> Self {
        Self {
            value: 0.0,
            range: RANGES[0],
            bend: 0,
            console_bend: 0,
            pickup: Pickup::default(),
            before_sync: None,
            jog: 0.0,
            wheel: Wheel::default(),
        }
    }
}

impl Tempo {
    /// How far it can go, as an index. A larger range needed by SYNC does not count.
    pub fn range(&self) -> usize {
        let range = self.before_sync.map_or(self.range, |(_, range)| range);
        let place = RANGES.iter().position(|other| *other == range);
        place.unwrap_or(0)
    }

    /// For a tempo that is still at its place.
    pub fn set_range(&mut self, index: usize) {
        self.range = RANGES[index.min(RANGES.len() - 1)];
    }

    /// Speed set with the fader. 1 is the original one.
    pub fn speed(&self) -> f64 {
        1.0 + self.value / 10_000.0
    }

    /// Speed at this moment, including push, slow down and jog wheel.
    pub fn current_speed(&self) -> f64 {
        let bend = (self.bend + self.console_bend).clamp(-1, 1);
        self.speed() + f64::from(bend) * BEND + self.jog_speed()
    }

    fn jog_speed(&self) -> f64 {
        (self.jog / JOG_SECONDS).clamp(-JOG_MAX, JOG_MAX)
    }

    /// The fader of the console was moved to a position, from -1, the top, to 1, the bottom.
    pub fn move_fader(&mut self, position: f64) {
        if self.pickup.moved(position, self.position(), TAKEOVER) {
            self.before_sync = None;
            self.set((position * f64::from(self.range)).round());
        }
    }

    /// Where the fader of the window is, from -1 to 1.
    fn position(&self) -> f64 {
        self.value / f64::from(self.range)
    }

    /// The fader of the console passes here from another deck.
    pub fn take_fader(&mut self, previous: &mut Self) {
        let position = self.position();
        self.pickup
            .take_from(&mut previous.pickup, position, TAKEOVER);
    }

    /// The console is gone.
    pub fn forget_fader(&mut self) {
        self.pickup.forget();
    }

    /// Goes exactly to a speed, with a larger range if needed.
    pub fn sync(&mut self, speed: f64) {
        self.before_sync.get_or_insert((self.value, self.range));
        self.pickup.wait();
        let value = (speed - 1.0) * 10_000.0;
        let ranges = RANGES.into_iter().filter(|range| *range >= self.range);
        let enough = ranges
            .into_iter()
            .find(|range| f64::from(*range) >= value.abs());
        self.range = enough.unwrap_or(RANGES[2]);
        self.set(value);
    }

    /// Undoes SYNC: goes where the fader of the console is or, if it has never said so, where
    /// the tempo was before.
    pub fn leave_sync(&mut self) {
        if let Some((value, range)) = self.before_sync.take() {
            self.range = range;
            let fader = self.pickup.stop_waiting();
            let fader = fader.map(|position| position * f64::from(range));
            self.set(fader.map_or(value, f64::round));
        }
    }

    /// 1 to push, -1 to slow down, 0 to stop.
    pub fn bend(&mut self, bend: i8) {
        self.console_bend = bend;
    }

    /// Lets go of the buttons, wherever they are.
    pub fn release(&mut self) {
        (self.bend, self.console_bend) = (0, 0);
    }

    /// Moves a playing track, by going faster or slower for a moment.
    pub fn jog(&mut self, seconds: f64) {
        self.jog += seconds;
    }

    /// To be called when some time has passed, before anything changes.
    pub fn advance(&mut self, elapsed: f64, playing: bool) {
        let done = self.jog_speed() * elapsed;
        // Never beyond the end, even if a lot of time has passed.
        self.jog = if playing && done.abs() < self.jog.abs() && self.jog.abs() > 1e-5 {
            self.jog - done
        } else {
            0.0
        };
    }

    #[cfg(test)]
    pub fn at(speed: f64) -> Self {
        Self {
            value: ((speed - 1.0) * 10_000.0).round(),
            range: RANGES[2],
            ..Self::default()
        }
    }

    fn set(&mut self, value: f64) {
        let range = f64::from(self.range);
        self.value = value.clamp(-range, range);
    }

    fn text(&self) -> String {
        let percent = self.value / 100.0;
        if self.value.round() == 0.0 {
            "0.00%".into()
        } else {
            format!("{percent:+.2}%")
        }
    }

    /// Value, fader and fine adjustments, one below the other, in the whole height.
    pub fn show_fader(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        const STEP_HEIGHT: f32 = 24.0;
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(self.text()).font(style::bold(14.0)));
            let mut percent = self.value / 100.0;
            let end = f64::from(self.range) / 100.0;
            let room = ui.available_height() - STEP_HEIGHT - ui.spacing().item_spacing.y;
            let name = format!("Tempo {deck:?}");
            let fader = Fader {
                name: &name,
                travel: room - 2.0 * MARGIN,
                thickness: THICKNESS,
                vertical: true,
                colours: Colours::Centred(style::deck_colour(deck)),
                step: Some(0.01),
            };
            // Down is faster, as on turntables.
            let show = |ui: &mut egui::Ui| fader.show(ui, &mut percent, end..=-end);
            let response = self.pickup.show(ui, show);
            if response.changed() {
                self.set((percent * 100.0).round());
            }
            if response.contains_pointer() {
                // The wheel moves the fader the way it turns.
                let steps = self.wheel.steps(ui);
                if steps != 0 {
                    self.set(self.value.round() - f64::from(steps * WHEEL_STEP));
                }
            }
            if response.interact(egui::Sense::click()).double_clicked() {
                self.set(0.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (text, step, name) in [
                    ("−", -BUTTON_STEP, "Decrease tempo"),
                    ("+", BUTTON_STEP, "Increase tempo"),
                ] {
                    let button = Button {
                        name: format!("{name} {deck:?}"),
                        hint: "by 0.1%",
                        text,
                        size: vec2((WIDTH - 4.0) / 2.0, STEP_HEIGHT),
                        ..Default::default()
                    };
                    if button.show(ui).clicked() {
                        self.set(self.value.round() + f64::from(step));
                    }
                }
            });
        });
    }

    pub fn show_range(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        ui.horizontal(|ui| {
            let space = ui.spacing().item_spacing.x * (RANGES.len() - 1) as f32;
            let width = (ui.available_width() - space) / RANGES.len() as f32;
            for range in RANGES {
                let percent = range / 100;
                let button = Button {
                    name: format!("Range {percent}% {deck:?}"),
                    hint: "how far the tempo can go",
                    text: &format!("±{percent}%"),
                    selected: self.range == range,
                    // A smaller range would change the tempo.
                    enabled: self.value.abs() <= f64::from(range),
                    size: vec2(width, 24.0),
                    ..Default::default()
                };
                if button.show(ui).clicked() {
                    self.range = range;
                }
            }
        });
    }

    /// The buttons that act while they are held.
    pub fn show_bend(
        &mut self,
        ui: &mut egui::Ui,
        deck: DeckId,
        size: egui::Vec2,
        [slower, faster]: [&'static str; 2],
    ) {
        self.bend = 0;
        for (name, icon, bend, key) in [
            ("Slow down", Icon::Slower, -1, slower),
            ("Push", Icon::Faster, 1, faster),
        ] {
            let button = Button {
                name: format!("{name} {deck:?}"),
                hint: "for as long as it is held",
                key,
                icon: Some(icon),
                size,
                hold: true,
                ..Default::default()
            };
            if button.show(ui).is_pointer_button_down_on() {
                self.bend = bend;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_shown_is_the_speed() {
        let mut tempo = Tempo::default();
        assert_eq!((tempo.speed(), tempo.text().as_str()), (1.0, "0.00%"));
        tempo.set(235.0);
        assert_eq!((tempo.speed(), tempo.text().as_str()), (1.0235, "+2.35%"));
        tempo.set(-9_999.0);
        assert_eq!((tempo.speed(), tempo.text().as_str()), (0.92, "-8.00%"));
    }

    #[test]
    fn push_and_slow_down_add_to_the_fader() {
        let mut tempo = Tempo::default();
        tempo.set(500.0);
        for (bend, expected) in [(1, 1.09), (-1, 1.01), (0, 1.05)] {
            tempo.bend = bend;
            assert!((tempo.current_speed() - expected).abs() < 1e-9);
            assert_eq!(tempo.speed(), 1.05);
        }
        // Two hands do not push twice.
        (tempo.bend, tempo.console_bend) = (1, 1);
        assert!((tempo.current_speed() - 1.09).abs() < 1e-9);
    }

    #[test]
    fn the_jog_wheel_moves_the_track_by_the_right_amount() {
        for (jog, redraw) in [(0.02, 0.016), (-0.02, 0.016), (0.1, 0.005), (0.03, 0.05)] {
            let mut tempo = Tempo::default();
            tempo.jog(jog);
            let mut moved = 0.0;
            for _ in 0..(2.0 / redraw) as usize {
                moved += (tempo.current_speed() - 1.0) * redraw;
                assert!((tempo.current_speed() - 1.0).abs() <= JOG_MAX + 1e-9);
                tempo.advance(redraw, true);
            }
            assert!((moved - jog).abs() < 1e-4, "{moved} instead of {jog}");
            assert_eq!(tempo.current_speed(), 1.0);
        }
        // Pausing cancels what is left.
        let mut tempo = Tempo::default();
        tempo.jog(0.1);
        tempo.advance(0.001, false);
        assert_eq!(tempo.current_speed(), 1.0);
    }

    #[test]
    fn after_a_sync_the_fader_of_the_console_waits() {
        let mut tempo = Tempo::default();
        tempo.move_fader(-0.5);
        tempo.sync(1.043_21);
        assert!((tempo.speed() - 1.043_21).abs() < 1e-12);
        assert_eq!((tempo.range, tempo.text().as_str()), (800, "+4.32%"));
        // Not there yet, then past it.
        tempo.move_fader(0.2);
        assert!((tempo.speed() - 1.043_21).abs() < 1e-12);
        tempo.move_fader(0.8);
        assert_eq!(tempo.speed(), 1.064);
        tempo.move_fader(0.0);
        assert_eq!(tempo.speed(), 1.0);

        // Close enough. The first message after connecting may be anywhere.
        let mut tempo = Tempo::default();
        tempo.sync(1.04);
        tempo.move_fader(1.0);
        assert_eq!(tempo.speed(), 1.04);
        tempo.move_fader(0.505);
        assert_eq!(tempo.speed(), 1.0404);
    }

    #[test]
    fn sync_makes_the_range_larger_but_never_smaller() {
        let mut tempo = Tempo::default();
        for (speed, range) in [(0.95, 800), (1.12, 1_600), (1.01, 1_600), (0.75, 5_000)] {
            tempo.sync(speed);
            assert!((tempo.speed() - speed).abs() < 1e-12);
            assert_eq!(tempo.range, range);
        }
    }

    #[test]
    fn the_fader_of_the_console_covers_the_range() {
        let mut tempo = Tempo::default();
        for (position, speed) in [(-1.0, 0.92), (0.0, 1.0), (0.5, 1.04), (1.0, 1.08)] {
            tempo.move_fader(position);
            assert_eq!(tempo.speed(), speed);
        }
    }
}
