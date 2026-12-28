//! Acceptance criteria in `docs/features/console.md`.

use crate::files::{MIDS_HZ, STEPS, TONE_A, TONE_B, beats_file, step, steps_file, tone_file};
use crate::support::{CLOSE, CONSOLE, MONITOR, TestApp, assert_no_clicks, peak, tone};

const HZ: f32 = 1_000.0;
/// Numbers of the buttons.
const PLAY: u8 = 0x00;
const CUE: u8 = 0x01;
const PUSH: u8 = 0x0B;
const SLOW_DOWN: u8 = 0x0C;
const HEADPHONES: u8 = 0x1B;
const METER: u8 = 0x1F;

fn pressed(channel: u8, button: u8) -> [u8; 3] {
    [0x90 | channel, button, 0x7F]
}

fn released(channel: u8, button: u8) -> [u8; 3] {
    [0x80 | channel, button, 0x00]
}

/// Presses and releases a button.
fn push(app: &mut TestApp, channel: u8, button: u8) {
    app.console(&[pressed(channel, button)]);
    app.console(&[released(channel, button)]);
}

/// The two messages of a tempo fader, from 0, the top, to 16383.
fn tempo(channel: u8, position: u16) -> [[u8; 3]; 2] {
    let (coarse, fine) = ((position / 128) as u8, (position % 128) as u8);
    [[0xB0 | channel, 0x09, coarse], [0xB0 | channel, 0x29, fine]]
}

/// With the master at full and only deck A in the mix.
fn start() -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app
}

fn playing_a_tone() -> TestApp {
    let mut app = start();
    app.load("A", &tone_file(HZ));
    push(&mut app, 0, PLAY);
    app.listen_for(0.1);
    app
}

/// Level of a tone in the master, once the controls have settled.
fn level(app: &mut TestApp, hz: f32) -> f32 {
    app.listen_for(0.3);
    tone(&app.listen_for(1.0)[0], hz)
}

fn assert_speed(app: &mut TestApp, speed: f64) {
    let level = level(app, HZ * speed as f32);
    assert!((level - 0.25).abs() < 0.005, "not at {speed}: {level}");
}

/// When the sound begins, in seconds.
fn first_sound(heard: &[f32]) -> f64 {
    let start = heard.iter().position(|sample| sample.abs() > 0.05);
    start.expect("silence") as f64 / 44_100.0
}

/// CON-1
#[test]
fn the_console_is_found() {
    let mut app = TestApp::start(&[MONITOR]);
    assert!(app.shows("Console controls: not found."));
    app.set_console(true);
    app.click("Refresh");
    assert!(app.shows("Console controls: connected."));
    // It works, also after another Refresh.
    app.click("Refresh");
    assert!(app.shows("Console controls: connected."));
    app.console(&[[0xB0, 0x1C, 0]]);
    assert_eq!(app.knob("Volume A"), 0.0);

    let mut app = TestApp::start_with_console(&[]);
    assert!(app.shows("Console controls: connected."));
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));

    app.set_console_busy(true);
    app.click("Refresh");
    assert!(app.shows("Console controls: port in use."));
    app.set_console_busy(false);
    app.click("Refresh");
    assert!(app.shows("Console controls: connected."));
}

/// CON-2
#[test]
fn the_mouse_still_works_without_the_console() {
    let mut app = playing_a_tone();
    app.console(&[pressed(0, PUSH)]);
    assert_speed(&mut app, 1.04);

    app.set_console(false);
    app.wait_seconds(2);
    assert!(app.shows("Console controls: disconnected. They connect again by themselves."));
    // Nobody can release the button any more. The music goes on.
    assert_speed(&mut app, 1.0);
    app.click("Pause A");
    assert!(app.shows("Play A"));
    app.click("Play A");
    app.drag("Volume A", 0.0);
    assert_eq!(level(&mut app, HZ), 0.0);

    app.set_console(true);
    app.click("Refresh");
    assert!(app.shows("Console controls: connected."));
    // Refresh pauses the decks.
    push(&mut app, 0, PLAY);
    assert!(app.shows("Pause A"));

    // Pulled out while Cue is held: as if it had been released.
    let mut app = start();
    app.load("A", &tone_file(HZ));
    app.console(&[pressed(0, CUE)]);
    assert!(app.shows("Pause A"));
    app.set_console(false);
    app.wait_seconds(2);
    assert!(app.shows("Play A"));
}

