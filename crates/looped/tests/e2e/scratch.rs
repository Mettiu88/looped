//! Acceptance criteria in `docs/features/scratch.md`.

use crate::console::light;
use crate::files::{song_file, steps_file, tone_file};
use crate::support::{SAMPLE_RATE, TestApp, assert_no_clicks, peak};

const HZ: f32 = 1_000.0;
const PLAY: u8 = 0x00;
const CUE: u8 = 0x01;
const SCRATCH: u8 = 0x07;
pub const TOUCH: [u8; 3] = [0x90, 0x06, 0x7F];
pub const LET_GO: [u8; 3] = [0x90, 0x06, 0x00];
const SHIFT: [u8; 3] = [0x90, 0x20, 0x7F];
const NO_SHIFT: [u8; 3] = [0x80, 0x20, 0x00];
/// Of track, for each step of the wheel.
const STEP: f64 = 0.0018;

/// With the master at full and only deck A in the mix.
fn start(file: &std::path::Path) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load("A", file);
    app
}

/// Turns the wheel of deck A for some seconds, at a multiple of the original speed, as the
/// console does: a message every 3 ms, and blocks of 10 ms from the sound card. The window is
/// not updated. Returns what is heard and how far the wheel went.
pub fn turn(app: &mut TestApp, seconds: f64, speed: impl Fn(f64) -> f64) -> (Vec<f32>, f64) {
    let (mut heard, mut wheel, mut sent) = (Vec::new(), 0.0, 0.0);
    let mut next_block = 0.01;
    for message in 0..(seconds / 0.003).round() as usize {
        let time = message as f64 * 0.003;
        wheel += speed(time) * 0.003 / STEP;
        let steps = (wheel - sent) as i8;
        if steps != 0 {
            sent += f64::from(steps);
            app.send_from_console(&[&[0xB0, 0x06, steps as u8 & 0x7F]]);
        }
        if time + 0.003 >= next_block {
            next_block += 0.01;
            heard.extend(&app.listen_for(0.01)[0]);
        }
    }
    (heard, sent * STEP)
}

fn hold(app: &mut TestApp, seconds: f64) -> Vec<f32> {
    turn(app, seconds, |_| 0.0).0
}

fn position(app: &mut TestApp) -> f64 {
    app.update();
    app.knob("Position A")
}

/// The pitch, in Hz, from how often the sound crosses zero.
pub fn pitch(heard: &[f32]) -> f32 {
    let crossings = heard
        .windows(2)
        .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0));
    crossings.count() as f32 / 2.0 / heard.len() as f32 * SAMPLE_RATE as f32
}

/// SCT-1
#[test]
fn the_track_follows_the_hand() {
    let mut app = start(&tone_file(HZ));
    app.click("Play A");
    app.play_along(5.0);
    app.console(&[TOUCH]);
    // The filters of the mixer take a moment to empty.
    hold(&mut app, 0.6);
    assert_eq!(peak(&hold(&mut app, 0.3)), 0.0);
    let stopped = position(&mut app);
    hold(&mut app, 0.5);
    assert_eq!(position(&mut app), stopped);
    assert!(app.shows("Pause A"));

    for speed in [1.0, -1.0, 0.5, -2.0] {
        let before = position(&mut app);
        let (heard, distance) = turn(&mut app, 1.0, |_| speed);
        let steady = &heard[SAMPLE_RATE as usize / 4..];
        let expected = HZ * speed.abs() as f32;
        assert!((pitch(steady) / expected - 1.0).abs() < 0.01, "at {speed}");
        assert!(peak(steady) > 0.24);
        hold(&mut app, 0.4);
        let moved = position(&mut app) - before;
        assert!((moved - distance).abs() < 0.001, "{moved} and {distance}");
        assert!((distance - speed).abs() < 0.01);
    }
}

/// SCT-2
#[test]
fn the_wheel_does_not_drift() {
    let mut app = start(&tone_file(HZ));
    app.console(&[[0xB0, 0x06, 60]; 50]);
    let before = position(&mut app);
    app.console(&[TOUCH]);
    // Back and forth for ten seconds, quicker and quicker.
    let (_, distance) = turn(&mut app, 10.0, |time| 3.0 * (time * (2.0 + time)).sin());
    hold(&mut app, 0.5);
    let moved = position(&mut app) - before;
    assert!((moved - distance).abs() < 1e-5, "{moved} and {distance}");
    app.console(&[LET_GO]);
    hold(&mut app, 0.5);
    assert!((position(&mut app) - before - distance).abs() < 1e-5);
}

