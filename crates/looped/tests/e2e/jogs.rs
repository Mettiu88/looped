//! Acceptance criteria in `docs/features/jogs.md`.

use crate::files::{song_file, tone_file};
use crate::scratch::{LET_GO, TOUCH, pitch};
use crate::support::{SAMPLE_RATE, TestApp, assert_no_clicks, peak};

const HZ: f32 = 1_000.0;
const FRAME: f64 = 1.0 / 60.0;
const WIDE: [f32; 2] = [1400.0, 1000.0];
const SCRATCH: [u8; 3] = [0x90, 0x07, 0x7F];
/// Of track in a turn.
const TURN: f64 = 1.8;

/// With the master at full, only deck A in the mix, and room for the wheels.
fn start(file: &std::path::Path) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.resize(WIDE);
    app.load("A", file);
    app
}

fn position(app: &mut TestApp) -> f64 {
    app.update();
    app.knob("Position A")
}

/// The hand of the user, on the wheel of deck A.
struct Hand {
    /// Where it is, in turns.
    at: f64,
    /// Sound not yet played: the sound card asks for blocks of 10 ms, which do not come together
    /// with the redraws.
    owed: f64,
}

impl Hand {
    fn press(app: &mut TestApp) -> Self {
        app.mouse_down(app.around("Jog A", 0.0, 0.7));
        Self { at: 0.0, owed: 0.0 }
    }

    /// Turns for some seconds at a multiple of the original speed. Returns what is heard.
    fn turn(&mut self, app: &mut TestApp, seconds: f64, speed: impl Fn(f64) -> f64) -> Vec<f32> {
        let mut heard = Vec::new();
        for frame in 0..(seconds / FRAME).round() as usize {
            self.at += speed(frame as f64 * FRAME) * FRAME / TURN;
            app.move_mouse(app.around("Jog A", self.at, 0.7));
            self.owed += FRAME;
            while self.owed >= 0.01 {
                self.owed -= 0.01;
                heard.extend(&app.listen_for(0.01)[0]);
            }
        }
        heard
    }

    fn let_go(self, app: &mut TestApp) {
        app.mouse_up(app.around("Jog A", self.at, 0.7));
    }
}

/// The lowest and the highest pitch among short pieces of sound, in Hz.
fn pitches(heard: &[f32]) -> (f32, f32) {
    // Where the sound goes up through zero, between two samples.
    let rising: Vec<f32> = heard
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(index, pair)| index as f32 + pair[0] / (pair[0] - pair[1]))
        .collect();
    let of = |cycles: &[f32]| 3.0 * SAMPLE_RATE as f32 / (cycles[3] - cycles[0]);
    let pitches = rising.windows(4).map(of);
    pitches.fold((f32::MAX, 0.0), |(low, high), hz| {
        (low.min(hz), high.max(hz))
    })
}

/// JOG-1
#[test]
fn the_wheels_appear_where_there_is_room() {
    let mut app = TestApp::start_with_console(&[]);
    app.resize([1399.0, 1000.0]);
    // The button to scratch is on the waveforms.
    assert!(!app.shows("Jog A") && app.is_left_of("Scratch A", "Zoom in"));
    assert!(app.is_above("Scratch A", "Play A"));
    app.assert_everything_fits();
    for size in [WIDE, [1536.0, 940.0], [2048.0, 1080.0]] {
        app.resize(size);
        assert!(app.is_left_of("Jog A", "Volume A"));
        assert!(app.is_left_of("Volume B", "Jog B"));
        assert!(app.height("Jog A") >= 180.0);
        assert!(app.is_above("Jog A", "Scratch A"));
        app.assert_everything_fits();
    }
    app.resize([1160.0, 1080.0]);
    assert!(!app.shows("Jog A"));
}

/// JOG-2
#[test]
fn the_mark_turns_with_the_track() {
    let mut app = start(&tone_file(HZ));
    app.resize(WIDE);
    let mark = |app: &TestApp| app.knob("Jog A");
    assert_eq!(mark(&app), 0.0);
    app.click("Play A");
    app.play_along(0.9);
    assert!((mark(&app) - 0.5).abs() < 0.05, "{}", mark(&app));
    app.click("Pause A");
    app.play_along(0.2);
    let expected = (app.knob("Position A") / TURN).fract();
    assert!((mark(&app) - expected).abs() < 1e-6);
    app.press("Position A", 0.5);
    app.release("Position A", 0.5);
    let expected = (app.knob("Position A") / TURN).fract();
    assert!((mark(&app) - expected).abs() < 1e-6);
}

