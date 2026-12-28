//! A knob: turned by dragging up and down or with the wheel, back to its place with a
//! double click.

use std::f32::consts::TAU;
use std::ops::RangeInclusive;

use eframe::egui::{self, Color32, CursorIcon, Rect, Sense, Shape, Stroke, WidgetInfo, pos2, vec2};

use crate::style::{BUTTON, EDGE, WELL};
use crate::wheel::Wheel;

/// Of a knob with its name below, and of its body.
pub const WIDTH: f32 = 56.0;
pub const HEIGHT: f32 = 56.0;
const RADIUS: f32 = 14.0;
/// The same for one with its name beside it.
pub const SMALL_WIDTH: f32 = 84.0;
const SMALL_HEIGHT: f32 = 32.0;
const SMALL_RADIUS: f32 = 10.0;
/// Movement of the hand from one end to the other.
const POINTS_PER_TURN: f32 = 200.0;
/// Notches of the wheel from one end to the other.
const NOTCHES_PER_TURN: f32 = 40.0;
/// Around its place the knob sticks to it, for this part of a turn.
const DETENT: f32 = 0.02;
/// Angle left empty at the bottom, as part of a circle.
const GAP: f32 = 0.25;

pub struct Knob<'a> {
    /// Unique, for tests and screen readers.
    pub name: String,
    /// What is written with it, while nobody touches it.
    pub label: &'a str,
    pub range: RangeInclusive<f32>,
    /// Where a double click brings it.
    pub place: f32,
}

/// What a knob remembers between redraws.
#[derive(Clone, Default)]
struct Turning {
    wheel: Wheel,
    /// Where the knob was when it was grabbed.
    grabbed_at: f32,
}

impl Knob<'_> {
    /// Shows the knob, with `text` for its value. Returns true if it was turned.
    pub fn show(self, ui: &mut egui::Ui, value: &mut f32, text: impl Fn(f32) -> String) -> bool {
        self.show_sized(ui, value, text, false)
    }

    /// The same, in less room: lower, with the name beside it.
    pub fn show_small(
        self,
        ui: &mut egui::Ui,
        value: &mut f32,
        text: impl Fn(f32) -> String,
    ) -> bool {
        self.show_sized(ui, value, text, true)
    }

    fn show_sized(
        self,
        ui: &mut egui::Ui,
        value: &mut f32,
        text: impl Fn(f32) -> String,
        small: bool,
    ) -> bool {
        let before = *value;
        let size = if small {
            vec2(SMALL_WIDTH, SMALL_HEIGHT)
        } else {
            vec2(WIDTH, HEIGHT)
        };
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
        *value = self.turned(ui, &response, *value);
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo {
            current_text_value: Some(text(*value)),
            ..WidgetInfo::slider(enabled, f64::from(*value), &self.name)
        });

        let (centre, radius, written) = if small {
            let centre = pos2(rect.left() + 17.0, rect.center().y);
            let left = centre.x + 18.0;
            let written = Rect::from_x_y_ranges(left..=rect.right(), rect.y_range());
            (centre, SMALL_RADIUS, written)
        } else {
            let centre = pos2(rect.center().x, rect.top() + 21.0);
            let written = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 15.0), rect.max);
            (centre, RADIUS, written)
        };
        self.paint(ui, &response, centre, radius, *value);

        // The value takes the place of the name.
        let is_touched = response.dragged() || (enabled && response.contains_pointer());
        let shown = if is_touched {
            egui::RichText::new(text(*value))
        } else {
            egui::RichText::new(self.label).weak()
        };
        let label = egui::Label::new(shown.size(11.0)).extend();
        let layout = if small {
            egui::Layout::left_to_right(egui::Align::Center)
        } else {
            egui::Layout::top_down(egui::Align::Center)
        };
        ui.new_child(egui::UiBuilder::new().max_rect(written).layout(layout))
            .add(label);
        *value != before
    }

    fn paint(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        centre: egui::Pos2,
        radius: f32,
        value: f32,
    ) {
        let point = |value: f32, radius: f32| {
            let turn = GAP / 2.0 + self.along(value) * (1.0 - GAP);
            let (sin, cos) = (turn * TAU).sin_cos();
            // From the bottom, clockwise.
            pos2(centre.x - sin * radius, centre.y + cos * radius)
        };
        let painter = ui.painter();
        let arc = |from: f32, to: f32, colour: Color32| {
            let points = (0..=24).map(|step| {
                let part = step as f32 / 24.0;
                point(from + (to - from) * part, radius + 5.0)
            });
            painter.add(Shape::line(points.collect(), Stroke::new(3.5, colour)));
        };
        arc(*self.range.start(), *self.range.end(), WELL);
        if value != self.place {
            arc(self.place, value, ui.visuals().selection.bg_fill);
        }
        let visuals = ui.style().interact(response);
        let edge = match response.hovered() || response.dragged() {
            true => visuals.bg_stroke.color,
            false => EDGE,
        };
        painter.circle(centre, radius, BUTTON, Stroke::new(1.5, edge));
        let hand = [point(value, radius * 0.3), point(value, radius * 0.9)];
        painter.line_segment(hand, Stroke::new(2.5, Color32::WHITE));
    }

    fn turned(&self, ui: &egui::Ui, response: &egui::Response, value: f32) -> f32 {
        let (start, end) = (*self.range.start(), *self.range.end());
        let size = end - start;
        let mut turning: Turning = ui
            .data(|data| data.get_temp(response.id))
            .unwrap_or_default();
        let mut value = value;
        if response.double_clicked() {
            value = self.place;
        } else if response.dragged() {
            if response.drag_started() {
                turning.grabbed_at = value;
            }
            // From where it was grabbed: egui notices a drag only after a few points.
            let moved = response.total_drag_delta().unwrap_or_default();
            let hand = turning.grabbed_at - moved.y / POINTS_PER_TURN * size;
            let hand = hand.clamp(start, end);
            value = if (hand - self.place).abs() < DETENT * size {
                self.place
            } else {
                hand
            };
        } else if response.contains_pointer() && ui.is_enabled() {
            let steps = turning.wheel.steps(ui);
            if steps != 0 {
                // On whole notches, so that the wheel can go back exactly to its place.
                let notch = size / NOTCHES_PER_TURN;
                let notches = ((value - self.place) / notch).round() + steps as f32;
                value = (self.place + notches * notch).clamp(start, end);
            }
        }
        ui.data_mut(|data| data.insert_temp(response.id, turning));
        value
    }

    /// From 0, one end, to 1, the other.
    fn along(&self, value: f32) -> f32 {
        (value - self.range.start()) / (self.range.end() - self.range.start())
    }
}
