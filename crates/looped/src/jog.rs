//! The jog wheel of a deck in the window. See `docs/features/jogs.md`.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Color32, CursorIcon, PointerButton, Pos2, Rect, Sense, Stroke, WidgetInfo, pos2, vec2,
};
use looped_engine::DeckId;

use crate::style::{self, BUTTON, EDGE, INK, LIGHTER, PANEL, WELL, mixed};
use crate::wheel::Wheel;

/// The window has wheels from this width on.
pub const MIN_WINDOW_WIDTH: f32 = 1400.0;
/// Of track in a turn, in seconds: a record at 33 1/3.
pub const TURN: f64 = 1.8;
/// How far a turn that pushes moves a playing track, in seconds.
pub const PUSH: f64 = 0.1;
/// How far a notch of the mouse wheel moves a track, in seconds.
pub const NOTCH: f64 = 0.005;
/// Closer to the centre than this part of the radius, a small movement would be a large turn.
const STILL: f32 = 0.15;
/// The speed of the hand is measured over this time, in seconds.
const MEASURE: f64 = 0.03;
/// A wheel let go carries the track along if it is this much faster than it, or goes backwards
/// faster than this. The same as in the engine.
const SPINNING: f64 = 0.3;
/// The fastest a wheel let go can spin.
const MAX_SPIN: f64 = 3.0;
/// How much speed it loses in a second, as the wheel of the console does.
const BRAKE: f64 = 2.3;

/// What the mouse is holding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// The wheel, to scratch.
    Scratch,
    /// The wheel, to push or to place the track.
    Push,
    /// The waveform, to scratch.
    Waveform,
}

#[derive(Default)]
pub struct Jog {
    pub grip: Option<Grip>,
    /// The button of the mouse went down here, whatever has happened since then.
    is_down: bool,
    /// Where the hand is around the centre, in turns.
    angle: Option<f32>,
    /// Of the hand, compared to the original speed of the track.
    speed: f64,
    is_spinning: bool,
    wheel: Wheel,
}

/// What the mouse has done to the wheel since the last redraw.
#[derive(Default)]
pub struct Touched {
    pub pressed: bool,
    pub held: bool,
    /// Clockwise if positive.
    pub turns: f64,
    pub notches: i32,
}

impl Jog {
    /// Whether the window has to be redrawn to follow it.
    pub fn is_moving(&self) -> bool {
        self.grip.is_some() || self.is_spinning
    }

    pub fn take(&mut self, grip: Grip) {
        self.grip = Some(grip);
        (self.speed, self.is_spinning) = (0.0, false);
    }

    /// Without spinning. The mouse has to let go and press again.
    pub fn lose(&mut self) {
        (self.grip, self.is_spinning) = (None, false);
    }

    /// The hand has moved the track by some seconds, or by none.
    pub fn measure(&mut self, moved: f64, elapsed: f64) {
        if elapsed > 0.0 {
            let part = (elapsed / MEASURE).min(1.0);
            self.speed += (moved / elapsed - self.speed) * part;
        }
    }

    /// The track goes at a speed of its own, 0 if it is paused.
    pub fn let_go(&mut self, own: f64) {
        self.grip = None;
        self.speed = self.speed.clamp(-MAX_SPIN, MAX_SPIN);
        self.is_spinning = self.speed > own + SPINNING || self.speed < -SPINNING;
    }

    /// How far a wheel that was let go carries the track meanwhile, in seconds.
    pub fn spin(&mut self, elapsed: f64) -> Option<f64> {
        if !self.is_spinning {
            return None;
        }
        let moved = self.speed * elapsed;
        let slower = (self.speed.abs() - BRAKE * elapsed).max(0.0);
        self.speed = slower.copysign(self.speed);
        self.is_spinning = slower > 0.0;
        Some(moved)
    }