/// JOG-3
#[test]
fn the_wheel_scratches() {
    let mut app = start(&tone_file(HZ));
    app.click("Play A");
    app.play_along(5.0);
    let mut hand = Hand::press(&mut app);
    hand.turn(&mut app, 0.6, |_| 0.0);
    assert_eq!(peak(&hand.turn(&mut app, 0.3, |_| 0.0)), 0.0);
    assert!(app.shows("Pause A"));
    for speed in [1.0, -1.0, 0.5, -2.0] {
        let heard = hand.turn(&mut app, 1.0, |_| speed);
        let steady = &heard[SAMPLE_RATE as usize / 4..];
        let expected = HZ * speed.abs() as f32;
        assert!((pitch(steady) / expected - 1.0).abs() < 0.02, "at {speed}");
    }
    hand.turn(&mut app, 0.3, |_| 0.0);
    hand.let_go(&mut app);
    let heard = app.play_along(0.5);
    assert!((pitch(&heard[8_000..]) - HZ).abs() < 5.0);

    // Let go while it turns quickly, it goes on backwards for a while.
    let mut hand = Hand::press(&mut app);
    hand.turn(&mut app, 0.2, |_| -2.5);
    hand.let_go(&mut app);
    let before = position(&mut app);
    app.play_along(0.4);
    assert!(position(&mut app) < before - 0.4);
    let heard = app.play_along(1.5);
    assert!((pitch(&heard[44_100..]) - HZ).abs() < 5.0);

    // Paused, it is heard and then paused again.
    app.click("Pause A");
    app.play_along(0.2);
    let mut hand = Hand::press(&mut app);
    assert!(peak(&hand.turn(&mut app, 0.5, |_| 1.0)) > 0.2);
    hand.turn(&mut app, 0.3, |_| 0.0);
    hand.let_go(&mut app);
    app.play_along(0.3);
    assert_eq!(peak(&app.play_along(0.3)), 0.0);
    assert!(app.shows("Play A"));
}

/// JOG-4
#[test]
fn the_wheel_follows_the_mouse() {
    let mut app = start(&tone_file(HZ));
    app.press("Position A", 0.5);
    app.release("Position A", 0.5);
    let before = position(&mut app);
    let mut hand = Hand::press(&mut app);
    hand.turn(&mut app, 5.0, |time| 2.0 * (time * (2.0 + time)).sin());
    hand.turn(&mut app, 0.5, |_| 0.0);
    let moved = position(&mut app) - before;
    assert!((moved - hand.at * TURN).abs() < 0.001, "{moved}");

    // A quarter of a turn, far outside.
    let from = position(&mut app);
    let start = hand.at;
    for step in 0..=10 {
        let at = start + 0.025 * f64::from(step);
        app.move_mouse(app.around("Jog A", at, 1.4));
        app.listen_for(0.02);
    }
    app.listen_for(0.5);
    let moved = position(&mut app) - from;
    assert!((moved - TURN / 4.0).abs() < 0.001, "{moved}");
    // Around the centre, and out where it went in.
    let from = position(&mut app);
    for at in [0.0, 0.3, 0.6, 0.9] {
        app.move_mouse(app.around("Jog A", at, 0.1));
        app.listen_for(0.02);
    }
    app.listen_for(0.5);
    assert!((position(&mut app) - from).abs() < 1e-6);
    app.mouse_up(app.around("Jog A", 0.0, 0.1));

    // The corners are not part of the wheel.
    app.mouse_down(app.around("Jog A", 0.125, 1.3));
    app.move_mouse(app.around("Jog A", 0.375, 0.7));
    app.listen_for(0.5);
    assert!((position(&mut app) - from).abs() < 1e-6);
}

/// JOG-5
#[test]
fn the_wheel_pushes() {
    let mut app = start(&tone_file(HZ));
    app.click("Scratch A");
    let mut hand = Hand::press(&mut app);
    let heard = hand.turn(&mut app, 0.9, |_| 1.0);
    hand.let_go(&mut app);
    assert_eq!(peak(&heard), 0.0);
    let placed = position(&mut app);
    assert!((placed - 0.9).abs() < 0.001, "{placed}");

    app.click("Play A");
    app.play_along(0.5);
    let mut hand = Hand::press(&mut app);
    let heard = hand.turn(&mut app, 0.9, |_| 1.0);
    hand.let_go(&mut app);
    let heard = pitch(&heard[8_000..]);
    // Half a turn is 50 ms, in 0.9 seconds.
    assert!((heard - 1_055.0).abs() < 15.0, "{heard}");
    app.play_along(0.5);
    assert!((pitch(&app.play_along(0.5)) - HZ).abs() < 5.0);
}

/// JOG-6
#[test]
fn the_mouse_wheel_makes_small_corrections() {
    let mut app = start(&tone_file(HZ));
    app.move_mouse(app.around("Jog A", 0.0, 0.7));
    app.turn_wheel(4.0);
    assert!((position(&mut app) - 0.02).abs() < 1e-6);
    app.turn_wheel(-3.0);
    assert!((position(&mut app) - 0.005).abs() < 1e-6);
    app.click("Play A");
    app.play_along(0.5);
    app.move_mouse(app.around("Jog A", 0.0, 0.7));
    app.turn_wheel(2.0);
    assert!(pitch(&app.play_along(0.05)) > 1_020.0);
    app.play_along(0.5);
    assert!((pitch(&app.play_along(0.5)) - HZ).abs() < 5.0);
}

