use crate::filter::{Equaliser, Sweep};
use crate::ramp::Ramp;

/// What the sound of a deck goes through before the crossfader.
pub struct Channel {
    pub gain: Ramp,
    pub equaliser: Equaliser,
    pub filter: Sweep,
    pub volume: Ramp,
}

impl Channel {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            gain: Ramp::new(1.0, 4.0, sample_rate),
            equaliser: Equaliser::new(sample_rate),
            filter: Sweep::new(sample_rate),
            volume: Ramp::new(1.0, 1.0, sample_rate),
        }
    }

    /// The frame before and after the volume.
    pub fn next(&mut self, frame: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        if frame == [0.0; 2] {
            self.equaliser.settle();
            self.filter.settle();
        }
        let gain = f64::from(self.gain.next());
        let equalised = self.equaliser.next(frame.map(|s| f64::from(s) * gain));
        let before = self.filter.next(equalised).map(|sample| sample as f32);
        let volume = self.volume.next();
        (before, before.map(|sample| sample * volume))
    }
}