    /// `position` is that of the track, in seconds, if there is one.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        deck: DeckId,
        position: Option<f64>,
    ) -> Touched {
        let radius = rect.width() / 2.0;
        let id = ui.scope_id().with("jog");
        let response = ui.interact(rect, id, Sense::drag());
        let turn = (position.unwrap_or(0.0) / TURN).rem_euclid(1.0);
        let name = format!("Jog {deck:?}");
        response.widget_info(|| WidgetInfo::slider(position.is_some(), turn, &name));

        let mut touched = Touched::default();
        if position.is_some() {
            touched = self.follow(ui, &response, rect.center(), radius);
        } else {
            self.is_down = response.is_pointer_button_down_on();
        }
        paint(ui, rect.center(), radius, deck, position.map(|_| turn), {
            self.grip.is_some() || response.hovered()
        });
        touched
    }

    fn follow(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        centre: Pos2,
        radius: f32,
    ) -> Touched {
        let is_left = ui.input(|input| input.pointer.button_down(PointerButton::Primary));
        let held = is_left && response.is_pointer_button_down_on();
        let was_down = std::mem::replace(&mut self.is_down, held);
        let mut touched = Touched {
            held,
            ..Touched::default()
        };
        let angle = |point: Pos2| {
            let away = point - centre;
            (away.length() >= radius * STILL).then(|| away.y.atan2(away.x) / TAU)
        };
        if held && !was_down {
            let point = response.interact_pointer_pos();
            let point = point.filter(|point| centre.distance(*point) <= radius);
            touched.pressed = point.is_some();
            self.angle = point.and_then(angle);
        } else if was_down {
            // Every movement, not only the last one: a quick hand goes far in a redraw.
            let points: Vec<_> = ui.input(|input| {
                let events = input.events.iter().filter_map(|event| match event {
                    egui::Event::PointerMoved(point) => Some(*point),
                    _ => None,
                });
                events.collect()
            });
            for point in points {
                let now = angle(point);
                if let (Some(before), Some(now)) = (self.angle, now) {
                    // The shorter way around.
                    let turned = now - before;
                    touched.turns += f64::from(turned - turned.round());
                }
                self.angle = now;
            }
        }
        if !held && response.contains_pointer() {
            touched.notches = self.wheel.steps(ui);
        }
        let cursor = match held {
            true => CursorIcon::Grabbing,
            false => CursorIcon::Grab,
        };
        response.clone().on_hover_and_drag_cursor(cursor);
        touched
    }
}

/// `turn` is where the mark is, from the top. Without it there is no track.
fn paint(ui: &egui::Ui, centre: Pos2, radius: f32, deck: DeckId, turn: Option<f64>, lit: bool) {
    let painter = ui.painter();
    let has_track = turn.is_some();
    let faded = |colour: Color32| match has_track {
        true => colour,
        false => mixed(colour, PANEL, 0.6),
    };
    let colour = faded(style::deck_colour(deck));
    let edge = if lit && has_track { LIGHTER } else { BUTTON };
    painter.circle(centre, radius - 1.0, edge, Stroke::new(1.5, EDGE));
    let platter = radius * 0.88;
    painter.circle(centre, platter, WELL, Stroke::new(2.5, colour));
    for groove in 1..=5 {
        let far = platter * (0.42 + 0.1 * groove as f32);
        painter.circle_stroke(centre, far, Stroke::new(1.0, faded(BUTTON)));
    }
    if let Some(turn) = turn {
        let (sin, cos) = (turn as f32 * TAU).sin_cos();
        let point = |far: f32| pos2(centre.x + sin * far, centre.y - cos * far);
        let ends = [point(platter * 0.42), point(platter * 0.95)];
        painter.line_segment(ends, Stroke::new((radius / 25.0).max(4.0), INK));
    }
    painter.circle_filled(centre, platter * 0.34, faded(BUTTON));
    let size = (radius * 0.34).min(36.0);
    let letter = Rect::from_center_size(centre, vec2(size, size));
    if has_track {
        style::badge(painter, letter, deck);
    } else {
        let font = style::bold(size * 0.65 + 1.0);
        let middle = egui::Align2::CENTER_CENTER;
        painter.text(centre, middle, format!("{deck:?}"), font, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    fn thrown(speed: f64, own: f64) -> Jog {
        let mut jog = Jog::default();
        jog.take(Grip::Scratch);
        for _ in 0..30 {
            jog.measure(speed * FRAME, FRAME);
        }
        jog.let_go(own);
        jog
    }

    #[test]
    fn only_a_quick_wheel_spins() {
        for (speed, own, spins) in [
            (-2.0, 1.0, true),
            (2.0, 1.0, true),
            (1.0, 1.0, false),
            (-0.2, 1.0, false),
            (1.0, 0.0, true),
            (0.0, 0.0, false),
        ] {
            assert_eq!(thrown(speed, own).is_moving(), spins, "{speed}, {own}");
        }
    }

    #[test]
    fn it_slows_down_until_it_stops() {
        let mut jog = thrown(-2.3, 1.0);
        let moves: Vec<_> = std::iter::from_fn(|| jog.spin(FRAME)).collect();
        assert!((55..=62).contains(&moves.len()), "{}", moves.len());
        assert!(moves.windows(2).all(|pair| pair[0] < pair[1]));
        assert!((moves.iter().sum::<f64>() + 1.15).abs() < 0.05);
        // However strong the hand was.
        assert!(thrown(-20.0, 1.0).spin(FRAME).unwrap() >= -MAX_SPIN * FRAME);
    }
}
