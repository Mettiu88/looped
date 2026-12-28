//! Counts the notches of the mouse wheel.

use eframe::egui;

/// Points of a touchpad scroll that are worth a notch of a mouse wheel.
const POINTS_PER_NOTCH: f32 = 50.0;

#[derive(Clone, Default)]
pub struct Wheel {
    /// Movement not yet worth a notch.
    rest: f32,
}

impl Wheel {
    /// Notches turned since the last redraw, positive away from the user.
    pub fn steps(&mut self, ui: &egui::Ui) -> i32 {
        self.rest += ui.input(|input| {
            let notches = input.events.iter().map(|event| match event {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Point => delta.y / POINTS_PER_NOTCH,
                    _ => delta.y,
                },
                _ => 0.0,
            });
            notches.sum::<f32>()
        });
        let steps = self.rest.trunc();
        self.rest -= steps;
        steps as i32
    }
}
