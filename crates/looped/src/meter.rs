//! Level meter: rises at once, falls slowly enough to be read.

use eframe::egui::{
    self, Color32, Rect, Sense, WidgetInfo, accesskit::Role, epaint::Mesh, pos2, vec2,
};

use crate::style::{GREEN, RED, WELL, YELLOW};

/// Bottom of the scale.
const FLOOR_DB: f32 = -60.0;
/// Where 0 dB is on the bar, from 0 to 1: what is above it is too loud.
const ZERO: f32 = 0.8;
/// The bar moves by its whole length in this many dB. Music lives in the last 15 below zero, and
/// has to move there enough to be seen.
const DB_PER_BAR: f32 = 30.0;
/// Below here the scale is closer, down to the floor.
const KNEE_DB: f32 = -20.0;
/// From here up the level is high, but still fine.
const HIGH_DB: f32 = -3.0;
const FALL_DB_PER_SECOND: f32 = 40.0;
/// From the beginning of a segment to that of the next one, and the part that is lit.
const SEGMENT: f32 = 6.0;
const LIT: f32 = 4.0;

/// How a meter lies in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Right,
}

pub struct Meter {
    name: &'static str,
    db: f32,
}

impl Meter {
    pub fn new(name: &'static str) -> Self {
        Self { name, db: FLOOR_DB }
    }

    /// `level` is the highest since the last update, `elapsed` the seconds since then.
    pub fn update(&mut self, level: f32, elapsed: f32) {
        let fallen = self.db - FALL_DB_PER_SECOND * elapsed;
        self.db = (20.0 * level.log10()).max(fallen).max(FLOOR_DB);
    }

    pub fn is_active(&self) -> bool {
        self.db > FLOOR_DB
    }

    /// Part of the bar to fill, from 0 to 1.
    pub fn filled(&self) -> f32 {
        along(self.db)
    }

    fn reading(&self) -> String {
        if self.is_active() {
            format!("{:.0} dB", self.db)
        } else {
            "silent".into()
        }
    }

    /// A row of segments, lit by the level. The last one is also lit by `limiting`.
    pub fn show(&self, ui: &mut egui::Ui, size: egui::Vec2, way: Way, limiting: bool) {
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let (length, across) = match way {
            Way::Up => (rect.height(), rect.width()),
            Way::Right => (rect.width(), rect.height()),
        };
        let count = (length / SEGMENT) as usize;
        let mut mesh = Mesh::default();
        for index in 0..count {
            let start = index as f32 * SEGMENT;
            let segment = match way {
                Way::Up => {
                    let corner = pos2(rect.left(), rect.bottom() - start - LIT);
                    Rect::from_min_size(corner, vec2(across, LIT))
                }
                Way::Right => {
                    let corner = pos2(rect.left() + start, rect.top());
                    Rect::from_min_size(corner, vec2(LIT, across))
                }
            };
            let colour = self.colour(index, count, limiting);
            mesh.add_colored_rect(segment, colour.unwrap_or(WELL));
        }
        ui.painter().add(mesh);
        response.widget_info(|| WidgetInfo {
            label: Some(self.name.into()),
            current_text_value: Some(self.reading()),
            ..WidgetInfo::new(Role::Meter)
        });
        response.on_hover_text(format!("{}: {}", self.name, self.reading()));
    }

    /// Of a segment, if it is lit.
    fn colour(&self, index: usize, count: usize, limiting: bool) -> Option<Color32> {
        if limiting && index == count - 1 {
            return Some(RED);
        }
        let part = (index as f32 + 0.5) / count as f32;
        let colour = match part {
            _ if part < along(HIGH_DB) => GREEN,
            _ if part < ZERO => YELLOW,
            _ => RED,
        };
        (part < self.filled()).then_some(colour)
    }
}

/// Where a level is on the bar, from 0 to 1.
fn along(db: f32) -> f32 {
    let linear = |db: f32| ZERO + db / DB_PER_BAR;
    let along = if db > KNEE_DB {
        linear(db)
    } else {
        linear(KNEE_DB) * (db - FLOOR_DB) / (KNEE_DB - FLOOR_DB)
    };
    along.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rises_at_once_and_falls_slowly() {
        let mut meter = Meter::new("Level");
        assert_eq!(meter.reading(), "silent");
        meter.update(1.0, 0.016);
        assert_eq!(meter.reading(), "0 dB");
        meter.update(0.0, 0.5);
        assert_eq!(meter.reading(), "-20 dB");
        meter.update(0.5, 0.016);
        assert_eq!(meter.reading(), "-6 dB");
        meter.update(0.0, 2.0);
        assert!(!meter.is_active());
    }

    #[test]
    fn music_moves_in_the_middle_of_the_bar() {
        assert_eq!(along(FLOOR_DB), 0.0);
        assert_eq!(along(0.0), ZERO);
        assert_eq!((along(6.0), along(20.0)), (1.0, 1.0));
        // The peaks of 44 tracks of a real library: median, and the range they are in for 80%
        // of the time.
        let [low, middle, high] = [-10.6, -5.7, -1.1].map(along);
        assert!((0.55..0.65).contains(&middle), "{middle}");
        assert!(high - low > 0.3 && high < ZERO, "{low} to {high}");
        // Without steps.
        assert!((along(KNEE_DB - 0.01) - along(KNEE_DB + 0.01)).abs() < 0.001);
    }

    #[test]
    fn colours_follow_the_level() {
        let mut meter = Meter::new("Level");
        let lit = |meter: &Meter, limiting: bool| {
            let lit = (0..40).filter_map(|index| meter.colour(index, 40, limiting));
            [GREEN, YELLOW, RED].map(|colour| lit.clone().filter(|lit| *lit == colour).count())
        };
        assert_eq!(lit(&meter, false), [0, 0, 0]);
        assert_eq!(lit(&meter, true), [0, 0, 1]);
        for (db, expected) in [
            (-6.1, [24, 0, 0]),
            (-0.1, [28, 4, 0]),
            (3.1, [28, 4, 4]),
            (12.0, [28, 4, 8]),
        ] {
            meter.update(10.0_f32.powf(db / 20.0), 1.0);
            assert_eq!(lit(&meter, false), expected, "at {db} dB");
        }
    }
}