/// SCT-3
#[test]
fn a_paused_track_can_be_scratched() {
    let mut app = start(&steps_file());
    app.console(&[TOUCH]);
    let (heard, _) = turn(&mut app, 0.5, |_| 1.0);
    assert!(peak(&heard) > 0.2);
    app.console(&[LET_GO]);
    hold(&mut app, 0.3);
    let stopped = position(&mut app);
    assert!((0.4..0.6).contains(&stopped), "{stopped}");
    assert_eq!(peak(&app.listen_for(0.5)[0]), 0.0);
    assert_eq!(position(&mut app), stopped);
    assert!(app.shows("Play A"));
    // The edge still moves it in silence.
    let (heard, distance) = turn(&mut app, 0.3, |_| 1.0);
    assert_eq!(peak(&heard), 0.0);
    assert!((position(&mut app) - stopped - distance).abs() < 1e-6);
}

/// SCT-4
#[test]
fn scratching_makes_no_clicks() {
    // The faster the wheel, the steeper the tone may be.
    let fastest = 2.6;
    let mut app = start(&tone_file(400.0));
    app.click("Play A");
    app.play_along(3.0);
    for _ in 0..5 {
        let mut heard = app.listen_for(0.0733)[0].clone();
        app.console(&[TOUCH]);
        heard.extend(hold(&mut app, 0.1));
        heard.extend(turn(&mut app, 0.8, |time| 2.0 * (time * 20.0).sin()).0);
        heard.extend(hold(&mut app, 0.06));
        app.console(&[LET_GO]);
        heard.extend(&app.listen_for(0.3)[0]);
        assert_no_clicks(&heard, 400.0 * fastest, 0.25);
    }
    // Cued elsewhere, and paused, under the hand.
    app.console(&[TOUCH]);
    let mut heard = turn(&mut app, 0.3, |_| 1.0).0;
    app.console(&[[0x90, CUE, 0x7F], [0x80, CUE, 0x00]]);
    heard.extend(turn(&mut app, 0.3, |_| 1.0).0);
    app.console(&[LET_GO]);
    heard.extend(turn(&mut app, 0.3, |time| 1.0 - time * 4.0).0);
    assert_no_clicks(&heard, 400.0 * fastest, 0.25);
}

/// SCT-5
#[test]
fn the_track_goes_on_after_the_hand() {
    let mut app = start(&tone_file(HZ));
    // At +8%.
    app.console(&[[0xB0, 0x09, 127], [0xB0, 0x29, 127]]);
    app.click("Play A");
    app.play_along(6.0);
    app.console(&[TOUCH]);
    hold(&mut app, 0.2);
    let from = position(&mut app);
    app.console(&[LET_GO]);
    let heard = app.play_along(1.0);
    assert!((pitch(&heard[2_000..]) - 1_080.0).abs() < 5.0);
    // As it is now: updating would let the clock of the window go on without any sound.
    let gone = app.knob("Position A") - from;
    assert!((1.05..1.1).contains(&gone), "{gone}");

    // A backspin, as recorded from the console: a second to slow down.
    app.console(&[TOUCH]);
    turn(&mut app, 0.1, |_| -2.3);
    app.console(&[LET_GO]);
    let from = position(&mut app);
    let (heard, _) = turn(&mut app, 0.5, |time| -2.3 * (1.0 - time));
    assert!(position(&mut app) < from - 0.7);
    assert!(pitch(&heard[..4_410]) > 1_900.0);
    // The window sees the last steps as they come, not all at the end.
    for piece in 0..10 {
        let start = f64::from(piece) * 0.05;
        turn(&mut app, 0.05, |time| -2.3 * (0.5 - start - time));
        app.update();
    }
    // Then the wheel is only a wheel again.
    let heard = app.play_along(0.5);
    assert!((pitch(&heard) - 1_080.0).abs() < 10.0);

    // Lost for 60 ms during a slow turn.
    app.console(&[TOUCH]);
    turn(&mut app, 0.5, |_| 0.5);
    app.console(&[LET_GO]);
    let mut heard = turn(&mut app, 0.06, |_| 0.5).0;
    app.console(&[TOUCH]);
    heard.extend(turn(&mut app, 0.2, |_| 0.5).0);
    assert!((pitch(&heard) - 500.0).abs() < 15.0, "{}", pitch(&heard));
}