/// CON-3
#[test]
fn play_works_from_the_console() {
    let mut app = start();
    // Without a track nothing happens.
    push(&mut app, 0, PLAY);
    assert!(app.shows("Play A"));

    app.load("A", &tone_file(TONE_A));
    app.load("B", &tone_file(TONE_B));
    app.drag("Crossfader", 0.5);
    push(&mut app, 0, PLAY);
    assert!(app.shows("Pause A") && app.shows("Play B"));
    assert!(level(&mut app, TONE_A) > 0.1);
    assert!(level(&mut app, TONE_B) < 0.001);
    push(&mut app, 1, PLAY);
    push(&mut app, 0, PLAY);
    assert!(app.shows("Play A") && app.shows("Pause B"));
    assert!(level(&mut app, TONE_A) < 0.001);
    assert!(level(&mut app, TONE_B) > 0.1);

    // Window and console act on the same thing.
    app.click("Pause B");
    push(&mut app, 1, PLAY);
    assert!(app.shows("Pause B"));
}

/// CON-4
#[test]
fn faders_and_knobs_move_the_window() {
    let knobs = [
        ("Gain", 0x16),
        ("High", 0x17),
        ("Mid", 0x18),
        ("Low", 0x19),
        ("Filter", 0x1A),
    ];
    let mut app = start();
    for (channel, deck, other) in [(0, "A", "B"), (1, "B", "A")] {
        for (name, number) in knobs {
            for (value, position) in [(0, -1.0), (127, 1.0), (64, 0.0)] {
                app.console(&[[0xB0 | channel, number, value]]);
                assert_eq!(app.knob(&format!("{name} {deck}")), position, "{name}");
                assert_eq!(app.knob(&format!("{name} {other}")), 0.0, "{name}");
            }
        }
        for (value, position) in [(0, 0.0), (127, 1.0)] {
            app.console(&[[0xB0 | channel, 0x1C, value]]);
            assert_eq!(app.knob(&format!("Volume {deck}")), position);
        }
    }
    for (status, number, name, lowest) in [
        (0xBF, 0x08, "Crossfader", -1.0),
        (0xBF, 0x0C, "Headphones", 0.0),
        (0xBF, 0x0D, "Cue/Mix", 0.0),
        (0xBE, 0x23, "Master", 0.0),
    ] {
        for (value, position) in [(127, 1.0), (0, lowest)] {
            app.console(&[[status, number, value]]);
            assert_eq!(app.knob(name), position, "{name}");
        }
    }

    // Each one is heard: at its lowest point, and back where it was.
    let mut app = start();
    app.load("A", &tone_file(TONE_A));
    push(&mut app, 0, PLAY);
    for (message, rest, lowest) in [
        ([0xB0, 0x16, 0], 64, 0.0628),
        ([0xB0, 0x1C, 0], 127, 0.0),
        ([0xBE, 0x23, 0], 127, 0.0),
        ([0xBF, 0x08, 127], 0, 0.0),
        ([0xB0, 0x1A, 0], 64, 0.0),
    ] {
        app.console(&[message]);
        let low = level(&mut app, TONE_A);
        assert!((low - lowest).abs() < 0.03, "{message:?}: {low}");
        app.console(&[[message[0], message[1], rest]]);
        let back = level(&mut app, TONE_A);
        assert!((back - 0.25).abs() < 0.002, "{message:?}: {back}");
    }
    for (number, hz) in [(0x17, 8_000.0), (0x18, MIDS_HZ), (0x19, 60.0)] {
        let mut app = start();
        app.load("A", &tone_file(hz));
        push(&mut app, 0, PLAY);
        assert!((level(&mut app, hz) - 0.25).abs() < 0.002);
        app.console(&[[0xB0, number, 0]]);
        assert!(level(&mut app, hz) < 0.005, "{hz} Hz");
    }

    // Headphones: the deck is not in them until its button is pressed.
    let mut app = playing_a_tone();
    let headphones = |app: &mut TestApp| {
        app.listen_for(0.3);
        tone(&app.listen_for(0.5)[2], HZ)
    };
    app.console(&[[0xBF, 0x0C, 127], [0xBF, 0x0D, 0]]);
    assert!(headphones(&mut app) < 0.001);
    push(&mut app, 0, HEADPHONES);
    assert!(headphones(&mut app) > 0.2);
    push(&mut app, 0, HEADPHONES);
    assert!(headphones(&mut app) < 0.001);
    app.console(&[[0xBF, 0x0D, 127]]);
    assert!(headphones(&mut app) > 0.2);
    app.console(&[[0xBF, 0x0C, 0]]);
    assert!(headphones(&mut app) < 0.001);

    // A sudden change makes no clicks.
    app.console(&[[0xB0, 0x1C, 0]]);
    assert_no_clicks(&app.listen()[0], HZ, 0.25);
}

