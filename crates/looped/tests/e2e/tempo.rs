//! Acceptance criteria in `docs/features/tempo.md`.

use crate::files::{TONE_B, beats_file, steps_file, tone_file};
use crate::support::{
    CLOSE, CONSOLE, MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, assert_same_places, peak, tone,
};

const HZ: f32 = 1_000.0;

/// Only deck A in the mix, with a tone that lasts 20 seconds.
fn playing_a_tone() -> TestApp {
    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app.load("A", &tone_file(HZ));
    app.click("Play A");
    app.listen_for(0.1);
    app
}

/// Checks the pitch being heard, compared to the original one.
fn assert_speed(app: &mut TestApp, speed: f64) {
    app.listen_for(0.05);
    // One second, to tell apart pitches less than 1 Hz from each other.
    let level = tone(&app.listen_for(1.0)[0], HZ * speed as f32);
    assert!((level - 0.25).abs() < 0.005, "not at {speed}: {level}");
}

fn increase(app: &mut TestApp, deck: &str, times: usize) {
    for _ in 0..times {
        app.click(&format!("Increase tempo {deck}"));
    }
}

/// TMP-1
#[test]
fn the_fader_changes_speed_and_pitch() {
    let mut app = playing_a_tone();
    assert!(app.shows("0.00%"));
    assert_speed(&mut app, 1.0);

    app.drag("Tempo A", 0.35);
    let tempo = app.tempo("A");
    assert!((tempo - 2.5).abs() < 0.5, "{tempo}");
    assert!(app.shows(&format!("+{tempo:.2}%")));
    assert_speed(&mut app, 1.0 + tempo / 100.0);

    app.drag("Tempo A", 0.8);
    let tempo = app.tempo("A");
    assert!((tempo + 5.0).abs() < 0.5, "{tempo}");
    assert!(app.shows(&format!("{tempo:.2}%")));
    assert_speed(&mut app, 1.0 + tempo / 100.0);

    // The other deck has its own.
    assert_eq!(app.tempo("B"), 0.0);
    app.load("B", &tone_file(HZ));
    app.drag("Crossfader", 1.0);
    app.click("Play B");
    assert_speed(&mut app, 1.0);

    // Not only the pitch: four seconds at half speed last eight.
    let mut app = TestApp::start(&[MONITOR]);
    app.click("Range 50% A");
    app.drag("Tempo A", 1.0);
    app.load("A", &steps_file());
    app.click("Play A");
    app.listen_for(7.9);
    app.update();
    assert!(app.shows("Pause A"));
    app.listen_for(0.2);
    app.update();
    assert!(app.shows("Play A"));
}

/// TMP-2
#[test]
fn the_fader_covers_the_range() {
    let mut app = playing_a_tone();
    for (range, speed) in [(8, 0.08), (16, 0.16), (50, 0.5)] {
        app.click(&format!("Range {range}% A"));
        app.drag("Tempo A", 0.0);
        assert!(app.shows(&format!("+{range}.00%")));
        assert_speed(&mut app, 1.0 + speed);
        app.drag("Tempo A", 1.0);
        assert!(app.shows(&format!("-{range}.00%")));
        assert_speed(&mut app, 1.0 - speed);
    }
}

/// TMP-3
#[test]
fn changing_range_keeps_the_tempo() {
    let mut app = playing_a_tone();
    app.drag("Tempo A", 0.1);
    let tempo = app.tempo("A");
    for range in ["Range 50% A", "Range 16% A", "Range 8% A"] {
        app.click(range);
        assert_eq!(app.tempo("A"), tempo);
    }
    assert_speed(&mut app, 1.0 + tempo / 100.0);

    app.click("Range 16% A");
    app.drag("Tempo A", 0.0);
    assert!(!app.is_enabled("Range 8% A") && app.is_enabled("Range 50% A"));
    app.click("Range 8% A");
    assert_eq!(app.tempo("A"), 16.0);
    // Each deck has its own range.
    assert!(app.is_enabled("Range 8% B"));
    app.drag("Tempo B", 0.0);
    assert_eq!(app.tempo("B"), 8.0);
}