/// SCT-6
#[test]
fn the_deck_works_under_the_hand() {
    // The two ends.
    let mut app = start(&steps_file());
    app.click("Play A");
    app.play_along(0.5);
    app.console(&[TOUCH]);
    turn(&mut app, 0.5, |_| -3.0);
    assert_eq!(position(&mut app), 0.0);
    turn(&mut app, 0.5, |_| 1.0);
    hold(&mut app, 0.3);
    assert!((position(&mut app) - 0.5).abs() < 0.05);
    turn(&mut app, 1.0, |_| 5.0);
    assert_eq!(position(&mut app), 4.0);
    assert!(app.shows("Pause A"));
    app.console(&[LET_GO]);
    app.play_along(0.1);
    assert!(app.shows("Play A"));

    // Play decides what happens on release.
    let mut app = start(&tone_file(HZ));
    app.console(&[TOUCH]);
    hold(&mut app, 0.1);
    app.console(&[[0x90, PLAY, 0x7F], [0x80, PLAY, 0x00]]);
    assert!(app.shows("Pause A"));
    assert_eq!(peak(&hold(&mut app, 0.3)), 0.0);
    app.console(&[LET_GO]);
    app.play_along(1.0);
    assert!(position(&mut app) > 0.9);
    app.console(&[TOUCH, [0x90, PLAY, 0x7F], [0x80, PLAY, 0x00]]);
    hold(&mut app, 0.2);
    app.console(&[LET_GO]);
    let stopped = position(&mut app);
    app.play_along(0.5);
    assert!((position(&mut app) - stopped).abs() < 0.001);

    // A track loaded under the hand is held too.
    app.click("Play A");
    app.console(&[TOUCH]);
    app.load("A", &steps_file());
    hold(&mut app, 0.3);
    assert_eq!(position(&mut app), 0.0);
    let (heard, distance) = turn(&mut app, 0.5, |_| 1.0);
    assert!(peak(&heard) > 0.2);
    hold(&mut app, 0.3);
    assert!((position(&mut app) - distance).abs() < 0.001);

    // The hand goes out of a loop of two seconds, which takes the track back.
    let mut app = TestApp::start_with_console(&[]);
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.0));
    app.click("Play A");
    app.click("Loop A");
    app.play_along(1.0);
    app.console(&[TOUCH]);
    turn(&mut app, 2.0, |_| 1.0);
    hold(&mut app, 0.2);
    let outside = position(&mut app);
    assert!(outside > 2.7, "{outside}");
    app.console(&[LET_GO]);
    app.play_along(0.2);
    assert!((position(&mut app) - (outside - 2.0 + 0.2)).abs() < 0.05);
}

/// SCT-7
#[test]
fn scratching_can_be_turned_off() {
    let mut app = start(&tone_file(HZ));
    let sent = app.sent_to_console();
    for status in [0x90, 0x91] {
        assert_eq!(light(&sent, status, SCRATCH), Some(0x7F));
    }
    app.click("Play A");
    app.play_along(1.0);
    app.console(&[[0x90, SCRATCH, 0x7F]]);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x90, SCRATCH), Some(0x01));
    assert_eq!(light(&sent, 0x91, SCRATCH), None);
    app.console(&[TOUCH]);
    let heard = app.play_along(1.0);
    assert!((pitch(&heard) - HZ).abs() < 5.0);
    // Touched or not it pushes.
    app.console(&[[0xB0, 0x06, 10]; 20]);
    assert!(pitch(&app.play_along(0.05)) > 1_050.0);
    app.console(&[LET_GO]);

    app.console(&[[0x90, SCRATCH, 0x7F]]);
    assert_eq!(light(&app.sent_to_console(), 0x90, SCRATCH), Some(0x7F));
    app.console(&[TOUCH]);
    hold(&mut app, 0.6);
    assert_eq!(peak(&hold(&mut app, 0.1)), 0.0);
}

