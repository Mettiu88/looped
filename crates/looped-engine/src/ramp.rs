/// A value that moves gradually towards its target, to avoid clicks.
pub struct Ramp {
    value: f32,
    target: f32,
    step: f32,
}

/// Time to go from one end of the range to the other.
const SECONDS: f32 = 0.01;

impl Ramp {
    /// `range` is the distance between the two ends.
    pub fn new(value: f32, range: f32, sample_rate: f32) -> Self {
        Self {
            value,
            target: value,
            step: range / (SECONDS * sample_rate),
        }
    }

    pub fn set(&mut self, target: f32) {
        self.target = target;
    }

    /// Moves there at once. Only when nothing can be heard.
    pub fn reset(&mut self, value: f32) {
        self.value = value;
        self.target = value;
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    /// Whether it is on its way to zero, or there.
    pub fn is_closing(&self) -> bool {
        self.target == 0.0
    }

    /// Advances by one frame.
    pub fn next(&mut self) -> f32 {
        self.value += (self.target - self.value).clamp(-self.step, self.step);
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crosses_the_range_in_ten_milliseconds_and_stops_there() {
        let mut ramp = Ramp::new(-1.0, 2.0, 1_000.0);
        ramp.set(1.0);
        let values: Vec<f32> = (0..12).map(|_| ramp.next()).collect();
        assert!((values[4] - 0.0).abs() < 1e-5);
        assert!((values[9] - 1.0).abs() < 1e-5);
        assert_eq!(values[11], 1.0);
    }
}
