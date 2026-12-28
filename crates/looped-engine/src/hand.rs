//! A hand on the platter: the track follows it as a record would.

/// How closely the track follows the hand, for each second: more is quicker, but every step of
/// the wheel starts to be heard.
const GRIP: f64 = 50.0;
/// Movements arrive in groups, one for each block of sound: each is spread over this time, in
/// seconds.
const SPREAD: f64 = 0.01;
/// Slower than this, compared to the original speed, the sound fades: still, it is silent.
const FADING: f64 = 0.1;
/// A wheel that is let go carries the track along if it is faster than the track by this much,
/// or if it goes backwards faster than this.
const SPINNING: f64 = 0.3;
/// The console can lose a hand for a moment while the wheel is moving, in seconds.
const LOST: f64 = 0.08;

/// How loud the track is at a speed.
pub fn loudness(speed: f64) -> f32 {
    (speed.abs() / FADING).min(1.0) as f32
}

/// Positions are in frames of the track, times in frames of the device.
pub struct Hand {
    held: bool,
    /// Since it was let go.
    released: f64,
    /// Where the wheel is.
    target: f64,
    /// What is still to be added to it, and in how many frames.
    coming: f64,
    left: u32,
    /// The speed the wheel seems to have.
    velocity: f64,
    /// Of the track, in the last frame.
    speed: f64,
    /// The part of it that makes up for the distance from the wheel: turning back, the speed
    /// alone is zero for an instant.
    correction: f64,
    device_rate: f64,
}

impl Hand {
    /// On a track at a position, going at a speed. It brakes without ever going back.
    pub fn new(position: f64, speed: f64, device_rate: f64) -> Self {
        Self {
            held: true,
            released: 0.0,
            target: position + speed * device_rate / GRIP,
            coming: 0.0,
            left: 0,
            velocity: -speed,
            speed,
            correction: 0.0,
            device_rate,
        }
    }

    pub fn hold(&mut self, held: bool) {
        self.held = held;
        self.released = 0.0;
    }

    /// The wheel was turned.
    pub fn turn(&mut self, frames: f64) {
        if frames != 0.0 {
            self.coming += frames;
            self.left = (SPREAD * self.device_rate) as u32;
        }
    }

    /// The track has been moved under the hand.
    pub fn shift(&mut self, frames: f64) {
        self.target += frames;
    }

    /// How far a track goes in this frame, from a position, without leaving it.
    pub fn next(&mut self, position: f64, length: f64) -> f64 {
        if self.left > 0 {
            let step = self.coming / f64::from(self.left);
            self.coming -= step;
            self.left -= 1;
            // Beyond the ends the wheel slips: the track comes back as soon as the hand does.
            self.target = (self.target + step).clamp(0.0, length);
        }
        self.released += 1.0;
        let grip = GRIP / self.device_rate;
        let away = self.target - position;
        self.correction = 2.0 * grip * away;
        self.speed = self.velocity + self.correction;
        self.velocity += grip * grip * away;
        if self.left == 0 && away.abs() < 1e-4 && self.speed.abs() < 1e-4 {
            // Close enough to call it still.
            (self.speed, self.velocity) = (0.0, 0.0);
        }
        let next = position + self.speed;
        if !(0.0..=length).contains(&next) {
            self.speed = next.clamp(0.0, length) - position;
            self.velocity = 0.0;
            self.target = next.clamp(0.0, length);
        }
        self.speed
    }

    /// Whether the track can go on by itself, at a speed, or at 0 stay paused.
    pub fn is_gone(&self, speed: f64, original: f64) -> bool {
        if self.held {
            return false;
        }
        let is_slower = |limit: f64| {
            let limit = limit * original;
            self.left == 0 && self.speed.abs() < limit && self.correction.abs() < limit
        };
        if speed == 0.0 {
            // It goes as far as the wheel does.
            return is_slower(1e-4);
        }
        let is_still = is_slower(FADING);
        let is_lost = self.released < LOST * self.device_rate;
        let is_spinning =
            self.speed > speed + SPINNING * original || self.speed < -SPINNING * original;
        is_still || !(is_lost || is_spinning)
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }
}