/// SCT-8
#[test]
fn shift_goes_quickly_through_the_track() {
    for touched in [false, true] {
        let mut app = start(&song_file(44_100, 120.0, 0.0));
        app.console(&[SHIFT]);
        if touched {
            app.console(&[TOUCH]);
        }
        // Half a turn is 15 seconds. Paused, in silence.
        app.console(&[[0xB0, 0x06, 5]; 100]);
        assert!((position(&mut app) - 15.0).abs() < 1e-6);
        assert_eq!(peak(&app.listen_for(0.2)[0]), 0.0);
        app.console(&[[0xB0, 0x06, 123]; 40]);
        assert!((position(&mut app) - 9.0).abs() < 1e-6);
        // It stops at the ends.
        app.console(&[[0xB0, 0x06, 68]; 40]);
        assert_eq!(position(&mut app), 0.0);

        // Playing, pieces of the track are heard on the way.
        app.click("Play A");
        app.play_along(0.1);
        let mut heard = Vec::new();
        for _ in 0..60 {
            app.console(&[[0xB0, 0x06, 5]]);
            heard.extend(app.play_along(1.0 / 60.0));
        }
        let now = position(&mut app);
        assert!((9.0..10.3).contains(&now), "{now}");
        assert!(peak(&heard) > 0.05);
        if touched {
            app.console(&[LET_GO]);
        }
        app.console(&[NO_SHIFT]);
        app.play_along(0.5);
        let gone = position(&mut app) - now;
        assert!((0.45..0.6).contains(&gone), "{gone}");
    }

    // Out of a loop, it is left. A tone tells that there are no clicks.
    let mut app = TestApp::start_with_console(&[]);
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.0));
    app.click("Play A");
    app.click("Loop A");
    app.play_along(0.2);
    app.console(&[SHIFT, [0xB0, 0x06, 60], [0xB0, 0x06, 60], [0xB0, 0x06, 60]]);
    app.play_along(2.5);
    assert!(position(&mut app) > 7.0);
    let mut app = start(&tone_file(400.0));
    app.click("Play A");
    app.play_along(0.1);
    app.console(&[SHIFT]);
    let mut heard = Vec::new();
    for _ in 0..60 {
        app.send_from_console(&[&[0xB0, 0x06, 3]]);
        heard.extend(app.play_along(1.0 / 60.0));
    }
    assert_no_clicks(&heard, 400.0, 0.25);
}

/// SCT-9
#[test]
fn the_hands_do_not_wait_for_the_window() {
    let mut app = start(&tone_file(HZ));
    app.click("Play A");
    app.play_along(2.0);
    let before = app.knob("Position A");
    // From here the window is stuck.
    app.send_from_console(&[&TOUCH]);
    hold(&mut app, 0.6);
    assert_eq!(peak(&hold(&mut app, 0.1)), 0.0);
    let (heard, _) = turn(&mut app, 0.5, |_| -1.0);
    assert!((pitch(&heard[8_000..]) - HZ).abs() < 10.0);
    app.send_from_console(&[&[0xBF, 0x08, 127]]);
    app.listen_for(0.05);
    assert!(peak(&turn(&mut app, 0.2, |_| -1.0).0) < 0.001);
    app.send_from_console(&[&[0xB0, 0x08, 0]]);
    app.listen_for(0.05);
    assert!(peak(&turn(&mut app, 0.2, |_| -1.0).0) > 0.2);
    assert_eq!(app.knob("Position A"), before);
    assert_eq!(app.knob("Crossfader"), -1.0);

    // It agrees as soon as it is back.
    app.send_from_console(&[&[0xBF, 0x08, 64]]);
    let now = position(&mut app);
    assert!((0.8..1.3).contains(&(before - now)), "{now}, {before}");
    assert_eq!(app.knob("Crossfader"), 0.0);
}

/// SCT-10
#[test]
fn the_platter_is_released_without_the_console() {
    let mut app = start(&tone_file(HZ));
    app.click("Play A");
    app.play_along(1.0);
    app.console(&[TOUCH]);
    assert_eq!(peak(&hold(&mut app, 0.5)[17_000..]), 0.0);
    app.set_console(false);
    app.wait_seconds(2);
    assert!(peak(&app.listen_for(0.5)[0]) > 0.24);
    // Connected again, the wheel is free.
    app.set_console(true);
    app.click("Refresh");
    app.click("Play A");
    app.play_along(0.1);
    app.console(&[[0xB0, 0x06, 10]; 20]);
    assert!(pitch(&app.play_along(0.05)) > 1_050.0);
}