/// CON-5
#[test]
fn the_tempo_fader_covers_the_range() {
    let mut app = playing_a_tone();
    for range in [8, 16, 50] {
        app.click(&format!("Range {range}% A"));
        let end = f64::from(range);
        for (position, percent) in [(0, -end), (16_383, end), (8_192, 0.0)] {
            app.console(&tempo(0, position));
            assert_eq!(app.tempo("A"), percent);
            assert_speed(&mut app, 1.0 + percent / 100.0);
        }
    }
    assert_eq!(app.tempo("B"), 0.0);

    // As fine as what the window can show.
    for (steps, percent) in [(11, 0.01), (-21, -0.02), (0, 0.0)] {
        app.console(&tempo(1, 8_192_u16.strict_add_signed(steps)));
        let shown = app.tempo("B");
        assert!((shown - percent).abs() < 1e-9, "{shown}");
    }
}

/// CON-6
#[test]
fn pitch_bend_acts_while_held() {
    let mut app = playing_a_tone();
    for (button, speed) in [(PUSH, 1.04), (SLOW_DOWN, 0.96)] {
        app.console(&[pressed(0, button)]);
        app.wait_seconds(2);
        assert_speed(&mut app, speed);
        assert_eq!(app.tempo("A"), 0.0);
        app.console(&[released(0, button)]);
        assert_speed(&mut app, 1.0);
    }
}

/// CON-7
#[test]
fn the_jog_wheel_moves_the_track() {
    // Playing: 200 steps bring the next beats 20 ms closer, or further away.
    let file = beats_file(44_100, 0.5, 1.0);
    let next_beat = |step: u8| {
        let mut app = start();
        app.load("A", &file);
        push(&mut app, 0, PLAY);
        app.play_along(0.7);
        let turning = [[0xB0, 0x06, step]; 20];
        let mut heard = Vec::new();
        for _ in 0..10 {
            app.send_from_console(&turning.each_ref().map(|message| &message[..]));
            heard.extend(app.play_along(1.0 / 60.0));
        }
        heard.extend(app.play_along(1.0));
        first_sound(&heard)
    };
    let still = next_beat(0);
    for (step, earlier) in [(1, 0.02), (127, -0.02)] {
        let moved = still - next_beat(step);
        assert!((moved - earlier).abs() < 0.001, "{step}: {moved}");
    }

    // Then the speed is again that of the fader.
    let mut app = playing_a_tone();
    app.console(&[[0xB0, 0x06, 3]; 10]);
    app.play_along(1.0);
    assert_speed(&mut app, 1.0);

    // Paused, in silence.
    let mut app = start();
    app.load("A", &steps_file());
    app.console(&[[0xB0, 0x06, 5]; 200]);
    assert!((app.knob("Position A") - 1.8).abs() < 1e-6);
    app.console(&[[0xB0, 0x06, 126]; 100]);
    assert!((app.knob("Position A") - 1.44).abs() < 1e-6);
    assert_eq!(peak(&app.listen()[0]), 0.0);
    push(&mut app, 0, PLAY);
    assert_eq!(step(&mut app), 1);
    push(&mut app, 0, PLAY);
    app.listen();
    // Not beyond the beginning and the end.
    app.console(&[[0xB0, 0x06, 65]; 100]);
    assert_eq!(app.knob("Position A"), 0.0);
    app.console(&[[0xB0, 0x06, 63]; 100]);
    assert_eq!(app.knob("Position A"), 4.0);
}

