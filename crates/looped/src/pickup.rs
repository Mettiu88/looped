//! A fader or a knob of the console that is not where its value is: it does nothing until it
//! gets there. It happens after SYNC, and when it passes from a deck to another.

use eframe::egui;

/// Close enough for controls that send 128 values from one end to the other, on a scale from
/// -1 to 1.
pub const CLOSE: f64 = 0.02;
/// How a control that is waiting is drawn, compared to the others.
const OPACITY: f32 = 0.4;

#[derive(Default)]
pub struct Pickup {
    /// Where the control is, if it has said so.
    last: Option<f64>,
    waiting: bool,
}

impl Pickup {
    /// The control was moved to a position. Tells whether it acts on its value.
    pub fn moved(&mut self, position: f64, value: f64, close: f64) -> bool {
        let before = self.last.replace(position);
        if self.waiting {
            let is_there = (position - value).abs() <= close;
            // A quick hand may go past the value from one message to the next.
            let went_past =
                before.is_some_and(|before| (before - value) * (position - value) < 0.0);
            self.waiting = !(is_there || went_past);
        }
        !self.waiting
    }

    /// The value was changed by something else.
    pub fn wait(&mut self) {
        self.waiting = true;
    }

    /// The control passes here from another deck.
    pub fn take_from(&mut self, previous: &mut Self, value: f64, close: f64) {
        self.last = previous.last.take();
        self.waiting = self.last.is_some_and(|last| (last - value).abs() > close);
    }

    /// The control goes back to work. Returns where it is.
    pub fn stop_waiting(&mut self) -> Option<f64> {
        self.waiting = false;
        self.last
    }

    /// The console is gone.
    pub fn forget(&mut self) {
        self.last = None;
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting && self.last.is_some()
    }

    /// Draws a control, dimmer while that of the console is waiting.
    pub fn show<R>(&self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let is_waiting = self.is_waiting();
        let shown = ui.scope(|ui| {
            if is_waiting {
                ui.multiply_opacity(OPACITY);
            }
            add(ui)
        });
        if is_waiting {
            shown
                .response
                .on_hover_text("On the console, move it here to take control");
        }
        shown.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_until_the_control_gets_there() {
        let (mut old, mut new) = (Pickup::default(), Pickup::default());
        assert!(old.moved(0.2, 0.9, CLOSE));
        new.take_from(&mut old, 0.7, CLOSE);
        assert!(new.is_waiting());
        assert!(!new.moved(0.5, 0.7, CLOSE));
        assert!(new.moved(0.69, 0.7, CLOSE));
        // From then on it acts wherever it goes.
        assert!(new.moved(0.1, 0.69, CLOSE));

        // Past it, in one go.
        old.take_from(&mut new, 0.5, CLOSE);
        assert!(!old.moved(0.3, 0.5, CLOSE));
        assert!(old.moved(0.8, 0.5, CLOSE));
    }

    #[test]
    fn it_does_not_wait_without_a_reason() {
        let (mut old, mut new) = (Pickup::default(), Pickup::default());
        // No console.
        new.take_from(&mut old, 0.7, CLOSE);
        assert!(!new.is_waiting());
        // Already there.
        new.moved(0.7, 0.7, CLOSE);
        old.take_from(&mut new, 0.7, CLOSE);
        assert!(!old.is_waiting() && old.moved(0.1, 0.7, CLOSE));
    }
}
