//! A fader like those of a console: a cap that slides between two rows of notches.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Color32, Rect, Stroke, StrokeKind, emath::Numeric, pos2, style::HandleShape, vec2,
};

use crate::style::{BUTTON, DIM, EDGE, INK, LIGHTER, WELL, mixed};

/// Of most of them, across the way they move.
pub const THICKNESS: f32 = 36.0;
/// Beyond the last position of the cap, at each end: half of it.
pub const MARGIN: f32 = 10.0;
const NOTCHES: usize = 10;
const TRACK: f32 = 4.0;

pub struct Fader<'a> {
    /// Unique, for tests and screen readers.
    pub name: &'a str,
    /// How far the cap goes from one end to the other.
    pub travel: f32,
    pub thickness: f32,
    pub vertical: bool,
    /// Of the cap and of the part behind it, or of the two sides of a crossfader.
    pub colours: Colours,
    /// The value changes by this much at least.
    pub step: Option<f64>,
}

#[derive(Clone, Copy)]
pub enum Colours {
    /// The part between the beginning and the cap is filled.
    Filled(Color32),
    /// Nothing is filled, and the notch in the centre is evident.
    Centred(Color32),
    Sides([Color32; 2]),
}

impl Fader<'_> {
    pub fn show<T: Numeric>(
        &self,
        ui: &mut egui::Ui,
        value: &mut T,
        range: RangeInclusive<T>,
    ) -> egui::Response {
        let (start, end) = (range.start().to_f64(), range.end().to_f64());
        // It works like any other slider of egui, but it is drawn by us.
        let mut slider = egui::Slider::new(value, range)
            .show_value(false)
            .handle_shape(HandleShape::Rect {
                aspect_ratio: MARGIN / (self.thickness / 2.5),
            });
        if self.vertical {
            slider = slider.vertical();
        }
        if let Some(step) = self.step {
            slider = slider.step_by(step);
        }
        let response = ui.scope(|ui| {
            ui.set_opacity(0.0);
            ui.spacing_mut().interact_size.y = self.thickness;
            ui.spacing_mut().slider_width = self.travel + 2.0 * MARGIN;
            ui.add(slider)
        });
        let response = response.inner.accessible_name(self.name);
        let along = (value.to_f64() - start) / (end - start);
        self.paint(ui, &response, along as f32);
        response
    }

    /// `along` goes from 0, the bottom or the left, to 1.
    fn paint(&self, ui: &egui::Ui, response: &egui::Response, along: f32) {
        let area = response.rect;
        let painter = ui.painter();
        // A part of the fader: along its way, from 0 to 1, and across it, from its centre.
        let centre = area.center();
        let point = |along: f32, across: f32| {
            let along = (along - 0.5) * self.travel;
            if self.vertical {
                pos2(centre.x + across, centre.y - along)
            } else {
                pos2(centre.x + along, centre.y + across)
            }
        };
        let faded = |colour| match ui.is_enabled() {
            true => colour,
            false => mixed(colour, BUTTON, 0.6),
        };
        for notch in 0..=NOTCHES {
            let is_centre = notch == NOTCHES / 2;
            let along = notch as f32 / NOTCHES as f32;
            let (colour, width) = match self.colours {
                Colours::Centred(_) if is_centre => (INK, 2.0),
                Colours::Sides(_) if is_centre => (DIM, 1.5),
                _ => (EDGE, 1.0),
            };
            for side in [-1.0, 1.0] {
                let ends = [
                    point(along, side * 7.0),
                    point(along, side * (self.thickness / 2.0 - 1.0)),
                ];
                painter.line_segment(ends, Stroke::new(width, faded(colour)));
            }
        }
        let track = |from: f32, to: f32, colour: Color32| {
            let half = TRACK / 2.0;
            let part = Rect::from_two_pos(point(from, -half), point(to, half));
            painter.rect_filled(part, half, faded(colour));
        };
        track(0.0, 1.0, WELL);
        let line = match self.colours {
            Colours::Filled(colour) => {
                track(0.0, along, colour);
                colour
            }
            Colours::Centred(colour) => colour,
            Colours::Sides([left, right]) => {
                track(0.0, 0.4, left);
                track(0.6, 1.0, right);
                INK
            }
        };

        let turned = |along: f32, across: f32| match self.vertical {
            true => vec2(across, along),
            false => vec2(along, across),
        };
        let middle = point(along, 0.0);
        let cap = Rect::from_center_size(middle, turned(2.0 * MARGIN, self.thickness - 2.0));
        let shadow = cap.translate(vec2(0.0, 2.0));
        painter.rect_filled(shadow, 4.0, Color32::from_black_alpha(90));
        let is_held = response.hovered() || response.dragged();
        let (body, edge) = match is_held {
            true => (LIGHTER, DIM),
            false => (BUTTON, EDGE),
        };
        painter.rect(cap, 4.0, body, Stroke::new(1.5, edge), StrokeKind::Inside);
        let line_rect = Rect::from_center_size(middle, turned(3.0, self.thickness - 6.0));
        painter.rect_filled(line_rect, 1.0, faded(line));
    }
}
