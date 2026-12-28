use std::fmt;

/// A decoded track: stereo frames, all in memory.
pub struct Track {
    frames: Vec<[f32; 2]>,
    sample_rate: u32,
}

impl Track {
    pub fn new(frames: Vec<[f32; 2]>, sample_rate: u32) -> Self {
        assert!(sample_rate > 0, "a track needs a sample rate");
        Self {
            frames,
            sample_rate,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn seconds(&self) -> f64 {
        self.len() / f64::from(self.sample_rate)
    }

    /// Length in frames.
    pub(crate) fn len(&self) -> f64 {
        self.frames.len() as f64
    }

    pub fn frames(&self) -> &[[f32; 2]] {
        &self.frames
    }
}

/// Without the samples, which would be millions.
impl fmt::Debug for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Track({:.3} s, {} Hz)", self.seconds(), self.sample_rate)
    }
}