/// CON-8
#[test]
fn cue_goes_back_to_its_point() {
    for from_window in [false, true] {
        let hold = |app: &mut TestApp| {
            if from_window {
                app.press("Cue point A", 0.5);
            } else {
                app.console(&[pressed(0, CUE)]);
            }
        };
        let let_go = |app: &mut TestApp| {
            if from_window {
                app.release("Cue point A", 0.5);
            } else {
                app.console(&[released(0, CUE)]);
            }
        };
        let mut app = start();
        app.load("A", &steps_file());
        assert_eq!(app.picture("Position A").cue_point, Some(0.0));

        // Halfway through the second step.
        app.console(&[[0xB0, 0x06, 10]; 84]);
        let marked = app.knob("Position A");
        hold(&mut app);
        assert!(app.shows("Pause A"));
        let flag = app.picture("Position A").cue_point.unwrap();
        assert!((f64::from(flag) - marked / 4.0).abs() < 0.001, "{flag}");
        // For longer than a click can last.
        let heard = app.play_along(1.0);
        assert!(tone(&heard[..20_000], STEPS[1]) > 0.2);
        assert!((app.knob("Position A") - marked - 1.0).abs() < 0.03);
        let flag = app.picture("Waveform A").cue_point.unwrap();
        assert!((flag - 0.375).abs() < CLOSE, "{flag}");
        let_go(&mut app);
        app.listen_for(0.1);
        assert_eq!(peak(&app.listen()[0]), 0.0);
        app.update();
        assert!(app.shows("Play A"));
        assert!((app.knob("Position A") - marked).abs() < 0.001);

        // While playing it goes back and pauses, also when released.
        app.click("Play A");
        app.play_along(1.0);
        hold(&mut app);
        assert!(app.shows("Play A"));
        assert!((app.knob("Position A") - marked).abs() < 0.001);
        let_go(&mut app);
        assert!(app.shows("Play A"));
        push(&mut app, 0, PLAY);
        assert_eq!(step(&mut app), 1);

        // A new track has its own.
        app.load("A", &steps_file());
        assert_eq!(app.picture("Position A").cue_point, Some(0.0));
    }

    // Pressing Play while Cue is held, the track goes on.
    let mut app = start();
    app.load("A", &steps_file());
    app.console(&[pressed(0, CUE)]);
    push(&mut app, 0, PLAY);
    app.console(&[released(0, CUE)]);
    assert!(app.shows("Pause A"));
    app.play_along(1.2);
    assert_eq!(step(&mut app), 1);

    // Without a track, or at its end, there is nothing to mark.
    let mut app = start();
    push(&mut app, 0, CUE);
    assert!(app.shows("Play A"));
    app.load("A", &steps_file());
    app.console(&[[0xB0, 0x06, 63]; 100]);
    push(&mut app, 0, CUE);
    assert!(app.shows("Play A"));
    assert_eq!(app.picture("Position A").cue_point, Some(0.0));
}

/// CON-9
#[test]
fn the_window_takes_the_positions_of_the_console() {
    let mut positions = vec![
        [0xB1, 0x17, 0],
        [0xB1, 0x1C, 0],
        [0xBF, 0x08, 0],
        [0xBF, 0x0C, 127],
        [0xBF, 0x0D, 127],
        [0xBE, 0x23, 127],
        [0xB0, 0x16, 127],
    ];
    positions.extend(tempo(0, 16_383));
    let mut app = TestApp::start_with_console(&positions);
    let check = |app: &TestApp| {
        for (name, position) in [
            ("High B", -1.0),
            ("Volume B", 0.0),
            ("Crossfader", -1.0),
            ("Headphones", 1.0),
            ("Cue/Mix", 1.0),
            ("Master", 1.0),
            ("Gain A", 1.0),
            ("Tempo A", 8.0),
            ("Volume A", 1.0),
        ] {
            assert_eq!(app.knob(name), position, "{name}");
        }
    };
    check(&app);
    app.load("A", &tone_file(TONE_A));
    push(&mut app, 0, PLAY);
    // +12 dB would be 0.995, just under the limiter.
    assert!(level(&mut app, TONE_A * 1.08) > 0.9);

    // Also with Refresh, whatever the mouse did meanwhile.
    app.drag("Volume B", 0.5);
    app.drag("Master", 0.2);
    app.click("Refresh");
    check(&app);

    // If it does not answer nothing moves.
    let silent = TestApp::start_with_console(&[]);
    assert_eq!(silent.knob("Master"), 0.5);
    assert_eq!(silent.knob("Volume A"), 1.0);
}

/// The last value sent to a light, if any.
pub fn light(sent: &[Vec<u8>], status: u8, number: u8) -> Option<u8> {
    let mut wanted = sent.iter().rev();
    let message = wanted.find(|message| message[..2] == [status, number])?;
    Some(message[2])
}

/// Without what goes to the screens, which change by themselves while a track plays.
fn only_lights(sent: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let is_light = |message: &Vec<u8>| {
        matches!(message[..], [0x90..=0x9F, number, _] if number != 0x46)
            || matches!(message[..], [0xB0..=0xBF, METER, _])
    };
    sent.into_iter().filter(is_light).collect()
}

