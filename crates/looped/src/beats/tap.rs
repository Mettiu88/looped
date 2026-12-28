//! Tempo given by hand, by pressing a button on every beat.

use super::{BPM, Grid};

/// How many are needed to know the tempo.
const ENOUGH: usize = 4;
/// After this many seconds without one, they start again.
const PAUSE: f64 = 2.0;

/// Where the track was at each press, in seconds.
#[derive(Default)]
pub struct Taps {
    positions: Vec<f64>,
}

impl Taps {
    /// The button was pressed at a point of the track. Returns the tempo, once it is known,
    /// with the first beat of a bar on the first press.
    pub fn add(&mut self, position: f64) -> Option<Grid> {
        let since_last = self.positions.last().map(|last| position - last);
        // The track may also have jumped somewhere else.
        if since_last.is_some_and(|seconds| !(0.0..PAUSE).contains(&seconds)) {
            self.positions.clear();
        }
        self.positions.push(position);
        if self.positions.len() < ENOUGH {
            return None;
        }
        // The line closest to all the presses: one a bit early or late matters less.
        let count = self.positions.len() as f64;
        let middle = (count - 1.0) / 2.0;
        let average = self.positions.iter().sum::<f64>() / count;
        let (mut along, mut across) = (0.0, 0.0);
        for (index, position) in self.positions.iter().enumerate() {
            let index = index as f64 - middle;
            along += index * (position - average);
            across += index * index;
        }
        let beat = along / across;
        // Nobody presses more precisely than this.
        let bpm = (600.0 / beat).round() / 10.0;
        BPM.contains(&bpm).then_some(Grid {
            bpm,
            first_beat: average - middle * beat,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uneven_taps_give_their_average_tempo() {
        let mut taps = Taps::default();
        let mut grid = None;
        for (index, error) in [0.01, -0.012, 0.004, 0.0, -0.008, 0.01, -0.006, 0.002]
            .into_iter()
            .enumerate()
        {
            grid = taps.add(10.0 + index as f64 * 0.5 + error);
            assert_eq!(grid.is_some(), index >= 3);
        }
        let grid = grid.unwrap();
        assert!((grid.bpm - 120.0).abs() < 1.0, "{grid:?}");
        assert!((grid.first_beat - 10.0).abs() < 0.01, "{grid:?}");
    }

    #[test]
    fn a_pause_or_a_jump_starts_again() {
        for later in [5.0, 0.2] {
            let mut taps = Taps::default();
            for position in [1.0, 1.5, 2.0] {
                assert_eq!(taps.add(position), None);
            }
            for position in [0.0, 0.6, 1.2] {
                assert_eq!(taps.add(later + position), None);
            }
            assert_eq!(taps.add(later + 1.8).unwrap().bpm, 100.0);
        }
    }

    #[test]
    fn pressing_without_moving_gives_nothing() {
        let mut taps = Taps::default();
        assert!((0..10).all(|_| taps.add(3.0).is_none()));
    }
}
