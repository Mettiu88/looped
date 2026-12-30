//! How the window looks: colours, fonts, and the controls that every part of it uses.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter,
    Pos2, Rect, Sense, Stroke, TextStyle, Vec2, WidgetInfo, accesskit::Role, pos2, vec2,
};
use looped_engine::DeckId;

use crate::icons::{self, Icon};

/// Text, and text that matters less.
pub const INK: Color32 = Color32::from_rgb(0xE6, 0xE7, 0xEA);
pub const DIM: Color32 = Color32::from_rgb(0xA2, 0xA7, 0xB1);
/// Text over the colour of a deck.
pub const DARK_INK: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0E);
pub const PANEL: Color32 = Color32::from_rgb(0x24, 0x27, 0x2C);
/// Where something moves, or is written.
pub const WELL: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
pub const BUTTON: Color32 = Color32::from_rgb(0x35, 0x39, 0x40);
/// A button under the mouse, and what is chosen in a list.
pub const LIGHTER: Color32 = Color32::from_rgb(0x4A, 0x4F, 0x59);
pub const EDGE: Color32 = Color32::from_rgb(0x50, 0x55, 0x5F);
pub const LINE: Color32 = Color32::from_rgb(0x3A, 0x3E, 0x46);
/// Of the levels, and of what goes well or not.
pub const GREEN: Color32 = Color32::from_rgb(0x3E, 0xCF, 0x73);
pub const YELLOW: Color32 = Color32::from_rgb(0xF5, 0xCF, 0x3C);
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x45, 0x38);
/// Of the decks, from A to D.
pub const DECKS: [Color32; looped_engine::DECKS] = [
    Color32::from_rgb(0x4C, 0x9B, 0xE8),
    Color32::from_rgb(0xE8, 0x74, 0x3B),
    Color32::from_rgb(0xA8, 0x84, 0xE8),
    Color32::from_rgb(0xE0, 0xC0, 0x40),
];

const RADIUS: u8 = 4;
/// Space between an icon and its word, and beside them.
const ICON_SPACE: f32 = 5.0;
const PADDING: f32 = 9.0;
/// The same where there is little room.
pub const TIGHT: f32 = 6.0;
const ICON_SIZE: f32 = 16.0;

pub fn deck_colour(deck: DeckId) -> Color32 {
    DECKS[deck as usize]
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Gives a new window its fonts and its colours.
pub fn apply(context: &egui::Context) {
    context.set_fonts(fonts());
    // Whatever the colours of the computer are.
    context.set_theme(egui::Theme::Dark);
    context.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, bold(12.5)),
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Heading, bold(18.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();
        style.interaction.selectable_labels = false;
        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, EDGE);
        visuals.extreme_bg_color = WELL;
        visuals.weak_text_color = Some(DIM);
        visuals.selection.bg_fill = INK;
        visuals.selection.stroke = Stroke::new(1.0, DARK_INK);
        let widgets = &mut visuals.widgets;
        for (widget, fill, edge) in [
            (&mut widgets.noninteractive, PANEL, LINE),
            (&mut widgets.inactive, BUTTON, LIGHTER),
            (&mut widgets.hovered, LIGHTER, DIM),
            (&mut widgets.active, LINE, INK),
            (&mut widgets.open, LINE, EDGE),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, edge);
            widget.fg_stroke = Stroke::new(1.0, INK);
            widget.corner_radius = CornerRadius::same(RADIUS);
            widget.expansion = 0.0;
        }
    });
}

/// Inter, and after it the fonts of egui for what it does not have.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let others = fonts.families[&FontFamily::Proportional].clone();
    let files: [(&str, &'static [u8]); 2] = [
        ("Inter", include_bytes!("../fonts/Inter-Regular.ttf")),
        ("Inter bold", include_bytes!("../fonts/Inter-SemiBold.ttf")),
    ];
    for ((name, bytes), family) in files
        .into_iter()
        .zip([FontFamily::Proportional, FontFamily::Name("bold".into())])
    {
        let data = Arc::new(FontData::from_static(bytes));
        fonts.font_data.insert(name.into(), data);
        let mut names = vec![name.to_owned()];
        names.extend(others.iter().cloned());
        fonts.families.insert(family, names);
    }
    fonts
}

