//! Draws waveforms: a scrolling part, and the whole track.

use eframe::egui::epaint::Mesh;
use eframe::egui::{
    self, Color32, CursorIcon, FontId, Painter, Rect, Sense, Shape, Stroke, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use crate::beats::Grid;
use crate::pads::{colour, text_on};
use crate::points::{Kind, Points};
use crate::waveform::{Column, Waveform, in_groups};
use crate::wheel::Wheel;

/// Bass, mids and treble: from dark to light, so that they differ in more than the hue.
pub const COLOURS: [Color32; 3] = [
    Color32::from_rgb(110, 70, 220),
    Color32::from_rgb(235, 130, 40),
    Color32::from_rgb(255, 240, 170),
];
pub const POSITION_COLOUR: Color32 = Color32::WHITE;
/// Of the beats, and of the first one of each bar.
pub const BEAT_COLOUR: Color32 = Color32::from_rgba_premultiplied(90, 90, 90, 90);
pub const BAR_COLOUR: Color32 = Color32::from_rgba_premultiplied(200, 60, 60, 200);
/// Laid over the part being repeated.
pub const LOOP_COLOUR: Color32 = Color32::from_rgba_premultiplied(20, 70, 40, 70);
pub const LOOP_IN_COLOUR: Color32 = Color32::from_rgb(80, 230, 160);
pub const CUE_COLOUR: Color32 = Color32::from_rgb(90, 220, 120);

/// Seconds across the window, from the closest zoom to the farthest.
const ZOOMS: [f64; 5] = [2.0, 4.0, 8.0, 16.0, 32.0];

/// How a part already played looks compared to the rest.
pub fn dimmed(colour: Color32) -> Color32 {
    colour.gamma_multiply(0.35)
}

/// Zoom of the scrolling waveforms.
pub struct Zoom {
    index: usize,
    wheel: Wheel,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            index: 2,
            wheel: Wheel::default(),
        }
    }
}

impl Zoom {
    pub fn at(index: usize) -> Self {
        Self {
            index: index.min(ZOOMS.len() - 1),
            wheel: Wheel::default(),
        }
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn seconds(&self) -> f64 {
        ZOOMS[self.index]
    }

    pub fn can_zoom_in(&self) -> bool {
        self.index > 0
    }

    pub fn can_zoom_out(&self) -> bool {
        self.index + 1 < ZOOMS.len()
    }

    pub fn zoom_in(&mut self) {
        self.index = self.index.saturating_sub(1);
    }

    pub fn zoom_out(&mut self) {
        self.index = (self.index + 1).min(ZOOMS.len() - 1);
    }

    /// Follows the mouse wheel: away from the user to zoom in.
    pub fn follow_wheel(&mut self, ui: &egui::Ui) {
        let steps = self.wheel.steps(ui);
        for _ in 0..steps.abs() {
            if steps > 0 {
                self.zoom_in();
            } else {
                self.zoom_out();
            }
        }
    }
}

/// Points of the track to show, in seconds.
pub struct Marks<'a> {
    pub position: f64,
    pub cue_point: f64,
    pub points: &'a Points,
    /// The part being repeated.
    pub looping: Option<(f64, f64)>,
    /// Where a loop will begin, if its end is still missing.
    pub loop_in: Option<f64>,
}

/// Loop, beginning of a loop and hot cues, given where each time is drawn.
fn draw_points(painter: &Painter, rect: Rect, marks: &Marks, x: impl Fn(f64) -> f32) {
    if let Some((start, end)) = marks.looping {
        let part = Rect::from_x_y_ranges(x(start)..=x(end), rect.y_range());
        painter.rect_filled(part.intersect(rect), 0.0, LOOP_COLOUR);
    }
    let bar = |x: f32| Rect::from_x_y_ranges(x..=x + 1.5, rect.y_range());
    if let Some(start) = marks.loop_in {
        painter.rect_filled(bar(x(start)), 0.0, LOOP_IN_COLOUR);
    }
    for (slot, cue) in marks.points.all(Kind::HotCue) {
        let left = x(cue.start);
        // Its name goes to the right.
        if left < rect.left() - 300.0 || left > rect.right() {
            continue;
        }
        painter.rect_filled(bar(left), 0.0, colour(cue.colour));
        let text = format!("{} {}", slot + 1, cue.name);
        let text = painter.layout_no_wrap(
            text.trim_end().into(),
            FontId::proportional(10.0),
            text_on(cue.colour),
        );
        let corner = pos2(left, rect.bottom() - text.size().y - 1.0);
        let flag = Rect::from_min_size(corner, text.size() + vec2(6.0, 1.0));
        painter.rect_filled(flag, 0.0, colour(cue.colour));
        painter.galley(corner + vec2(3.0, 0.0), text, Color32::WHITE);
    }
}

/// A flag at the cue point.
fn cue_mark(painter: &Painter, rect: Rect, x: f32) {
    let corners = [(-7.0, 0.0), (7.0, 0.0), (0.0, 10.0)];
    let points = corners.map(|(right, down)| pos2(x + right, rect.top() + down));
    let flag = Shape::convex_polygon(points.into(), CUE_COLOUR, Stroke::NONE);
    painter.add(flag);
}

/// The part of the track around the position, which stays in the centre. `seconds` are those
/// of the track across the whole width.
///
/// What the mouse does to a scrolling waveform that can be dragged.
#[derive(Default)]
pub struct Dragged {
    pub held: bool,
    /// How far the hand has moved the track, in seconds.
    pub moved: f64,
}