/// CON-10
#[test]
fn lights_follow_the_state() {
    const LIT: Option<u8> = Some(0x7F);
    const DIM: Option<u8> = Some(0x01);
    let mut app = TestApp::start_with_console(&[]);
    let sent = app.sent_to_console();
    for status in [0x90, 0x91] {
        for button in [PLAY, CUE, HEADPHONES] {
            assert_eq!(light(&sent, status, button), DIM);
        }
    }

    // At its cue point.
    app.load("B", &tone_file(HZ));
    assert_eq!(only_lights(app.sent_to_console()), [[0x91, CUE, 0x7F]]);
    app.click("Play B");
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x91, PLAY), LIT);
    assert_eq!(light(&sent, 0x91, CUE), DIM);
    app.click("Cue B");
    assert_eq!(light(&app.sent_to_console(), 0x91, HEADPHONES), LIT);
    push(&mut app, 0, HEADPHONES);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x90, HEADPHONES), LIT);
    assert_eq!(light(&sent, 0x91, HEADPHONES), None);

    // The tone is at -12 dB, on a scale from -60 to 0.
    app.play_along(0.5);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0xB1, METER), Some(36));
    assert_eq!(light(&sent, 0xB0, METER), None);
    // Nothing is sent when nothing changes.
    app.play_along(0.5);
    assert_eq!(only_lights(app.sent_to_console()), Vec::<Vec<u8>>::new());

    // Held Cue is lit while it plays.
    app.click("Pause B");
    app.console(&[pressed(1, CUE)]);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x91, CUE), LIT);
    assert_eq!(light(&sent, 0x91, PLAY), LIT);
    app.console(&[released(1, CUE)]);
    assert_eq!(light(&app.sent_to_console(), 0x91, PLAY), DIM);

    app.click("Play B");
    app.play_along(0.1);
    let last = app.quit();
    for (status, number, value) in [
        (0x91, PLAY, 0x01),
        (0x90, HEADPHONES, 0x01),
        (0xB1, METER, 0x00),
    ] {
        assert_eq!(light(&last, status, number), Some(value));
    }
    assert_eq!(last.last().unwrap(), &[0xF0, 0x00, 0x20, 0x7F, 0x02, 0xF7]);
}

/// CON-11
#[test]
fn the_console_works_with_the_window_minimised() {
    let mut app = start();
    app.load("A", &tone_file(HZ));
    app.sent_to_console();
    app.send_from_console(&[&pressed(0, PLAY)]);
    let heard = app.play_along_minimised(0.5);
    assert!(peak(&heard) > 0.24);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x90, PLAY), Some(0x7F));
    assert_eq!(light(&sent, 0xB0, METER), Some(36));

    // The jog wheel pushes, and then stops pushing.
    app.send_from_console(&[&[0xB0, 0x06, 63][..]; 4]);
    app.play_along_minimised(1.0);
    assert_speed(&mut app, 1.0);
    for (position, speed) in [([127, 127], 1.08), ([64, 0], 1.0)] {
        let [coarse, fine] = position;
        app.send_from_console(&[&[0xB0, 0x09, coarse], &[0xB0, 0x29, fine]]);
        app.play_along_minimised(0.05);
        assert_speed(&mut app, speed);
    }

    app.send_from_console(&[&[0xB0, 0x1C, 0]]);
    app.play_along_minimised(0.1);
    assert_eq!(peak(&app.play_along_minimised(0.1)), 0.0);
    // Paused, the meter goes down.
    app.send_from_console(&[&pressed(0, PLAY)]);
    app.play_along_minimised(0.3);
    assert!(light(&app.sent_to_console(), 0xB0, METER).unwrap() < 36);

    // Once back, the window shows what happened.
    app.update();
    assert_eq!(app.knob("Volume A"), 0.0);
    assert!(app.shows("Play A"));
}

/// CON-12
#[test]
fn unknown_messages_are_ignored() {
    let mut app = playing_a_tone();
    app.send_from_console(&[
        &[],
        &[0x90],
        &[0x90, PLAY],
        &[0xB0, 0x09],
        &[0x92, PLAY, 0x7F],
        &[0x90, 0x55, 0x7F],
        &[0xB3, 0x1C, 0x00],
        &[0xB0, 0x7F, 0x00],
        &[0xB1, 0x29, 0x00],
        &[0xF8],
        &[0xF0, 0x7E, 0x00, 0x06, 0x02, 0xF7],
        &[0xB0, 0x1C, 0x40, 0x00],
    ]);
    app.update();
    assert!(app.shows("Pause A") && app.shows("Play B"));
    assert_eq!(app.knob("Volume A"), 1.0);
    assert_eq!(app.tempo("B"), 0.0);
    assert_speed(&mut app, 1.0);
    // And the next good one is understood.
    push(&mut app, 0, PLAY);
    assert!(app.shows("Play A"));
}