/// Everything shown inside takes the colour of a deck when it is on.
pub fn colour_as(ui: &mut egui::Ui, deck: DeckId) {
    ui.visuals_mut().selection.bg_fill = deck_colour(deck);
}

/// A button drawn by us, with an icon, a word or both.
pub struct Button<'a> {
    /// Unique, for tests and screen readers. Shown under the mouse.
    pub name: String,
    /// What it does, after its name.
    pub hint: &'a str,
    /// The key that does the same, if there is one.
    pub key: String,
    pub icon: Option<Icon>,
    pub text: &'a str,
    pub selected: bool,
    pub enabled: bool,
    /// At least this large.
    pub size: Vec2,
    /// Beside the text.
    pub padding: f32,
    /// It does something for as long as it is pressed.
    pub hold: bool,
}

impl Default for Button<'_> {
    fn default() -> Self {
        Self {
            name: String::new(),
            hint: "",
            key: String::new(),
            icon: None,
            text: "",
            selected: false,
            enabled: true,
            size: vec2(28.0, 26.0),
            padding: PADDING,
            hold: false,
        }
    }
}

impl Button<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        let font = TextStyle::Button.resolve(ui.style());
        let galley = (!self.text.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(self.text.into(), font, Color32::PLACEHOLDER)
        });
        let text_width = galley.as_ref().map_or(0.0, |galley| galley.size().x);
        let mut content = text_width;
        if self.icon.is_some() {
            content += ICON_SIZE;
            if galley.is_some() {
                content += ICON_SPACE;
            }
        }
        let padding = if galley.is_some() {
            2.0 * self.padding
        } else {
            0.0
        };
        let size = self.size.max(vec2(content + padding, 0.0));
        let response = self.allocate(ui, size);
        let (fill, edge, ink) = colours(ui, &response, self.selected);
        let rect = response.rect;
        let inside = egui::StrokeKind::Inside;
        ui.painter().rect(rect, RADIUS, fill, edge, inside);
        let mut x = rect.center().x - content / 2.0;
        if let Some(icon) = self.icon {
            let centre = pos2(x + ICON_SIZE / 2.0, rect.center().y);
            icons::paint(ui.painter(), icon, centre, ICON_SIZE, ink);
            x += ICON_SIZE + ICON_SPACE;
        }
        if let Some(galley) = galley {
            let corner = pos2(x, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(corner, galley, ink);
        }
        self.name_it(response)
    }

    /// The same, but round, with a ring of a colour that fills it when it is on.
    pub fn show_round(self, ui: &mut egui::Ui, ring: Color32) -> egui::Response {
        let response = self.allocate(ui, self.size);
        let (fill, _, ink) = colours(ui, &response, self.selected);
        let ring = match response.enabled() {
            true => ring,
            false => mixed(ring, PANEL, 0.6),
        };
        let (fill, ink) = match self.selected {
            true => (ring, ink),
            false => (fill, ring),
        };
        let radius = self.size.x / 2.0 - 1.5;
        let ring = Stroke::new(3.0, ring);
        let centre = response.rect.center();
        ui.painter().circle(centre, radius, fill, ring);
        if let Some(icon) = self.icon {
            icons::paint(ui.painter(), icon, centre, self.size.x * 0.44, ink);
        }
        self.name_it(response)
    }

    fn allocate(&self, ui: &mut egui::Ui, size: Vec2) -> egui::Response {
        let sense = if self.hold {
            // A click alone would end by itself after 0.8 seconds.
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let response = ui.add_enabled_ui(self.enabled, |ui| ui.allocate_response(size, sense));
        response.inner
    }

    fn name_it(&self, response: egui::Response) -> egui::Response {
        let enabled = response.enabled();
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, enabled, self.selected, &self.name));
        // Never only the name, or it could not be told from the button itself.
        let mut hint = format!("{}: {}", self.name, self.hint);
        if !self.key.is_empty() {
            hint += &format!(" [{}]", self.key);
        }
        response.on_hover_text(&hint).on_disabled_hover_text(&hint)
    }
}

/// Of the inside of a button, of its edge, and of what is on it. A button that cannot be pressed
/// fades.
fn colours(ui: &egui::Ui, response: &egui::Response, selected: bool) -> (Color32, Stroke, Color32) {
    let visuals = ui.style().interact_selectable(response, selected);
    let fade = |colour: Color32| {
        if response.enabled() {
            colour
        } else {
            mixed(colour, PANEL, 0.6)
        }
    };
    let edge = Stroke::new(1.0, fade(visuals.bg_stroke.color));
    let ink = fade(visuals.fg_stroke.color);
    (fade(visuals.weak_bg_fill), edge, ink)
}

