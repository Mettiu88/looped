//! A hand on the platter: the track follows it as a record would.

/// How closely the track follows the hand, for each second: more is quicker, but every step of
/// the wheel starts to be heard.
const GRIP: f64 = 50.0;
/// Movements of the console arrive in groups, one for each block of sound: each is spread over
/// this time, in seconds.
const SPREAD: f64 = 0.01;
/// Movements of the mouse come once for each redraw of the window, and say how long they took.
/// Each is played at its own speed, this much later: enough for the next one to be there in
/// time, although commands only arrive between two blocks of sound. In seconds.
const MARGIN: f64 = 0.012;
/// Beyond this delay they are hurried, in seconds.
const LATEST: f64 = 0.06;
/// Movements of the mouse that can wait. There are rarely more than two.
const WAITING: usize = 8;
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

/// Movements still to be made: how far, and in how many frames.
#[derive(Default)]
struct Movements {
    all: [(f64, f64); WAITING],
    count: usize,
    /// Frames before the first one begins.
    wait: f64,
}

impl Movements {
    fn push(&mut self, distance: f64, frames: f64, margin: f64) {
        if self.count == 0 {
            if distance == 0.0 {
                return;
            }
            self.wait = margin;
        }
        if self.count == WAITING {
            let last = &mut self.all[WAITING - 1];
            *last = (last.0 + distance, last.1 + frames);
        } else {
            self.all[self.count] = (distance, frames.max(1.0));
            self.count += 1;
        }
    }

    /// How far to go in this frame.
    fn next(&mut self, latest: f64) -> f64 {
        if self.wait > 0.0 {
            self.wait -= 1.0;
            return 0.0;
        }
        let late: f64 = self.all[..self.count].iter().map(|each| each.1).sum();
        let mut time = (late / latest).max(1.0);
        let mut gone = 0.0;
        while self.count > 0 && time > 0.0 {
            let (distance, frames) = self.all[0];
            if frames > time {
                let step = distance * time / frames;
                self.all[0] = (distance - step, frames - time);
                return gone + step;
            }
            gone += distance;
            time -= frames;
            self.all.copy_within(1..self.count, 0);
            self.count -= 1;
        }
        gone
    }

    fn is_still(&self) -> bool {
        self.all[..self.count].iter().all(|each| each.0 == 0.0)
    }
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
    /// The same, for the mouse.
    movements: Movements,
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
            movements: Movements::default(),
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

    /// The mouse has moved the track, or held it still, in some seconds.
    pub fn drag(&mut self, frames: f64, seconds: f64) {
        let time = seconds * self.device_rate;
        self.movements.push(frames, time, MARGIN * self.device_rate);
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
        let step = self.movements.next(LATEST * self.device_rate);
        if step != 0.0 {
            self.target = (self.target + step).clamp(0.0, length);
        }
        self.released += 1.0;
        let grip = GRIP / self.device_rate;
        let away = self.target - position;
        self.correction = 2.0 * grip * away;
        self.speed = self.velocity + self.correction;
        self.velocity += grip * grip * away;
        if self.is_still() && away.abs() < 1e-4 && self.speed.abs() < 1e-4 {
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
            self.is_still() && self.speed.abs() < limit && self.correction.abs() < limit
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

    /// Whether every movement has been made.
    fn is_still(&self) -> bool {
        self.left == 0 && self.movements.is_still()
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;
    const LENGTH: f64 = 60.0 * RATE;

    /// Moves at the original speed with the mouse, which is read some times per second, and
    /// blocks of 10 ms. Returns the speeds once they are steady, and how late the track is.
    fn dragged(per_second: f64) -> (Vec<f64>, f64) {
        let mut hand = Hand::new(0.0, 0.0, RATE);
        let (mut position, mut read, mut speeds) = (0.0, 0.0, Vec::new());
        for frame in 0..RATE as usize {
            if frame % 441 == 0 {
                while (read + 1.0) / per_second <= frame as f64 / RATE {
                    read += 1.0;
                    hand.drag(RATE / per_second, 1.0 / per_second);
                }
            }
            position += hand.next(position, LENGTH);
            speeds.push(hand.speed());
        }
        (speeds.split_off(RATE as usize / 4), 1.0 - position / RATE)
    }

    #[test]
    fn a_steady_mouse_has_a_steady_speed() {
        for per_second in [60.0, 75.0, 144.0, 240.0] {
            let (speeds, late) = dragged(per_second);
            let is_steady = speeds.iter().all(|speed| (speed - 1.0).abs() < 0.005);
            assert!(is_steady, "at {per_second} per second");
            assert!(late < 0.045, "{late} at {per_second} per second");
        }
    }

    #[test]
    fn no_movement_of_the_mouse_is_lost() {
        let mut hand = Hand::new(RATE, 0.0, RATE);
        let mut position = RATE;
        // Many together, as after the window was stuck.
        for _ in 0..50 {
            hand.drag(100.0, 0.016);
        }
        for _ in 0..RATE as usize * 2 {
            position += hand.next(position, LENGTH);
        }
        assert!((position - RATE - 5_000.0).abs() < 0.01, "{position}");
        assert_eq!(hand.speed(), 0.0);
    }
}