/// Returns nothing if it cannot be dragged.
#[expect(
    clippy::too_many_arguments,
    reason = "each one is a different thing to draw"
)]
pub fn scrolling(
    ui: &mut egui::Ui,
    name: &str,
    size: egui::Vec2,
    waveform: Option<&Waveform>,
    marks: Marks,
    grid: Option<Grid>,
    seconds: f64,
    draggable: bool,
) -> Dragged {
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::hover());
    if draggable {
        response = response
            .interact(Sense::drag())
            .on_hover_cursor(CursorIcon::Grab);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
    let painter = background(ui, rect);
    if let Some(waveform) = waveform {
        let seconds_per_point = seconds / f64::from(rect.width());
        let position = marks.position;
        let x = |time: f64| rect.center().x + ((time - position) / seconds_per_point) as f32;
        let visible = position - seconds / 2.0..position + seconds / 2.0;
        let mut mesh = Mesh::default();
        for (time, column) in waveform.part(visible.clone(), seconds_per_point) {
            add_column(&mut mesh, rect, x(time.start), x(time.end), column, COLOURS);
        }
        painter.add(mesh);
        for (beat, is_first) in grid.iter().flat_map(|grid| grid.between(visible.clone())) {
            let (width, colour) = if is_first {
                (1.5, BAR_COLOUR)
            } else {
                (1.0, BEAT_COLOUR)
            };
            painter.vline(x(beat), rect.y_range(), Stroke::new(width, colour));
        }
        draw_points(&painter, rect, &marks, x);
        cue_mark(&painter, rect, x(marks.cue_point));
    }
    painter.vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(2.0, POSITION_COLOUR),
    );
    // Dragging to the left goes forward.
    let moved = f64::from(-response.drag_delta().x / rect.width()) * seconds;
    Dragged {
        held: draggable && response.is_pointer_button_down_on(),
        moved: if response.dragged() { moved } else { 0.0 },
    }
}

/// The whole track. Clicking or dragging gives the point under the pointer, in seconds.
pub fn whole_track(
    ui: &mut egui::Ui,
    name: &str,
    size: egui::Vec2,
    waveform: Option<&Waveform>,
    marks: Marks,
    duration: f64,
) -> Option<f64> {
    let sense = if waveform.is_some() {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::slider(waveform.is_some(), marks.position, name));
    let painter = background(ui, rect);
    let waveform = waveform?;

    let position_x = rect.left() + (marks.position / duration) as f32 * rect.width();
    let width = rect.width() / waveform.overview.len() as f32;
    let mut mesh = Mesh::default();
    for (index, column) in waveform.overview.iter().enumerate() {
        let left = rect.left() + index as f32 * width;
        let colours = if left + width / 2.0 < position_x {
            COLOURS.map(dimmed)
        } else {
            COLOURS
        };
        add_column(&mut mesh, rect, left, left + width, *column, colours);
    }
    painter.add(mesh);
    let x = |time: f64| rect.left() + (time / duration) as f32 * rect.width();
    draw_points(&painter, rect, &marks, x);
    let cue_x = x(marks.cue_point);
    cue_mark(&painter, rect, cue_x);
    painter.vline(
        position_x,
        rect.y_range(),
        Stroke::new(2.0, POSITION_COLOUR),
    );

    let held = response.is_pointer_button_down_on();
    let pointer = response.interact_pointer_pos().filter(|_| held)?;
    let along = (pointer.x - rect.left()) / rect.width();
    Some(f64::from(along.clamp(0.0, 1.0)) * duration)
}

/// What a waveform is drawn on, with the flat line of silence.
fn background(ui: &egui::Ui, rect: Rect) -> Painter {
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    painter.rect_filled(rect, 2.0, visuals.extreme_bg_color);
    let line = Stroke::new(1.0, visuals.weak_text_color());
    painter.hline(rect.x_range(), rect.center().y, line);
    painter
}

/// Adds a bar for each band, the highest behind, so that none is hidden.
/// The whole track in the library, one column for each point.
pub fn small(painter: &Painter, rect: Rect, wave: &[Column]) {
    let columns: Vec<_> = in_groups(wave, rect.width() as usize).collect();
    let width = rect.width() / columns.len().max(1) as f32;
    let mut mesh = Mesh::default();
    for (index, column) in columns.into_iter().enumerate() {
        let left = rect.left() + index as f32 * width;
        add_column(&mut mesh, rect, left, left + width, column, COLOURS);
    }
    painter.add(mesh);
}

fn add_column(
    mesh: &mut Mesh,
    rect: Rect,
    left: f32,
    right: f32,
    column: Column,
    colours: [Color32; 3],
) {
    let mut bands = [0, 1, 2];
    bands.sort_by_key(|band| std::cmp::Reverse(column[*band]));
    for band in bands {
        if column[band] > 0 {
            let height = rect.height() * f32::from(column[band]) / 255.0;
            let center = pos2((left + right) / 2.0, rect.center().y);
            let bar = Rect::from_center_size(center, vec2(right - left, height));
            mesh.add_colored_rect(bar, colours[band]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_stays_within_its_limits() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.seconds(), 8.0);
        for _ in 0..10 {
            zoom.zoom_in();
        }
        assert_eq!(zoom.seconds(), 2.0);
        assert!(!zoom.can_zoom_in() && zoom.can_zoom_out());
        for _ in 0..10 {
            zoom.zoom_out();
        }
        assert_eq!(zoom.seconds(), 32.0);
        assert!(zoom.can_zoom_in() && !zoom.can_zoom_out());
    }

    #[test]
    fn the_highest_band_is_drawn_first() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let mut mesh = Mesh::default();
        add_column(&mut mesh, rect, 0.0, 1.0, [100, 200, 0], COLOURS);
        let colours: Vec<_> = mesh.vertices.chunks(4).map(|bar| bar[0].color).collect();
        assert_eq!(colours, [COLOURS[1], COLOURS[0]]);
    }
}