/// A colour on the way to another one, from 0 to 1.
pub fn mixed(from: Color32, to: Color32, part: f32) -> Color32 {
    from.lerp_to_gamma(to, part)
}

/// Something drawn by hand, that says what it is to tests and screen readers.
pub fn say(
    ui: &egui::Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    text: &str,
) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    response
}

/// Stars from the left of a place, as many as a rating.
pub fn stars(painter: &Painter, rect: Rect, count: u8, size: f32, colour: Color32) {
    for star in 0..count {
        let centre = rect.left_center() + vec2((f32::from(star) + 0.5) * size, 0.0);
        icons::paint(painter, Icon::Star, centre, size, colour);
    }
}

/// A cover, or a disc for the tracks that have none.
pub fn cover(painter: &Painter, rect: Rect, cover: Option<egui::TextureId>, colour: Color32) {
    let Some(cover) = cover else {
        painter.rect_filled(rect, RADIUS, mixed(PANEL, colour, 0.25));
        return icons::paint(
            painter,
            Icon::Disc,
            rect.center(),
            rect.width() / 2.0,
            colour,
        );
    };
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let shape = egui::epaint::RectShape::filled(rect, RADIUS, Color32::WHITE);
    painter.add(shape.with_texture(cover, whole));
}

/// A field to write in, with a light edge while it is used.
pub fn field(ui: &mut egui::Ui, field: egui::TextEdit) -> egui::Response {
    let shown = ui.scope(|ui| {
        let selection = &mut ui.visuals_mut().selection;
        selection.bg_fill = EDGE;
        selection.stroke = Stroke::new(1.0, INK);
        ui.add(field)
    });
    shown.inner
}

/// The name of a group of controls, or something to know about them, between two lines.
pub fn caption(ui: &mut egui::Ui, width: f32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 15.0), Sense::hover());
    let centre = Align2::CENTER_CENTER;
    let painter = ui.painter();
    let written = painter.text(rect.center(), centre, text, bold(11.0), DIM);
    let stroke = Stroke::new(1.0, EDGE);
    for ends in [
        rect.left()..=written.left() - 8.0,
        written.right() + 8.0..=rect.right(),
    ] {
        if !ends.is_empty() {
            painter.hline(ends, rect.center().y, stroke);
        }
    }
    say(ui, written, text, text);
}

/// A square with the letter of a deck.
pub fn badge(painter: &Painter, rect: Rect, deck: DeckId) {
    painter.rect_filled(rect, RADIUS, deck_colour(deck));
    let font = bold(rect.size().min_elem() * 0.65 + 1.0);
    let letter = format!("{deck:?}");
    let centre = Align2::CENTER_CENTER;
    painter.text(rect.center(), centre, letter, font, DARK_INK);
}

/// Large figures that end at a point. Every digit takes the same room, so that they stay still
/// while they change. Returns where they begin.
pub fn figures(painter: &Painter, end: Pos2, text: &str, size: f32, colour: Color32) -> f32 {
    let font = bold(size);
    let glyph = |text: String| painter.layout_no_wrap(text, font.clone(), colour);
    let digit = glyph("0".into()).size().x;
    let mut right = end.x;
    for letter in text.chars().rev() {
        let galley = glyph(letter.into());
        let width = if letter.is_ascii_digit() {
            digit
        } else {
            galley.size().x
        };
        let left = right - (width + galley.size().x) / 2.0;
        painter.galley(pos2(left, end.y - galley.size().y), galley, colour);
        right -= width;
    }
    right
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the guidelines for accessibility measure it.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |colour: Color32| {
            let [red, green, blue, _] = egui::Rgba::from(colour).to_array();
            0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_can_be_read() {
        for background in [PANEL, WELL, BUTTON] {
            assert!(contrast(INK, background) > 7.0);
            assert!(contrast(DIM, background) > 4.5);
        }
        for deck in DECKS {
            assert!(contrast(DARK_INK, deck) > 4.5, "on {deck:?}");
            assert!(contrast(deck, PANEL) > 4.5, "{deck:?}");
        }
    }
}
