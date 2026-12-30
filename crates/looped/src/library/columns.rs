//! The columns of the list: which ones are shown, how wide they are, and which ones give way
//! when there is no room. See `docs/features/library-at-a-glance.md`.

use std::ops::RangeInclusive;

use eframe::egui::Rangef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Column {
    Cover,
    Title,
    Artist,
    Album,
    Genre,
    Bpm,
    Key,
    Length,
    Year,
    Comment,
    Added,
    Wave,
    Rating,
    Plays,
    LastPlayed,
}

/// The title takes what the others leave, and never less than this if some can give way.
const TITLE: f32 = 170.0;
const WIDTHS: RangeInclusive<f32> = 56.0..=500.0;
/// Between a column and the next one.
pub const GAP: f32 = 6.0;
/// It is a square as high as the rows allow.
const COVER: f32 = 32.0;

impl Column {
    /// From left to right.
    pub const ALL: [Self; 15] = [
        Self::Cover,
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Genre,
        Self::Wave,
        Self::Bpm,
        Self::Key,
        Self::Length,
        Self::Rating,
        Self::Year,
        Self::Comment,
        Self::Plays,
        Self::LastPlayed,
        Self::Added,
    ];
    /// The ones that matter least first.
    const GIVE_WAY: [Self; 11] = [
        Self::Comment,
        Self::Added,
        Self::LastPlayed,
        Self::Plays,
        Self::Year,
        Self::Album,
        Self::Genre,
        Self::Rating,
        Self::Length,
        Self::Wave,
        Self::Artist,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cover => "Cover",
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::Genre => "Genre",
            Self::Bpm => "BPM",
            Self::Key => "Key",
            Self::Length => "Length",
            Self::Year => "Year",
            Self::Comment => "Comment",
            Self::Added => "Added",
            Self::Wave => "Wave",
            Self::Rating => "Rating",
            Self::Plays => "Plays",
            Self::LastPlayed => "Last played",
        }
    }

    pub fn is_always_shown(self) -> bool {
        matches!(self, Self::Title | Self::Bpm | Self::Key)
    }

    /// The others are pictures.
    pub fn is_text(self) -> bool {
        !matches!(self, Self::Cover | Self::Wave)
    }

    fn usual_width(self) -> f32 {
        match self {
            Self::Cover => COVER,
            Self::Title => TITLE,
            Self::Wave => 84.0,
            Self::Artist | Self::Album => 120.0,
            Self::Comment => 180.0,
            Self::Genre => 90.0,
            Self::Added | Self::LastPlayed => 92.0,
            Self::Rating => 60.0,
            Self::Bpm | Self::Key | Self::Length | Self::Plays => 58.0,
            Self::Year => 56.0,
        }
    }
}

/// What the user has chosen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Columns {
    /// Besides those that are always there.
    shown: Vec<Column>,
    /// Of those that are not as wide as usual.
    widths: Vec<(Column, f32)>,
}

impl Default for Columns {
    fn default() -> Self {
        Self {
            shown: vec![
                Column::Cover,
                Column::Artist,
                Column::Genre,
                Column::Wave,
                Column::Length,
                Column::Rating,
            ],
            widths: Vec::new(),
        }
    }
}

impl Columns {
    /// Whatever is written in the file, every column can be seen and used.
    pub fn within_limits(mut self) -> Self {
        self.widths.retain(|(_, width)| width.is_finite());
        for (_, width) in &mut self.widths {
            *width = width.clamp(*WIDTHS.start(), *WIDTHS.end());
        }
        self
    }

    pub fn is_shown(&self, column: Column) -> bool {
        column.is_always_shown() || self.shown.contains(&column)
    }

    pub fn show(&mut self, column: Column, shown: bool) {
        self.shown.retain(|other| *other != column);
        if shown {
            self.shown.push(column);
        }
    }

    fn width(&self, column: Column) -> f32 {
        let own = self.widths.iter().find(|(other, _)| *other == column);
        own.map_or(column.usual_width(), |(_, width)| *width)
    }

    /// `room` is that of all the columns. The title has to keep some.
    pub fn widen(&mut self, column: Column, by: f32, room: f32) {
        let layout = self.layout(room);
        let title = layout.iter().find(|(column, _)| *column == Column::Title);
        let title = title.map_or(0.0, |(_, place)| place.span());
        let width = self.width(column);
        let by = by.min((title - TITLE).max(0.0));
        let width = (width + by).clamp(*WIDTHS.start(), *WIDTHS.end());
        self.widths.retain(|(other, _)| *other != column);
        self.widths.push((column, width));
    }

    /// The columns there is room for, from left to right, and where each one is.
    pub fn layout(&self, room: f32) -> Vec<(Column, Rangef)> {
        let mut shown = Column::ALL.to_vec();
        shown.retain(|column| self.is_shown(*column));
        let others = |shown: &[Column]| -> f32 {
            let others = shown.iter().filter(|column| **column != Column::Title);
            others.map(|column| self.width(*column)).sum()
        };
        for column in Column::GIVE_WAY {
            if others(&shown) + TITLE <= room {
                break;
            }
            shown.retain(|other| *other != column);
        }
        let title = (room - others(&shown)).max(*WIDTHS.start());
        let mut left = 0.0;
        let place = |column| {
            let width = match column {
                Column::Title => title,
                _ => self.width(column),
            };
            let place = Rangef::new(left, left + width);
            left += width;
            (column, place)
        };
        shown.into_iter().map(place).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(columns: &Columns, room: f32) -> Vec<Column> {
        let layout = columns.layout(room).into_iter();
        layout.map(|(column, _)| column).collect()
    }

    #[test]
    fn the_least_important_give_way_first() {
        let mut columns = Columns::default();
        for column in Column::ALL {
            columns.show(column, true);
        }
        assert_eq!(names(&columns, 2_000.0), Column::ALL);
        let mut before = Column::ALL.len();
        for room in (0..2_000).rev().map(|room| room as f32) {
            let layout = columns.layout(room);
            assert!(layout.len() <= before);
            before = layout.len();
            // One after the other, up to the end of the room.
            for pair in layout.windows(2) {
                assert_eq!(pair[0].1.max, pair[1].1.min);
            }
            if room >= 318.0 {
                assert!((layout.last().unwrap().1.max - room).abs() < 0.01);
                assert!(layout[1].1.span() >= TITLE - 0.01);
            }
        }
        let last = [Column::Cover, Column::Title, Column::Bpm, Column::Key];
        assert_eq!(names(&columns, 0.0), last);
    }

    #[test]
    fn a_column_is_widened_as_long_as_the_title_can_be_read() {
        let mut columns = Columns::default();
        let width = |columns: &Columns| columns.width(Column::Genre);
        columns.widen(Column::Genre, 40.0, 850.0);
        assert_eq!(width(&columns), 130.0);
        columns.widen(Column::Genre, 5_000.0, 850.0);
        assert_eq!(columns.layout(850.0)[1].1.span(), TITLE);
        columns.widen(Column::Genre, -5_000.0, 850.0);
        assert_eq!(width(&columns), *WIDTHS.start());
    }

    #[test]
    fn nonsense_in_the_file_is_corrected() {
        let columns = Columns {
            widths: vec![(Column::Year, f32::NAN), (Column::Genre, 1e9)],
            ..Default::default()
        };
        let columns = columns.within_limits();
        assert_eq!(columns.widths, [(Column::Genre, *WIDTHS.end())]);
    }
}