/// TMP-4
#[test]
fn the_tempo_can_be_finely_adjusted() {
    let mut app = playing_a_tone();
    increase(&mut app, "A", 3);
    assert!(app.shows("+0.30%"));
    app.click("Decrease tempo A");
    assert!(app.shows("+0.20%"));
    app.hover("Tempo A", 0.5);
    // The fader goes the way the wheel turns: up is slower.
    app.turn_wheel(-5.0);
    assert!(app.shows("+0.25%"));
    app.turn_wheel(1.0);
    assert!(app.shows("+0.24%"));
    assert_speed(&mut app, 1.0024);
    assert_eq!(app.tempo("B"), 0.0);

    app.drag("Tempo A", 0.0);
    increase(&mut app, "A", 1);
    app.hover("Tempo A", 0.5);
    app.turn_wheel(-1.0);
    assert!(app.shows("+8.00%"));

    // One click moves the fader there, two go back to the original speed.
    app.click_fader("Tempo A", 0.25);
    assert!((app.tempo("A") - 4.3).abs() < 0.4, "{}", app.tempo("A"));
    app.double_click("Tempo A");
    assert_eq!(app.tempo("A"), 0.0);
    assert_speed(&mut app, 1.0);
}

/// TMP-5
#[test]
fn push_and_slow_down_act_while_held() {
    for (button, change) in [("Push A", 0.04), ("Slow down A", -0.04)] {
        let mut app = playing_a_tone();
        increase(&mut app, "A", 10);
        app.press(button, 0.5);
        assert_speed(&mut app, 1.01 + change);
        app.release(button, 0.5);
        assert_speed(&mut app, 1.01);
        assert!(app.shows("+1.00%"));

        // Two decks together: holding for a second moves one by 40 ms.
        let mut app = TestApp::start(&[MONITOR]);
        for deck in ["A", "B"] {
            app.load(deck, &beats_file(44_100, 0.3, 1.0));
            app.drag(&format!("Position {deck}"), 0.25);
        }
        app.click("Play A");
        app.click("Play B");
        app.click("Zoom in");
        app.click("Zoom in");
        app.play_along(0.5);
        let shift = |app: &TestApp| {
            // Two seconds across. Earlier on the left.
            let first = |name| app.picture(name).beats()[0];
            (first("Waveform B") - first("Waveform A")) * 2.0
        };
        assert!(shift(&app).abs() < 0.008, "{}", shift(&app));
        app.press(button, 0.5);
        app.play_along(1.0);
        app.release(button, 0.5);
        app.play_along(0.5);
        let moved = shift(&app);
        assert!((moved - change as f32).abs() < 0.008, "{button}: {moved}");

        // Paused, nothing moves.
        app.click("Pause A");
        app.play_along(0.1);
        let paused = app.picture("Waveform A").beats();
        app.press(button, 0.5);
        app.play_along(0.5);
        assert_eq!(app.picture("Waveform A").beats(), paused);
    }
}

/// TMP-6
#[test]
fn tempo_changes_are_smooth() {
    let mut app = playing_a_tone();
    app.click("Range 50% A");
    let mut heard = app.listen_for(0.1)[0].clone();
    for position in [0.0, 1.0, 0.3, 0.5] {
        app.drag("Tempo A", position);
        heard.extend(&app.listen_for(0.1)[0]);
    }
    for button in ["Push A", "Slow down A"] {
        app.press(button, 0.5);
        heard.extend(&app.listen_for(0.1)[0]);
        app.release(button, 0.5);
        heard.extend(&app.listen_for(0.1)[0]);
    }
    // The steepest the tone can be, at one and a half times its pitch.
    assert_no_clicks(&heard, HZ * 1.5, 0.25);
    // It never fades either: each 10 ms hold at least a whole wave.
    for block in heard.as_chunks::<{ SAMPLE_RATE as usize / 100 }>().0 {
        assert!(peak(block) > 0.24);
    }
}

/// TMP-7
#[test]
fn the_tempo_survives_loads_and_devices() {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    // Without a track too.
    increase(&mut app, "A", 25);
    app.load("A", &tone_file(TONE_B));
    app.load("A", &tone_file(HZ));
    app.click("Play A");
    assert_speed(&mut app, 1.025);
    app.load("A", &tone_file(HZ));
    app.listen_for(0.1);
    assert_speed(&mut app, 1.025);

    app.choose_device(MONITOR);
    assert!(app.shows("+2.50%"));
    app.click("Play A");
    app.listen_for(0.1);
    assert_speed(&mut app, 1.025);
}