/// JOG-7
#[test]
fn the_scratch_button_agrees_with_the_console() {
    let mut app = start(&tone_file(HZ));
    assert!(app.is_selected("Scratch A") && app.is_selected("Scratch B"));
    app.console(&[SCRATCH]);
    assert!(!app.is_selected("Scratch A") && app.is_selected("Scratch B"));
    app.click("Scratch A");
    assert!(app.is_selected("Scratch A"));
    app.sent_to_console();
    app.click("Scratch A");
    let sent = app.sent_to_console();
    assert_eq!(crate::console::light(&sent, 0x90, 0x07), Some(0x01));
}

/// JOG-8
#[test]
fn the_waveform_can_be_scratched() {
    for scratch in [true, false] {
        let mut app = start(&tone_file(HZ));
        app.click("Play A");
        app.play_along(5.0);
        if !scratch {
            app.click("Scratch A");
        }
        let before = position(&mut app);
        app.press("Waveform A", 0.5);
        app.play_along(0.5);
        if !scratch {
            assert!(position(&mut app) > before + 0.4);
            continue;
        }
        // The filters of the mixer take a moment to empty.
        app.play_along(0.4);
        assert_eq!(peak(&app.play_along(0.3)), 0.0);
        // To the right goes back: an eighth of 8 seconds.
        let from = position(&mut app);
        app.hover("Waveform A", 0.625);
        app.play_along(0.5);
        let moved = position(&mut app) - from;
        assert!((moved + 1.0).abs() < 0.001, "{moved}");
        app.release("Waveform A", 0.625);
        app.play_along(0.5);
        assert!((pitch(&app.play_along(0.5)) - HZ).abs() < 5.0);
    }
}

/// JOG-9
#[test]
fn scratching_with_the_mouse_is_smooth() {
    let mut app = start(&tone_file(HZ));
    app.click("Play A");
    app.play_along(2.0);
    let mut hand = Hand::press(&mut app);
    for speed in [1.0, 0.5, -1.0] {
        let heard = hand.turn(&mut app, 1.0, |_| speed);
        let (low, high) = pitches(&heard[SAMPLE_RATE as usize / 4..]);
        let expected = HZ * speed.abs() as f32;
        println!("at {speed}: {low} to {high}");
        assert!(low > expected * 0.97 && high < expected * 1.03);
    }
    hand.let_go(&mut app);

    let mut app = start(&tone_file(400.0));
    app.click("Play A");
    app.play_along(3.0);
    for _ in 0..5 {
        let mut hand = Hand::press(&mut app);
        let mut heard = hand.turn(&mut app, 0.8, |time| 2.0 * (time * 20.0).sin());
        hand.let_go(&mut app);
        heard.extend(app.play_along(0.3));
        assert_no_clicks(&heard, 400.0 * 2.6, 0.25);
    }
}

/// JOG-10
#[test]
fn the_wheel_never_stays_held() {
    // The console takes the track, and gives it back to nobody.
    let mut app = start(&tone_file(HZ));
    app.click("Play A");
    app.play_along(2.0);
    let mut hand = Hand::press(&mut app);
    hand.turn(&mut app, 0.5, |_| 0.0);
    app.console(&[TOUCH]);
    let before = position(&mut app);
    hand.turn(&mut app, 0.5, |_| 1.0);
    assert!((position(&mut app) - before).abs() < 0.001);
    app.console(&[LET_GO]);
    app.play_along(0.5);
    assert!((pitch(&app.play_along(0.3)) - HZ).abs() < 5.0);
    hand.let_go(&mut app);

    // Another window.
    let mut hand = Hand::press(&mut app);
    assert_eq!(peak(&hand.turn(&mut app, 0.9, |_| 0.0)[30_000..]), 0.0);
    app.set_behind(true);
    app.play_along(0.5);
    assert!((pitch(&app.play_along(0.3)) - HZ).abs() < 5.0);
    app.set_behind(false);
    hand.let_go(&mut app);

    // Another deck, and a window too narrow.
    for narrow in [false, true] {
        let mut app = start(&song_file(44_100, 120.0, 0.0));
        app.click("Play A");
        app.play_along(0.5);
        Hand::press(&mut app).turn(&mut app, 0.5, |_| 0.0);
        let before = position(&mut app);
        if narrow {
            app.resize([1160.0, 1000.0]);
        } else {
            app.console(&[[0x92, 0x08, 0x7F]]);
            assert!(app.shows("Jog C"));
        }
        app.play_along(0.5);
        if !narrow {
            app.console(&[[0x90, 0x08, 0x7F]]);
        }
        let gone = position(&mut app) - before;
        assert!(gone > 0.4, "{gone}, {narrow}");
    }
}