fn assert_aligned(app: &TestApp) {
    // Not the beats that are crossing the edge of the window.
    let inside = |name| -> Vec<f32> {
        let beats = app.picture(name).beats().into_iter();
        beats.filter(|beat| (0.02..0.98).contains(beat)).collect()
    };
    let (a, b) = (inside("Waveform A"), inside("Waveform B"));
    assert!(a.len() >= 5);
    assert_same_places(&b, &a);
}

/// TMP-8
#[test]
fn matched_tracks_look_aligned() {
    let mut app = TestApp::start(&[MONITOR]);
    app.load("A", &beats_file(44_100, 0.0, 1.0));
    app.load("B", &beats_file(48_000, 0.0, 1.05));
    // Both on their fourth beat.
    app.drag("Position A", 3.0 / 8.0);
    app.drag("Position B", 3.0 / 8.0);
    app.listen();
    app.update();
    let distance = |app: &TestApp, name| {
        let beats = app.picture(name).beats();
        beats[2] - beats[1]
    };
    let (a, b) = (distance(&app, "Waveform A"), distance(&app, "Waveform B"));
    assert!((b / a - 1.05).abs() < 0.02, "{a} and {b}");

    increase(&mut app, "B", 50);
    assert!(app.shows("+5.00%"));
    assert_aligned(&app);

    app.click("Play A");
    app.click("Play B");
    for _ in 0..25 {
        app.play_along(0.1);
        assert_aligned(&app);
    }
}

/// TMP-9
#[test]
fn dragging_the_waveform_places_a_paused_track() {
    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app.load("A", &beats_file(44_100, 0.3, 1.0));
    app.drag("Position A", 0.5);
    app.listen();
    app.update();

    // At any speed, what is under the pointer stays under the pointer.
    for tempo in [0.5, 0.0] {
        app.drag("Tempo A", tempo);
        let next = |app: &TestApp| {
            let beats = app.picture("Waveform A").beats();
            beats.into_iter().find(|beat| *beat > 0.5 + CLOSE).unwrap()
        };
        let beat = next(&app);
        app.press("Waveform A", beat);
        let mut heard = Vec::new();
        for step in 1..=10 {
            app.hover("Waveform A", beat + (0.5 - beat) * step as f32 / 10.0);
            heard.extend(&app.listen_for(0.02)[0]);
        }
        app.release("Waveform A", 0.5);
        assert_eq!(peak(&heard), 0.0);
        let beats = app.picture("Waveform A").beats();
        assert!(
            beats.iter().any(|beat| (beat - 0.5).abs() < CLOSE),
            "no beat in the centre: {beats:?}"
        );
        // Moving a bit further back, the beat is heard just after Play.
        app.press("Waveform A", 0.5);
        app.hover("Waveform A", 0.51);
        app.release("Waveform A", 0.51);
        app.click("Play A");
        assert!(peak(&app.listen_for(0.15)[0]) > 0.5);
        app.click("Pause A");
        app.listen_for(0.05);
        app.update();
    }

    // Never beyond the beginning.
    for _ in 0..3 {
        app.press("Waveform A", 0.05);
        app.hover("Waveform A", 0.95);
        app.release("Waveform A", 0.95);
    }
    app.listen_for(0.05);
    app.update();
    assert!(app.shows("0:00") && app.is_enabled("Play A"));

    // Playing, nothing happens, unless it can be scratched.
    app.click("Scratch A");
    app.double_click("Tempo A");
    app.click("Play A");
    app.play_along(1.0);
    let before = app.picture("Waveform A").beats()[0];
    app.press("Waveform A", 0.7);
    app.hover("Waveform A", 0.3);
    app.release("Waveform A", 0.3);
    app.play_along(0.1);
    let after = app.picture("Waveform A").beats()[0];
    assert!(
        (before - after - 0.1 / 8.0).abs() < 0.008,
        "{before} to {after}"
    );
}
